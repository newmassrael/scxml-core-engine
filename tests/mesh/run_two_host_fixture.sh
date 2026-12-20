#!/usr/bin/env bash
# SCE Mesh §9.6 two-host fixture orchestrator: two network namespaces joined
# by a veth pair, made by this script for the one run, without root.
#
# Sister to run_two_process_fixture.sh: the same worker-first handshake, but
# the two binaries run in two network namespaces, so each has its own address,
# ARP cache, routing table and multicast domain. Used by fixtures whose
# transport (SOME/IP with SD enabled, Zenoh peer-mesh) relies on a real
# network stack that loopback alone cannot exercise: SD multicast to
# 224.244.224.245 has to cross a link, and each peer needs a routing table of
# its own.
#
# Usage:
#   run_two_host_fixture.sh <worker_bin> <parent_bin>
#   run_two_host_fixture.sh --probe
#
# Privilege. A user namespace (user_namespaces(7)) gives the process that makes
# it every capability over the namespaces it then makes, and over nothing
# else: so the script re-executes itself under
# `unshare --user --map-root-user --net`, where it is root of a new user
# namespace and of a new network namespace, the parent's side. There it makes
# the worker's side, a second network namespace held open by a process that
# only sleeps, and the veth pair that joins the two: one end, 172.16.10.1, on
# the parent's side, the other, 172.16.10.2, on the worker's, each with the
# 224.0.0.0/4 route (vsomeip's SD destination falls inside it; without the
# route the first sendto fails and the routing manager stays without peers).
# The worker runs on its side through `nsenter --net`, the parent on its own.
# No mount namespace is made and nothing is mounted, which a container's
# AppArmor profile would refuse. So /sys stays the one mounted for the
# machine's own network namespace, and its /sys/class/net names that
# namespace's links, not the two sides'. Nothing a fixture runs reads it:
# vsomeip 3.7.3, zenoh 1.5.0 (with every crate of zenoh-c's lock) and glibc
# find links and addresses over netlink or an ioctl on a socket, both of
# which answer for the caller's network namespace, and /proc/net, which
# vsomeip reads, is /proc/self/net, the reader's own. A transport raised past
# those pins is read again for /sys before this stays true. Every namespace
# ends with the run: nothing is left on the machine to set up before it or
# tear down after it.
#
# A machine that does not let an unprivileged process make a user namespace
# (a container under Docker's default seccomp profile, a kernel with
# unprivileged user namespaces turned off) cannot run the fixture. `--probe`
# makes the two sides and the link once, exactly as a run makes them, and
# says why it could not; a run probes first, and when the probe fails it exits
# 77, which ctest reports as Skipped (the SKIP_RETURN_CODE this fixture is
# registered with). A Skipped fixture is no pass: the C++ suite's gate reads
# one as a test it could not run (scripts/gates/cpp-suite.sh).
#
# Handshake (worker-first, mirrors run_two_process_fixture.sh):
#   1. The worker launches on its side. It opens its transport (vsomeip
#      routing manager + scxml-invoke app, or zenoh peer session +
#      scxml-invoke endpoint) and writes `LISTEN_READY\n` to stderr once
#      ready to receive wire-14, then loops its pumpScxmlInvokeRequests() pump
#      until SIGTERM.
#   2. The orchestrator polls the worker's stderr for LISTEN_READY
#      (SCE_TWO_HOST_HANDSHAKE_MS, default 5000 ms). On success it sleeps
#      SCE_TWO_HOST_SETTLE_MS (default 500 ms), the convergence window the
#      1-process Session 4b/5 fixtures already absorb after both routers
#      `init()`: SOME/IP-SD needs the multicast Offer to land on the peer,
#      Zenoh peer-mesh needs the subscriber declaration to fan out.
#   3. The parent launches on its side and runs to natural completion. Its
#      exit code becomes the test result. The worker is SIGTERM'd after the
#      parent exits.
#
# No LISTEN_ENDPOINT line is required. The two transports here use fixed
# addresses baked into vsomeip.json / deploy.yaml (172.16.10.1 and
# 172.16.10.2, the addresses below), not kernel-ephemeral ports: there is
# nothing to hand from worker to parent at startup.
#
# Exit codes:
#   0      the parent passed
#   N      the parent's own exit code, passed through verbatim
#   64     misuse (wrong argv)
#   65     handshake timeout (the worker never emitted LISTEN_READY)
#   66     the two sides could not be made although the probe made them
#   77     this machine cannot make the two sides (the probe's reason on stderr)

set -uo pipefail

SELF="$(readlink -f "$0")"

# The two sides' addresses, which deploy_*_crossdev.yaml and the
# vsomeip_*_crossdev / *_liveness_*.json configurations name.
PARENT_ADDR=172.16.10.1/24
WORKER_ADDR=172.16.10.2/24
MCAST_ROUTE=224.0.0.0/4
PARENT_LINK=veth-sce-p
WORKER_LINK=veth-sce-w

# ── Inside the new user and network namespace ─────────────────────────

# The worker's side: a network namespace of its own, held open by a process
# that only sleeps, and the veth pair between it and this side, addressed and
# routed. Sets WORKER_SIDE to the holder's pid, WORKER_NET to its network
# namespace, and ON_WORKER_SIDE to the command that runs a program there;
# returns non-zero with the reason on stderr when any step fails.
WORKER_SIDE=""
WORKER_NET=""
ON_WORKER_SIDE=()
make_wire() {
    local ours i said
    ours="$(readlink /proc/self/ns/net)" || return 1
    # The holder writes nothing to this run's output: a probe reads that
    # output to its end, and a holder still holding it open would keep the
    # probe waiting. What `unshare` says when it fails goes to a file.
    said="$(mktemp)" || return 1
    unshare --net -- sleep infinity </dev/null >/dev/null 2>"$said" &
    WORKER_SIDE=$!
    # `unshare` enters the new namespace before it executes `sleep`; until
    # then the holder is still in this one, and a link moved to it would land
    # here.
    for i in $(seq 1 50); do
        if [[ "$(readlink "/proc/$WORKER_SIDE/ns/net" 2>/dev/null)" != "$ours" ]] \
           && kill -0 "$WORKER_SIDE" 2>/dev/null; then
            break
        fi
        if ! kill -0 "$WORKER_SIDE" 2>/dev/null; then
            echo "the worker side's holder exited before it entered a network namespace: $(cat "$said")" >&2
            rm -f "$said"
            return 1
        fi
        sleep 0.1
    done
    rm -f "$said"
    WORKER_NET="$(readlink "/proc/$WORKER_SIDE/ns/net" 2>/dev/null)"
    if [[ -z "$WORKER_NET" || "$WORKER_NET" == "$ours" ]]; then
        echo "the worker side's holder did not enter a network namespace within 5 s" >&2
        return 1
    fi
    # `nsenter` enters the holder's network namespace and executes the
    # program in place, so the program keeps the pid it was started with.
    ON_WORKER_SIDE=(nsenter --target "$WORKER_SIDE" --net --)
    ip link set lo up \
        && ip link add "$PARENT_LINK" type veth peer name "$WORKER_LINK" netns "$WORKER_SIDE" \
        && ip link set "$PARENT_LINK" up \
        && ip addr add "$PARENT_ADDR" dev "$PARENT_LINK" \
        && ip route add "$MCAST_ROUTE" dev "$PARENT_LINK" \
        && on_worker_side ip link set lo up \
        && on_worker_side ip link set "$WORKER_LINK" up \
        && on_worker_side ip addr add "$WORKER_ADDR" dev "$WORKER_LINK" \
        && on_worker_side ip route add "$MCAST_ROUTE" dev "$WORKER_LINK"
}

on_worker_side() {
    "${ON_WORKER_SIDE[@]}" "$@"
}

# The worker's side ends with the run, and so does every process on it. The
# worker is ended by its pid before this; one still on the side here is one
# the run lost track of, named on stderr so the loss is seen, and ended, so it
# cannot hold the test's output open past the parent's verdict.
end_worker_side() {
    local proc
    if [[ -n "$WORKER_NET" ]]; then
        for proc in /proc/[0-9]*; do
            [[ "${proc#/proc/}" == "$WORKER_SIDE" ]] && continue
            if [[ "$(readlink "$proc/ns/net" 2>/dev/null)" == "$WORKER_NET" ]]; then
                echo "two_host_fixture: pid ${proc#/proc/} ($(cat "$proc/comm" 2>/dev/null)) was still on the worker's side at the end" >&2
                kill -KILL "${proc#/proc/}" 2>/dev/null || true
            fi
        done
    fi
    if [[ -n "$WORKER_SIDE" ]]; then
        kill -KILL "$WORKER_SIDE" 2>/dev/null || true
        wait "$WORKER_SIDE" 2>/dev/null || true
    fi
}

if [[ "${1:-}" == --inside ]]; then
    shift
    SCRATCH=""
    trap 'end_worker_side; [[ -z "$SCRATCH" ]] || rm -rf "$SCRATCH"' EXIT

    if [[ "${1:-}" == --wire-only ]]; then
        make_wire
        exit $?
    fi

    WORKER_BIN="$1"
    PARENT_BIN="$2"
    if ! make_wire; then
        echo "two_host_fixture: the two sides could not be made, although the probe made them (above)" >&2
        exit 66
    fi

    HANDSHAKE_TIMEOUT_MS="${SCE_TWO_HOST_HANDSHAKE_MS:-5000}"
    HANDSHAKE_POLL_MS=100
    HANDSHAKE_ITERS=$(( HANDSHAKE_TIMEOUT_MS / HANDSHAKE_POLL_MS ))
    SETTLE_MS="${SCE_TWO_HOST_SETTLE_MS:-500}"

    SCRATCH="$(mktemp -d)"
    WORKER_STDERR="$SCRATCH/worker.stderr"
    PARENT_STDERR="$SCRATCH/parent.stderr"

    # Started as one simple command, so $! is the pid of `nsenter`, which
    # executes the worker in place: $! is the worker's own pid and the SIGTERM
    # below reaches it. Not through on_worker_side: a function run with `&`
    # runs in a subshell whose pid is $!, the worker is that subshell's child,
    # and the TERM and KILL below ended only the subshell. The worker then ran
    # on holding the test's output open, and ctest waited out its timeout after
    # the parent passed (all four crossdev fixtures, 2026-12-09 to 2026-12-20).
    "${ON_WORKER_SIDE[@]}" "$WORKER_BIN" 2> "$WORKER_STDERR" &
    WORKER_PID=$!

    SAW_READY=false
    for _ in $(seq 1 "$HANDSHAKE_ITERS"); do
        if [[ -s "$WORKER_STDERR" ]] \
           && grep -q '^LISTEN_READY$' "$WORKER_STDERR" 2>/dev/null; then
            SAW_READY=true
            break
        fi
        if ! kill -0 "$WORKER_PID" 2>/dev/null; then
            break
        fi
        sleep 0.1
    done

    if [[ "$SAW_READY" != "true" ]]; then
        echo "orchestrator: worker never emitted LISTEN_READY within ${HANDSHAKE_TIMEOUT_MS}ms" >&2
        echo "orchestrator: worker stderr follows --" >&2
        cat "$WORKER_STDERR" >&2 || true
        kill -TERM "$WORKER_PID" 2>/dev/null || true
        wait "$WORKER_PID" 2>/dev/null || true
        exit 65
    fi

    # SD / peer-mesh convergence window. The 1-process Session 4b fixture
    # uses 500 ms after init() before parent.initialize(); the same
    # convergence applies across the veth link (the multicast Offer must
    # reach the peer, subscriber declarations must propagate). Configurable
    # for slower hardware.
    sleep "$(awk "BEGIN { printf \"%.3f\", ${SETTLE_MS}/1000 }")"

    "$PARENT_BIN" 2> "$PARENT_STDERR"
    PARENT_EXIT=$?

    # Drain the kernel buffer for the worker's last receive callback before
    # SIGTERM lands. The worker is a separate process, so the callback runs
    # on its own thread: the same race window run_two_process_fixture.sh
    # covers with this 0.3 s grace.
    sleep 0.3

    kill -TERM "$WORKER_PID" 2>/dev/null || true
    for _ in $(seq 1 20); do
        if ! kill -0 "$WORKER_PID" 2>/dev/null; then
            break
        fi
        sleep 0.1
    done
    kill -KILL "$WORKER_PID" 2>/dev/null || true
    wait "$WORKER_PID" 2>/dev/null || true

    if [[ $PARENT_EXIT -ne 0 ]]; then
        echo "orchestrator: parent exited $PARENT_EXIT" >&2
        echo "orchestrator: parent stderr follows --" >&2
        cat "$PARENT_STDERR" >&2 || true
        echo "orchestrator: worker stderr follows --" >&2
        cat "$WORKER_STDERR" >&2 || true
    fi

    exit $PARENT_EXIT
fi

# ── Outside: probe, then re-execute inside ────────────────────────────

# Whether this machine lets this user make the two sides: the tools first,
# then the namespaces and the link themselves, made once and thrown away.
# Prints the reason and returns non-zero when it does not.
probe() {
    local tool out
    for tool in unshare nsenter ip; do
        if ! command -v "$tool" >/dev/null 2>&1; then
            echo "no '$tool' on PATH (unshare and nsenter are util-linux's, ip is iproute2's)"
            return 1
        fi
    done
    if ! out="$(unshare --user --map-root-user --net -- bash "$SELF" --inside --wire-only 2>&1)"; then
        echo "this user cannot make a user namespace and the two network namespaces in it: ${out:-no reason given}"
        return 1
    fi
}

if [[ "${1:-}" == --probe ]]; then
    if reason="$(probe)"; then
        echo "two_host_fixture: this machine can make the two sides"
        exit 0
    fi
    echo "two_host_fixture: cannot run here: $reason" >&2
    exit 77
fi

WORKER_BIN="${1:-}"
PARENT_BIN="${2:-}"
if [[ $# -ne 2 || -z "$WORKER_BIN" || -z "$PARENT_BIN" ]]; then
    echo "usage: $0 <worker_bin> <parent_bin> | $0 --probe" >&2
    exit 64
fi

if ! reason="$(probe)"; then
    echo "two_host_fixture: skipping, this machine cannot run the fixture: $reason" >&2
    exit 77
fi

exec unshare --user --map-root-user --net -- bash "$SELF" --inside "$WORKER_BIN" "$PARENT_BIN"

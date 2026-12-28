#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Refuse a commit whose staged content carries a restricted term. Sourced by
# `pre-commit` (`restricted_term_gate_staged`), `commit-msg`
# (`restricted_term_gate_message`), `pre-push` (`restricted_term_gate_range`, over
# what the push publishes) and `post-commit` (`restricted_term_gate_warn`, the one
# stage git still runs for a commit made with `--no-verify`).
#
# ⚠⚠ THE TERM LIST IS NOT IN THIS REPOSITORY, AND MUST NEVER BE.
#
# The words this gate looks for are themselves the material it keeps out. A
# list of them committed here would be the disclosure it exists to prevent —
# the checker would publish, verbatim, the strings it was written to stop. So
# this file holds the MECHANISM and nothing else: it reads its patterns from a
# path OUTSIDE any git repository, defaulting to `~/.claude/restricted-terms.txt`
# (confirmed 2026-09-18 to have no `.git` at any ancestor).
#
# For the same reason this gate NEVER PRINTS WHAT IT MATCHED. A hook's output
# reaches terminals, CI logs and pasted bug reports; echoing the offending
# string there would move the disclosure rather than stop it. It prints the
# file, the line, and the INDEX of the pattern that fired. Look the index up in
# your own term file.
#
# ⚠ FAIL CLOSED. A missing or unreadable term file refuses the commit. The
# alternative — passing when the list cannot be read — makes the gate report
# success in precisely the situation where it checked nothing, which is the
# failure mode this repository has recorded more than once in other lanes.
#
# ⚠⚠⚠ THIS RUNS BEFORE `SKIP_PRECOMMIT`. Every other stage in `pre-commit` is
# bypassable, and rightly so: a formatting stage refuses something a later
# commit can fix. This one does not, because the remote is PUBLIC and a push
# does not un-publish — the same reason `ident-gate.sh` sits where it does. A
# formatting emergency is not a reason to disable a permanent-disclosure guard,
# so the bypass for this gate is its own variable and it announces itself.
#
# A SECOND LIST, the names of this installation's machines, is held to the
# lines a commit adds and to its message by the same functions. It is read from
# bx's host registry, outside the repository for the same reason; see "The host
# tier" below and ADR 0216.
#
# ⚠ It is only as wide as its patterns. A clean result means "no pattern
# matched", never "there is nothing restricted here". Finding something the
# gate missed is a reason to add a line to the term file, not to distrust the
# gate.

RESTRICTED_TERMS_FILE="${SCE_RESTRICTED_TERMS:-$HOME/.claude/restricted-terms.txt}"

# ── The loose tier, and the numbers that exclude a pattern from it ─────────
#
# The list is matched twice. The STRICT tier is the list as its owner wrote it:
# case-sensitive, anchors and all, over every staged blob. The LOOSE tier is
# the same list with its word boundaries removed and case ignored, over the
# lines a commit ADDS (and over the whole commit message). It exists for the
# two shapes the strict tier is documented to miss: a term with a letter stuck
# in front of it, and a term in another case. It is built from the list by
# string substitution, so nothing here reads what a pattern says.
#
# A loose pattern is a blunter one, and some patterns are blunt enough to match
# ordinary words: measured 2026-10-17 over 2003 commits, 364 carried a loose hit
# and two patterns produced nearly all of them. So the tier looks at added lines
# only (a file whose old lines happen to match does not refuse a commit that
# did not write them), and a pattern the owner finds too noisy is left out of
# it by NUMBER, in a file beside the list that holds numbers and comments and
# no term. A pattern nobody excluded is checked loosely: a new line in the list
# is covered the day it is written, and a number that is not in the file is
# never a reason to check less.
RESTRICTED_LOOSE_EXCLUDE_FILE="${SCE_RESTRICTED_LOOSE_EXCLUDE:-${RESTRICTED_TERMS_FILE}.loose-exclude}"

# Read the list into RT_PATS (as written), and the loose tier into RT_LOOSE_PATS
# with RT_LOOSE_IDX (each one's number in RT_PATS).
_rt_load() {
    RT_PATS=()
    RT_LOOSE_PATS=()
    RT_LOOSE_IDX=()
    local line loose n=0 left=" "
    if [[ -r "$RESTRICTED_LOOSE_EXCLUDE_FILE" ]]; then
        while IFS= read -r line || [[ -n "$line" ]]; do
            line="${line%%#*}"
            line="${line//[[:space:]]/}"
            [[ "$line" =~ ^[0-9]+$ ]] && left+="$line "
        done < "$RESTRICTED_LOOSE_EXCLUDE_FILE"
    fi
    while IFS= read -r line || [[ -n "$line" ]]; do
        [[ -z "${line// /}" ]] && continue
        [[ "$line" == \#* ]] && continue
        RT_PATS+=("$line")
        if [[ "$left" != *" $n "* ]]; then
            loose="${line//\\b/}"
            loose="${loose//\\</}"
            loose="${loose//\\>/}"
            RT_LOOSE_PATS+=("$loose")
            RT_LOOSE_IDX+=("$n")
        fi
        n=$((n + 1))
    done < "$RESTRICTED_TERMS_FILE"
}

# The lines the staged diff adds, as `start count` ranges per path, in
# RT_RANGES. A staged path the diff has no hunk for has an empty range (a mode
# change, a rename, a binary file add no line). A header this parser cannot
# map to a staged path (git quotes a path with a tab or a newline in it) sets
# RT_UNMAPPED, and every line then counts as added: a path it cannot place is
# scanned, never skipped.
_rt_added_ranges() {
    local f
    declare -gA RT_RANGES=()
    RT_UNMAPPED=0
    for f in "$@"; do RT_RANGES["$f"]=""; done
    local rpath rs rc
    while IFS=$'\t' read -r rpath rs rc; do
        if [[ "$rpath" == "?" ]]; then
            RT_UNMAPPED=1
        elif [[ -n "${RT_RANGES[$rpath]+x}" ]]; then
            RT_RANGES["$rpath"]+="$rs $rc;"
        else
            RT_UNMAPPED=1
        fi
    done < <(git -c core.quotePath=false diff --cached -U0 --no-color --no-ext-diff \
                 --src-prefix=a/ --dst-prefix=b/ --diff-filter=ACMR 2>/dev/null \
             | awk '
        /^diff --git / { inhdr = 1; cur = ""; next }
        inhdr && /^\+\+\+ / {
            p = substr($0, 5); sub(/\t.*$/, "", p)
            if (p == "/dev/null") { cur = ""; next }
            if (substr(p, 1, 1) == "\"") { print "?\t0\t0"; cur = ""; next }
            sub(/^b\//, "", p); cur = p; next
        }
        /^@@ / {
            inhdr = 0
            if (cur == "") next
            s = $3; sub(/^\+/, "", s); c = 1
            k = index(s, ",")
            if (k > 0) { c = substr(s, k + 1); s = substr(s, 1, k - 1) }
            print cur "\t" s "\t" c
        }')
}

# The line numbers of $1 ("3,5,") that $2 ("5,") does not already name.
_rt_without() {
    local out="" n
    local IFS=','
    for n in $1; do
        [[ ",$2" == *",$n,"* ]] || out+="$n,"
    done
    printf '%s' "$out"
}

# Whether $1 is a lockfile checksum assignment and nothing else: `checksum = "` and 64 hex digits.
# A package manager writes it, so no person chose its spelling, and a hash is no place for a term
# that matters: with case ignored and no word boundary, a pattern of a few letters from a to f is
# found inside digests at random (measured 2026-10-19 on a Cargo.lock line). Only the LOOSE tier
# skips it. The strict tier, which keeps case and boundaries, still reads such a line.
_rt_is_lockfile_checksum() {
    [[ "$1" =~ ^[[:space:]]*checksum[[:space:]]*=[[:space:]]*\"[0-9a-f]{64}\"[[:space:]]*$ ]]
}

# The one other lockfile whose digests the loose tier leaves out, for the same reason: what
# crate_universe resolves of Cargo.lock (docs/adr/0237), several hundred `"sha256": "<64 hex
# digits>"` lines that a program writes. It is spared by its path, since a line of that shape in
# any other file may be a person's.
RT_BAZEL_CRATES_LOCK="cargo-bazel-lock.json"
_rt_is_bazel_crate_digest() {
    [[ "$1" =~ ^[[:space:]]*\"sha256\":[[:space:]]*\"[0-9a-f]{64}\",?[[:space:]]*$ ]]
}

# Whether line $2 of staged path $1 is one the commit adds.
_rt_is_added() {
    [[ "$RT_UNMAPPED" == "1" ]] && return 0
    [[ -z "${RT_RANGES[$1]+x}" ]] && return 0
    local spec="${RT_RANGES[$1]}" r s c
    local IFS=';'
    for r in $spec; do
        s="${r% *}"
        c="${r#* }"
        (( $2 >= s && $2 < s + c )) && return 0
    done
    return 1
}

# Where a use of the override is written down, outside every repository like the
# list. It holds a time, the hook, the repository and the commit it ran at: no
# text of the content, so it can never carry a term. Best effort: a log that
# cannot be written is said, and the override still stands, because refusing an
# owner who set it on purpose would only teach them to unset the gate.
RESTRICTED_OVERRIDE_LOG="${SCE_RESTRICTED_OVERRIDE_LOG:-$HOME/.claude/restricted-override.log}"

_rt_log_override() {
    local hook="$1" top head
    top="$(git rev-parse --show-toplevel 2>/dev/null || printf '?')"
    head="$(git rev-parse --short HEAD 2>/dev/null || printf -- '-')"
    {
        printf '%s\t%s\t%s\t%s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$hook" "$top" "$head" \
            >> "$RESTRICTED_OVERRIDE_LOG"
    } 2>/dev/null || printf '  (this use of the override could not be written to %s)\n' \
        "$RESTRICTED_OVERRIDE_LOG" >&2
    return 0
}

# ── The host tier: the names of this installation's machines ───────────────
#
# The remote is public, and a build machine's name, the account bx reaches it
# with and the address it answers at describe infrastructure that is not the
# project's to publish (ADR 0216). Like the term list, the list of those names
# must not be written here: a list in the repository would publish what it
# exists to keep out. So it is READ, at commit time, from where the
# installation already keeps it: bx's host registry, the `hosts.toml` that
# `bx-paths registry` names (or `SCE_HOST_REGISTRY`, which a test and an
# installation without bx-paths set). This is a local rule in the sense of
# git-secrets and gitleaks: the mechanism is shared, the patterns are each
# machine's own.
#
# What is read, in this order, each name once (case ignored):
#   * each `[[host]]`'s `alias` (a machine) and `account` (an account), in
#     the registry's order;
#   * the `ssh_config` beside the registry, when there is one (bx reaches a
#     fleet machine with `ssh -F` on it): every `Host` name that is not a
#     pattern and every `HostName` (machines) and every `User` (an account);
#   * this machine's own name (`uname -n`, unless it is `localhost`) and the
#     home directory (`$HOME`, unless it is `/`): a path under it names the
#     person's account.
#
# Each name is read with its kind, and the kind decides where it is found:
#   * a MACHINE name (an alias, an ssh `Host` or `HostName`, `uname -n`) and the
#     HOME directory are matched exactly, as a whole word with case ignored,
#     wherever they stand: a machine's name identifies the machine anywhere;
#   * an ACCOUNT (a registry `account`, an ssh `User`) is matched only where the
#     text uses it as an account: `<name>@` (user@host), a home path
#     (`/home/<name>`, `/Users/<name>`, `C:\Users\<name>`, `~<name>`), or after a
#     key that names a user, an account or a login (`User <name>`, `user=<name>`,
#     `account = "<name>"`, `login: <name>`), case ignored and the name bounded
#     by characters that are not letters, digits or `_`. An account is often an
#     ordinary word, and a bare word names no account: matched anywhere, such a
#     name refused a fixture's event of the same spelling, and the one way past
#     was the override that turns the whole gate off (ADR 0216, amendment of
#     2026-12-19). Where text uses the name as an account it is still found.
#   * a name that is both a machine's and an account is a machine name: the
#     stricter reading wins, and the name keeps the one number it was read at.
# Each name is ONE grep, whatever its kind (`_rt_host_grep`, the one place a name
# is matched), over the lines a commit adds and over its message, and over
# nothing else: a general pattern (letters and a number) would refuse ordinary
# text, and a file that already holds a name is not the commit's to answer for.
# History is not rewritten by this gate or by its ADR.
#
# Where there is no registry (a hosted runner, a contributor without bx) the
# tier says so in one line and checks nothing; that is not a failure, because
# such a machine has no names of the installation to leak. A registry that
# exists and cannot be read REFUSES, as the term list does: a check that could
# not run is not reported as one that passed. As with the terms, the gate never
# prints a name it matched, only its number; `restricted_term_gate_host_names`
# prints the numbered list, each name with its kind, to the person who asks.
#
# RT_HOST_NAMES[k] is name k as read, RT_HOST_KINDS[k] its kind (`machine`,
# `account` or `home`), and RT_HOST_PATS[k], for an account, the extended
# regex that finds it where it is used as one (empty for the other kinds).
RT_HOST_NAMES=()
RT_HOST_KINDS=()
RT_HOST_PATS=()
RT_HOST_REGISTRY=""

# Read the names into RT_HOST_NAMES, RT_HOST_KINDS and RT_HOST_PATS and the
# registry's path into RT_HOST_REGISTRY. Returns 1 (after saying why under
# `label`) only when a registry exists and cannot be read; no registry is an
# empty list and a line.
_rt_host_load() {
    local label="$1" registry="" asked out
    RT_HOST_NAMES=()
    RT_HOST_KINDS=()
    RT_HOST_PATS=()
    RT_HOST_REGISTRY=""
    if [[ -n "${SCE_HOST_REGISTRY+x}" ]]; then
        registry="$SCE_HOST_REGISTRY"
        asked="SCE_HOST_REGISTRY"
    elif command -v bx-paths >/dev/null 2>&1; then
        registry="$(bx-paths registry 2>/dev/null)" || registry=""
        asked="bx-paths registry"
    else
        asked="no bx-paths on PATH"
    fi
    if [[ -z "$registry" || ! -e "$registry" ]]; then
        printf '%s: no host registry (%s), so machine names are not checked\n' "$label" "$asked" >&2
        return 0
    fi
    if ! out="$(python3 - "$registry" "$(uname -n 2>/dev/null || true)" "${HOME:-}" 2>/dev/null <<'PY'
import os
import re
import sys
import tomllib

registry, machine, home = sys.argv[1], sys.argv[2].strip(), sys.argv[3].strip()
# [kind, name] in the order first read; a name's number is its place here.
names, place = [], {}


def add(value, kind):
    if not isinstance(value, str):
        return
    value = value.strip().strip('"')
    if not value or "\n" in value or "\t" in value:
        return
    key = value.lower()
    if key in place:
        # Read again as a machine (or a home), an account keeps its number and
        # takes the stricter reading.
        if names[place[key]][0] == "account" and kind != "account":
            names[place[key]][0] = kind
        return
    place[key] = len(names)
    names.append([kind, value])


with open(registry, "rb") as handle:
    hosts = tomllib.load(handle).get("host", [])
if not isinstance(hosts, list):
    sys.exit(2)
for host in hosts:
    if isinstance(host, dict):
        add(host.get("alias"), "machine")
        add(host.get("account"), "account")

ssh_config = os.path.join(os.path.dirname(registry), "ssh_config")
if os.path.exists(ssh_config):
    with open(ssh_config, encoding="utf-8") as handle:
        for line in handle:
            found = re.match(r"\s*(\w+)\s*(?:=|\s)\s*(.*?)\s*$", line.split("#", 1)[0])
            if not found:
                continue
            key, value = found.group(1).lower(), found.group(2)
            if key == "host":
                for token in value.split():
                    if not any(mark in token for mark in "*?!"):
                        add(token, "machine")
            elif key == "hostname":
                add(value, "machine")
            elif key == "user":
                add(value, "account")

if machine and not machine.lower().startswith("localhost"):
    add(machine, "machine")
if home and home != "/":
    add(home.rstrip("/"), "home")
# kind, name, and the name with every character an extended regex reads
# specially escaped, one name to a line.
special = re.compile(r"([][\\.^$*+?(){}|])")


def ere(name):
    return special.sub(r"\\\1", name)


print("\n".join(f"{kind}\t{name}\t{ere(name)}" for kind, name in names))
PY
)"; then
        printf '\nERROR %s: the host registry exists and could not be read:\n    %s\n' "$label" "$registry" >&2
        printf '  It is read with python3 (3.11 or later, for tomllib). A registry that\n' >&2
        printf '  cannot be read is a check that did not run, so this gate refuses.\n' >&2
        return 1
    fi
    RT_HOST_REGISTRY="$registry"
    [[ -z "$out" ]] && return 0
    # Where an account is used as one, written once: `<name>@`, a home path,
    # `~<name>`, or a key that names a user, an account or a login, then
    # `=`, `:` or blanks and a quote or none. The name is bounded by a
    # character that is not a letter, a digit or `_` on both sides.
    local edge='[^[:alnum:]_]' end='([^[:alnum:]_]|$)'
    local key="(user|username|user_name|account|login)[\"']?([[:space:]]*[:=]+[[:space:]]*|[[:space:]]+)[\"']?"
    local kind name escaped
    while IFS=$'\t' read -r kind name escaped; do
        RT_HOST_KINDS+=("$kind")
        RT_HOST_NAMES+=("$name")
        if [[ "$kind" == account ]]; then
            RT_HOST_PATS+=("(^|$edge)$escaped@|[/\\](home|users)[/\\]+$escaped$end|~$escaped$end|$key$escaped$end")
        else
            RT_HOST_PATS+=("")
        fi
    done <<<"$out"
    return 0
}

# The one grep that finds host name k in `where` (a file, or with `-r` a
# scratch root), every other argument being a grep option of the caller's. It
# prints grep's `<line>:<text>` (with `-Z`, after each path and a NUL) and
# never the name. Every reading of the tier calls it, so a staged file and a
# message hold a name to the same rule, and a name is one grep whatever its kind.
_rt_host_grep() {
    local k="$1" where="$2"
    shift 2
    if [[ "${RT_HOST_KINDS[$k]}" == account ]]; then
        grep "$@" -n -i -E -e "${RT_HOST_PATS[$k]}" -- "$where"
    else
        grep "$@" -n -i -w -F -e "${RT_HOST_NAMES[$k]}" -- "$where"
    fi
}

# What a refusal of the host tier says, after its hits were named.
_rt_host_refused() {
    local label="$1" what="$2"
    printf '\nERROR %s: %s names a machine of the host registry\n' "$label" "$what" >&2
    printf '  (or uses one of its accounts as an account).\n' >&2
    printf '  A machine name is found as a whole word anywhere; an account only where\n' >&2
    printf '  it is used as one: name@host, /home/name, /Users/name, C:\\Users\\name,\n' >&2
    printf '  ~name, or after a user, account or login key (User name, user=name).\n' >&2
    printf '  The name is deliberately NOT printed. Host name numbers count the names\n' >&2
    printf '  read from (with the ssh_config beside it, this machine and its home):\n    %s\n' "$RT_HOST_REGISTRY" >&2
    printf '  restricted_term_gate_host_names (source this file) prints the list,\n' >&2
    printf '  each name with its kind. Say "a build machine" or "the build account"\n' >&2
    printf '  instead (ADR 0216). SCE_RESTRICTED_OVERRIDE=1\n' >&2
    printf '  covers this gate and says so.\n' >&2
}

# The numbered names the host tier checks, for the person who asks: the one place
# this gate prints them, on standard output and only when called. Each line is
# `#<k> <kind> <name>`, the number the refusals print and the kind that says
# where the name is found (`machine` and `home` anywhere, `account` where it
# is used as one).
restricted_term_gate_host_names() {
    _rt_host_load host-names || return 1
    local k
    for k in "${!RT_HOST_NAMES[@]}"; do
        printf '#%d %s %s\n' "$k" "${RT_HOST_KINDS[$k]}" "${RT_HOST_NAMES[$k]}"
    done
}

restricted_term_gate_staged() {
    if [[ "${SCE_RESTRICTED_OVERRIDE:-0}" == "1" ]]; then
        printf '\n⚠ pre-commit: SCE_RESTRICTED_OVERRIDE=1 — restricted-term gate DISABLED.\n' >&2
        printf '  The remote is public and a push does not un-publish. You are\n' >&2
        printf '  asserting that you have read the staged content yourself.\n\n' >&2
        _rt_log_override pre-commit
        return 0
    fi

    if [[ ! -r "$RESTRICTED_TERMS_FILE" ]]; then
        printf '\nERROR pre-commit: restricted-term gate cannot read its term list.\n' >&2
        printf '  Expected at: %s\n' "$RESTRICTED_TERMS_FILE" >&2
        printf '  This gate FAILS CLOSED: a list it cannot read is a check it did\n' >&2
        printf '  not perform, and reporting success for that is worse than\n' >&2
        printf '  refusing. Create the file (one extended regex per line, `#` for\n' >&2
        printf '  comments) or point SCE_RESTRICTED_TERMS at it.\n' >&2
        printf '  ⚠ Keep it OUTSIDE every git repository.\n' >&2
        return 1
    fi

    # ⚠⚠ KNOWN WEAKNESS OF THE STRICT TIER, MEASURED 2026-09-18 AND
    # DELIBERATELY NOT PATCHED IN IT. The loose tier (above, and run below
    # over the lines a commit adds) is the answer to it: the two repairs
    # described here are done there, where they cannot turn an old file red.
    # Several of the list's patterns are anchored `\b<term>`, and a
    # word boundary needs a non-word character on the other side — so a
    # term does not match when one letter is stuck in front of it. That
    # is not a hypothetical spelling: the platform model this repository
    # is used against writes the same identifiers as member variables
    # with exactly such a prefix, so the shape most likely to be
    # committed is the shape that passes.
    #
    # Two repairs were tried in the gate and both were rejected BY
    # MEASUREMENT rather than by argument:
    #
    #   * Dropping the anchors from every pattern closes the hole and
    #     turns four of this repository's own committed files red — a
    #     vendored JSON header, a W3C specification snapshot, a solution
    #     file and a benchmark, none of which can hold a restricted term.
    #     A gate that refuses every commit is an off gate with extra
    #     steps.
    #   * Dropping them only for long plain identifiers keeps the tree
    #     green and closes nothing: the anchored patterns are not that
    #     shape.
    #
    # ⚠ A SECOND WEAKNESS OF THE SAME FAMILY, measured the same day: the
    # patterns are CASE-SENSITIVE. A term written one way is caught, and
    # the same identifier lower-cased or upper-cased is not. That matters
    # because a lower-cased spelling is not exotic — it is what any
    # normalising step produces, so a tool that folds case before writing
    # a file hands the gate something it will wave through.
    #
    # What is left needs a decision per pattern, which needs READING the
    # list — and reading it copies every restricted term into whatever
    # is doing the reading, which is worse than the hole. So both belong
    # to whoever owns the list, and this note is here so the weaknesses
    # are recorded rather than rediscovered.
    _rt_load
    local -a pats=("${RT_PATS[@]}")

    if [[ ${#pats[@]} -eq 0 ]]; then
        printf '\nERROR pre-commit: the restricted-term list is empty (%s).\n' "$RESTRICTED_TERMS_FILE" >&2
        printf '  An empty list would pass every commit while looking like a check.\n' >&2
        return 1
    fi

    # `-z`, because without it git QUOTES a path that is not plain ASCII, and a
    # quoted path names no index entry. The list used to be read without it,
    # so such a file was skipped and its content never scanned — measured
    # 2026-09-28 by `the_restricted_term_gate_runs_each_pattern_once`.
    local -a staged=()
    mapfile -d '' -t staged < <(git diff --cached --name-only -z --diff-filter=ACMR)
    [[ ${#staged[@]} -eq 0 ]] && return 0
    _rt_host_load pre-commit || return 1

    # The STAGED blob is scanned, not the diff: content a commit merely carries
    # along is still published by that commit, and a diff-scoped check would
    # wave it through because those lines are not the ones that changed.
    #
    # Every staged blob is written ONCE under a scratch root, and each pattern
    # is then ONE recursive grep over it. The earlier form ran a grep per file
    # per pattern inside a command substitution, and a commit of 3,509 files
    # spent about seventy minutes here on 2026-09-28. The cost now follows the
    # pattern count; the file count only sizes one checkout.
    #
    # `checkout-index` writes the index version of each path. Two settings keep
    # those bytes equal to `git show :<path>`: `core.symlinks=false` writes a
    # symlink as a file holding its target text, which is what the commit
    # publishes, and `core.autocrlf=false` turns line-ending conversion off. A
    # path whose attributes still ask for a conversion (a filter, `text`,
    # `eol`) is rewritten from the raw blob, so no attribute can change what is
    # scanned.
    local root
    root="$(mktemp -d)" || return 1
    printf '%s\0' "${staged[@]}" \
        | git -c core.symlinks=false -c core.autocrlf=false \
              checkout-index -z --stdin --force --prefix="$root/" 2>/dev/null
    local path attr value
    while IFS= read -r -d '' path && IFS= read -r -d '' attr && IFS= read -r -d '' value; do
        [[ "$value" == "unspecified" || "$value" == "unset" ]] && continue
        # A gitlink (a submodule pointer) is checked out as an empty directory, has no blob to
        # write, and holds no content this commit publishes: its own repository does. An
        # attribute that names it (a catch-all `* text=auto`) must not make the write below
        # fail, because under `set -e`, as a hook sources this file, that ends the gate.
        [[ -d "$root/$path" ]] && continue
        git cat-file blob ":$path" > "$root/$path" 2>/dev/null || rm -f "$root/$path"
    done < <(printf '%s\0' "${staged[@]}" | git check-attr -z --cached --stdin filter text eol)

    # A path the checkout did not write is written from its blob here, so a
    # blob can never drop out of the scan in silence. What still fails is not
    # a blob (a gitlink), which the earlier form skipped the same way.
    local f
    for f in "${staged[@]}"; do
        [[ -e "$root/$f" ]] && continue
        mkdir -p "$(dirname "$root/$f")"
        git cat-file blob ":$f" > "$root/$f" 2>/dev/null || rm -f "$root/$f"
    done

    # -I skips binaries; -Z ends each file name with NUL, so no character in a
    # path can be mistaken for the separator; only the line NUMBER is kept,
    # never the text.
    local -A found=()
    local i hit
    for i in "${!pats[@]}"; do
        while IFS= read -r -d '' path && IFS= read -r hit; do
            found["$i:${path#"$root"/}"]+="${hit%%:*},"
        done < <(grep -r -I -n -Z -E -- "${pats[$i]}" "$root" 2>/dev/null)
    done
    # The loose tier, over the same scratch root and over the added lines only.
    local -A lfound=()
    local j rel n
    if [[ ${#RT_LOOSE_PATS[@]} -gt 0 || ${#RT_HOST_NAMES[@]} -gt 0 ]]; then
        _rt_added_ranges "${staged[@]}"
    fi
    if [[ ${#RT_LOOSE_PATS[@]} -gt 0 ]]; then
        for j in "${!RT_LOOSE_PATS[@]}"; do
            while IFS= read -r -d '' path && IFS= read -r hit; do
                rel="${path#"$root"/}"
                n="${hit%%:*}"
                _rt_is_lockfile_checksum "${hit#*:}" && continue
                [[ "$rel" == "$RT_BAZEL_CRATES_LOCK" ]] \
                    && _rt_is_bazel_crate_digest "${hit#*:}" && continue
                if _rt_is_added "$rel" "$n"; then
                    lfound["${RT_LOOSE_IDX[$j]}:$rel"]+="$n,"
                fi
            done < <(grep -r -I -n -i -Z -E -- "${RT_LOOSE_PATS[$j]}" "$root" 2>/dev/null)
        done
    fi
    # The host tier: each name by its kind (`_rt_host_grep`), one grep per
    # name over the same scratch root, and the added lines only.
    local -A hfound=()
    local k
    for k in "${!RT_HOST_NAMES[@]}"; do
        while IFS= read -r -d '' path && IFS= read -r hit; do
            rel="${path#"$root"/}"
            n="${hit%%:*}"
            if _rt_is_added "$rel" "$n"; then
                hfound["$k:$rel"]+="$n,"
            fi
        done < <(_rt_host_grep "$k" "$root" -r -I -Z 2>/dev/null)
    done
    rm -rf "$root"

    local hits=0 hhits=0 nums
    for f in "${staged[@]}"; do
        for i in "${!pats[@]}"; do
            nums="${found["$i:$f"]:-}"
            if [[ -n "$nums" ]]; then
                printf '  %s: line(s) %s — term #%d\n' "$f" "${nums%,}" "$i" >&2
                hits=$((hits + 1))
            fi
            nums="${lfound["$i:$f"]:-}"
            # A subshell per file per pattern is what cost seventy minutes once:
            # it is spent only where there is something to subtract from.
            [[ -n "$nums" ]] && nums="$(_rt_without "$nums" "${found["$i:$f"]:-}")"
            if [[ -n "$nums" ]]; then
                printf '  %s: line(s) %s — loose term #%d\n' "$f" "${nums%,}" "$i" >&2
                hits=$((hits + 1))
            fi
        done
        for k in "${!RT_HOST_NAMES[@]}"; do
            nums="${hfound["$k:$f"]:-}"
            if [[ -n "$nums" ]]; then
                printf '  %s: line(s) %s — host name #%d\n' "$f" "${nums%,}" "$k" >&2
                hhits=$((hhits + 1))
            fi
        done
    done

    if [[ $hits -gt 0 ]]; then
        printf '\nERROR pre-commit: staged content matches the restricted-term list.\n' >&2
        printf '  The matched text is deliberately NOT printed — see this gate.\n' >&2
        printf '  Term indexes refer to the non-comment lines of:\n    %s\n' "$RESTRICTED_TERMS_FILE" >&2
        printf '  "loose term" is the same pattern with case ignored and no word boundary,\n' >&2
        printf '  over the lines this commit adds. A pattern that is too blunt for that is\n' >&2
        printf '  left out by number in:\n    %s\n' "$RESTRICTED_LOOSE_EXCLUDE_FILE" >&2
        printf '  Remove the content and re-stage. SKIP_PRECOMMIT does NOT cover\n' >&2
        printf '  this gate; SCE_RESTRICTED_OVERRIDE=1 does, and says so loudly.\n' >&2
    fi
    if [[ $hhits -gt 0 ]]; then
        _rt_host_refused pre-commit "a line this commit adds"
    fi
    if [[ $hits -gt 0 || $hhits -gt 0 ]]; then
        return 1
    fi
    return 0
}

# The commit message, held to the same list: strict, and loose with every line
# counted as added. `commit-msg` calls it with the message file; lines git
# would drop as comments are not part of the message and are not scanned.
restricted_term_gate_message() {
    local message="${1:?restricted_term_gate_message needs the message file}"
    if [[ "${SCE_RESTRICTED_OVERRIDE:-0}" == "1" ]]; then
        printf '\n⚠ commit-msg: SCE_RESTRICTED_OVERRIDE=1 — restricted-term gate DISABLED.\n' >&2
        printf '  The remote is public and a push does not un-publish. You are\n' >&2
        printf '  asserting that you have read the message yourself.\n\n' >&2
        _rt_log_override commit-msg
        return 0
    fi
    if [[ ! -r "$RESTRICTED_TERMS_FILE" ]]; then
        printf '\nERROR commit-msg: restricted-term gate cannot read its term list.\n' >&2
        printf '  Expected at: %s\n' "$RESTRICTED_TERMS_FILE" >&2
        printf '  This gate FAILS CLOSED, as the one in pre-commit does.\n' >&2
        return 1
    fi
    _rt_load
    if [[ ${#RT_PATS[@]} -eq 0 ]]; then
        printf '\nERROR commit-msg: the restricted-term list is empty (%s).\n' "$RESTRICTED_TERMS_FILE" >&2
        return 1
    fi
    _rt_host_load commit-msg || return 1

    local body
    body="$(mktemp)" || return 1
    # A comment line becomes an empty one, so a line keeps its number.
    sed 's/^#.*$//' "$message" > "$body"

    local i j hit nums strict hits=0
    for i in "${!RT_PATS[@]}"; do
        nums=""
        while IFS= read -r hit; do nums+="${hit%%:*},"; done \
            < <(grep -n -E -- "${RT_PATS[$i]}" "$body" 2>/dev/null)
        if [[ -n "$nums" ]]; then
            printf '  commit message: line(s) %s — term #%d\n' "${nums%,}" "$i" >&2
            hits=$((hits + 1))
        fi
    done
    for j in "${!RT_LOOSE_PATS[@]}"; do
        nums=""
        while IFS= read -r hit; do nums+="${hit%%:*},"; done \
            < <(grep -n -i -E -- "${RT_LOOSE_PATS[$j]}" "$body" 2>/dev/null)
        # What the strict tier named for this pattern is not named twice.
        strict=""
        while IFS= read -r hit; do strict+="${hit%%:*},"; done \
            < <(grep -n -E -- "${RT_PATS[${RT_LOOSE_IDX[$j]}]}" "$body" 2>/dev/null)
        nums="$(_rt_without "$nums" "$strict")"
        if [[ -n "$nums" ]]; then
            printf '  commit message: line(s) %s — loose term #%d\n' "${nums%,}" "${RT_LOOSE_IDX[$j]}" >&2
            hits=$((hits + 1))
        fi
    done
    local k hhits=0
    for k in "${!RT_HOST_NAMES[@]}"; do
        nums=""
        while IFS= read -r hit; do nums+="${hit%%:*},"; done \
            < <(_rt_host_grep "$k" "$body" 2>/dev/null)
        if [[ -n "$nums" ]]; then
            printf '  commit message: line(s) %s — host name #%d\n' "${nums%,}" "$k" >&2
            hhits=$((hhits + 1))
        fi
    done
    rm -f "$body"

    if [[ $hits -gt 0 ]]; then
        printf '\nERROR commit-msg: the message matches the restricted-term list.\n' >&2
        printf '  The matched text is deliberately NOT printed — see this gate.\n' >&2
        printf '  Term indexes refer to the non-comment lines of:\n    %s\n' "$RESTRICTED_TERMS_FILE" >&2
        printf '  Rewrite the message. SCE_RESTRICTED_OVERRIDE=1 covers this gate and says so.\n' >&2
    fi
    if [[ $hhits -gt 0 ]]; then
        _rt_host_refused commit-msg "the message"
    fi
    if [[ $hits -gt 0 || $hhits -gt 0 ]]; then
        return 1
    fi
    return 0
}

# The commits of a range, held to the list: every line each one ADDS and the whole
# of each message, strict and loose. `pre-push` calls it with what the push would
# publish, and `post-commit` with the commit just made. Both exist because the two
# gates above are hooks of `git commit`, which `--no-verify`, a cherry-pick, a
# rebase, a merge, or a clone that never ran the installer reach the remote without
# meeting. The push is the last place a local hook can stand before the text is
# public, and this is the check that reads what the push carries rather than what a
# commit staged.
#
# The arguments after the label are revision arguments for `git log`: `A..B`, or
# `B --not --remotes` for a ref the remote does not have yet.
#
# What it reads is the lines each commit adds, not the files it leaves behind: a
# commit that adds a term and a later one that removes it still published it, and a
# check of the tip would call that clean. Cost follows the pattern count and the
# size of the added text, not the number of commits: the text is gathered once and
# each pattern is one `grep` over it. A merge shows only what its resolution wrote
# itself (`--cc`), since the lines it brings in belong to commits that are in the
# range or already published.
#
# Reports `  <commit> <path>: line(s) n — [loose ]term #i` with the line of the
# file after the commit, and `(commit message)` for a message. Never the text.
restricted_term_gate_range() {
    local label="$1"
    shift
    if [[ "${SCE_RESTRICTED_OVERRIDE:-0}" == "1" ]]; then
        printf '\n⚠ %s: SCE_RESTRICTED_OVERRIDE=1 — restricted-term gate DISABLED.\n' "$label" >&2
        printf '  The remote is public and a push does not un-publish. You are\n' >&2
        printf '  asserting that you have read what this range publishes yourself.\n\n' >&2
        _rt_log_override "$label"
        return 0
    fi
    if [[ ! -r "$RESTRICTED_TERMS_FILE" ]]; then
        printf '\nERROR %s: restricted-term gate cannot read its term list.\n' "$label" >&2
        printf '  Expected at: %s\n' "$RESTRICTED_TERMS_FILE" >&2
        printf '  This gate FAILS CLOSED, as the one in pre-commit does.\n' >&2
        return 1
    fi
    _rt_load
    if [[ ${#RT_PATS[@]} -eq 0 ]]; then
        printf '\nERROR %s: the restricted-term list is empty (%s).\n' "$label" "$RESTRICTED_TERMS_FILE" >&2
        return 1
    fi

    local work
    work="$(mktemp -d)" || return 1
    # The log first, into a file: a range git cannot read must refuse, and a
    # pipeline into awk would hand that failure to `pipefail` only if the caller
    # set it.
    if ! git -c core.quotePath=false log --cc -p -U0 --no-color --no-ext-diff --no-renames \
            --format='%x01%H%n%B%x02' "$@" > "$work/log" 2>/dev/null; then
        printf '\nERROR %s: the range (%s) could not be read, so it was not checked.\n' "$label" "$*" >&2
        rm -rf "$work"
        return 1
    fi
    # One line of text per added line, one line of `commit<TAB>path<TAB>line`
    # beside it, so a hit on line N of the text is placed by line N of the map.
    awk -v text="$work/text" -v where="$work/where" '
        BEGIN { mode = 0; printf "" > text; printf "" > where }
        /^\001/ { sha = substr($0, 2, 12); mode = 1; ml = 0; path = ""; next }
        mode == 1 {
            if ($0 == "\002") { mode = 2; next }
            line = $0; last = 0
            if (substr(line, length(line), 1) == "\002") { line = substr(line, 1, length(line) - 1); last = 1 }
            ml++
            print line > text
            print sha "\t(commit message)\t" ml > where
            if (last) mode = 2
            next
        }
        mode == 2 && /^diff / { inhdr = 1; path = ""; next }
        mode == 2 && inhdr && /^\+\+\+ / {
            p = substr($0, 5); sub(/\t.*$/, "", p)
            if (p == "/dev/null") path = ""
            else if (substr(p, 1, 1) == "\"") path = "(a path git quotes)"
            else { sub(/^b\//, "", p); path = p }
            next
        }
        mode == 2 && /^@@/ {
            inhdr = 0
            cols = 0
            while (substr($0, cols + 2, 1) == "@") cols++
            if (cols < 1) cols = 1
            if (match($0, / \+[0-9]+(,[0-9]+)?/)) {
                s = substr($0, RSTART + 2, RLENGTH - 2); sub(/,.*$/, "", s); cur = s + 0
            } else cur = 1
            next
        }
        mode == 2 && !inhdr {
            if (substr($0, 1, 1) == "\\") next
            prefix = substr($0, 1, cols); body = substr($0, cols + 1)
            if (index(prefix, "-") > 0) next
            if (index(prefix, "+") > 0) {
                print body > text
                print sha "\t" path "\t" cur > where
            }
            cur++
        }' "$work/log"
    rm -f "$work/log"

    local i j hit
    : > "$work/hits"
    for i in "${!RT_PATS[@]}"; do
        while IFS= read -r hit; do
            printf 'S %d %s\n' "$i" "${hit%%:*}" >> "$work/hits"
        done < <(grep -n -E -- "${RT_PATS[$i]}" "$work/text" 2>/dev/null)
    done
    for j in "${!RT_LOOSE_PATS[@]}"; do
        while IFS= read -r hit; do
            _rt_is_lockfile_checksum "${hit#*:}" && continue
            # The path of the line is in the map beside the text, read only for a line of the shape.
            _rt_is_bazel_crate_digest "${hit#*:}" \
                && [[ "$(sed -n "${hit%%:*}p" "$work/where" | cut -f2)" == "$RT_BAZEL_CRATES_LOCK" ]] \
                && continue
            printf 'L %d %s\n' "${RT_LOOSE_IDX[$j]}" "${hit%%:*}" >> "$work/hits"
        done < <(grep -n -i -E -- "${RT_LOOSE_PATS[$j]}" "$work/text" 2>/dev/null)
    done
    # Place each hit; a loose hit on a line the strict tier named for the same
    # pattern is not named twice.
    awk -F'\t' -v hits="$work/hits" '
        BEGIN {
            while ((getline l < hits) > 0) {
                split(l, f, " ")
                if (f[1] == "S") { S[f[2] SUBSEP f[3]] = 1; L[f[3]] = L[f[3]] " S" f[2] }
                else if (!((f[2] SUBSEP f[3]) in S)) L[f[3]] = L[f[3]] " L" f[2]
            }
        }
        FNR in L {
            n = split(L[FNR], items, " ")
            for (k = 1; k <= n; k++)
                print substr(items[k], 1, 1) "\t" substr(items[k], 2) "\t" $1 "\t" $2 "\t" $3
        }' "$work/where" > "$work/placed"

    local -A nums=()
    local -a order=()
    local tier idx sha path n key
    while IFS=$'\t' read -r tier idx sha path n; do
        key="$tier|$idx|$sha|$path"
        [[ -z "${nums[$key]+x}" ]] && order+=("$key")
        nums["$key"]+="$n,"
    done < "$work/placed"
    rm -rf "$work"

    local hits_total=${#order[@]} shown=0 kind
    for key in "${order[@]}"; do
        (( shown >= 100 )) && break
        IFS='|' read -r tier idx sha path <<<"$key"
        kind="term"
        [[ "$tier" == "L" ]] && kind="loose term"
        printf '  %s %s: line(s) %s — %s #%d\n' "$sha" "$path" "${nums[$key]%,}" "$kind" "$idx" >&2
        shown=$((shown + 1))
    done
    (( hits_total > shown )) && printf '  … and %d more\n' $((hits_total - shown)) >&2

    if [[ $hits_total -gt 0 ]]; then
        printf '\nERROR %s: commits in this range match the restricted-term list.\n' "$label" >&2
        printf '  The matched text is deliberately NOT printed — see this gate.\n' >&2
        printf '  Term indexes refer to the non-comment lines of:\n    %s\n' "$RESTRICTED_TERMS_FILE" >&2
        printf '  The commit is named by the start of its hash; the line is the one of\n' >&2
        printf '  the file as that commit left it, or of its message.\n' >&2
        return 1
    fi
    return 0
}

# What a push publishes, read from the lines git hands `pre-push` on standard input: one
# `<local ref> <local sha> <remote ref> <remote sha>` per ref. Refuses (returns 1, after
# naming each hit) when any commit the push would publish carries a restricted term, and
# says so under `label`.
#
# This is the push's term check as a function of its own, and not a loop inside the hook,
# because the hook is the one stage a push made with `--no-verify` never runs: git has no
# other client-side stage before a push, so the one way to hold that push to this gate is
# to be able to ask it without the hook. `pre-push` calls it with what git gave it, and a
# caller that issues the push itself (the guard that refuses a `--no-verify` push which has
# not met this gate) calls it with the refs it is about to publish, written the same way.
# One reading of the refs, so the two cannot disagree about what a push publishes.
restricted_term_gate_pushed_refs() {
    local label="$1" failed=0 _tref tlocal _trref tremote
    while read -r _tref tlocal _trref tremote; do
        [[ -z "${tlocal:-}" ]] && continue
        [[ "$tlocal" =~ ^0+$ ]] && continue   # a deletion publishes no commits
        if [[ -z "${tremote:-}" || "$tremote" =~ ^0+$ ]] \
            || ! git cat-file -e "${tremote}^{commit}" 2>/dev/null; then
            # A new ref, or a remote commit this clone does not have (a force
            # push): what is new is what no remote-tracking ref reaches.
            restricted_term_gate_range "$label" "$tlocal" --not --remotes || failed=1
        else
            restricted_term_gate_range "$label" "${tremote}..${tlocal}" || failed=1
        fi
    done
    if (( failed )); then
        printf '\n%s: take the text out of the commits above (amend or rebase) and push\n' "$label" >&2
        printf '%s: again — the remote is public and a push does not un-publish.\n' "$label" >&2
        return 1
    fi
    return 0
}

# What `post-commit` says. A commit made with `--no-verify` never met the two
# hooks above, and a post-commit hook is the one git still runs for it. The commit
# exists by now, so this cannot refuse it: it says, loudly, that the commit as made
# would be refused at the push, and how to take the text out while it is still
# local. It always returns 0.
restricted_term_gate_warn() {
    local out rc=0
    out="$(restricted_term_gate_range post-commit 'HEAD^!' 2>&1)" || rc=$?
    if (( rc != 0 )); then
        printf '%s\n' "$out" >&2
        printf '\n⚠ post-commit: the commit just made would be REFUSED at the push.\n' >&2
        printf '  It has not been pushed. Take the text out now: "git commit --amend"\n' >&2
        printf '  for the message or a file, or "git reset --soft HEAD~1" and recommit.\n' >&2
        printf '  A commit made past the hooks (--no-verify) reaches here and nowhere\n' >&2
        printf '  before the push.\n' >&2
    elif [[ "$out" == *DISABLED* ]]; then
        printf '%s\n' "$out" >&2
    fi
    return 0
}

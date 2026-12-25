# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# How many parallel jobs a build run by this repository's own tooling may ask
# this machine for — the ONE place that decides it.
#
# NOT `$(nproc)`, which means "every core, whatever else is on the box". None
# of this tooling runs on a dedicated runner: this workstation carries sixteen
# concurrent sessions and six repositories at once, and a push here runs
# twenty-seven gates back to back.
#
# MEASURED 2026-08-19. One push gate reached `cargo test --workspace` while the
# machine was otherwise idle and produced eight concurrent rustc processes plus
# a linker at 335% CPU, driving 600MB/s of reads and 400MB/s of writes through
# the build cache; forty processes sat blocked on disk and CPU idle fell to
# 43%. Earlier the same day an uncapped build in a sibling repository pushed
# 13GB into swap and took the box to load 29 while 82% of its CPU sat idle —
# every bit of that load was processes waiting on the paging disk. Asking for
# all thirty-two cores does not make a build finish sooner once the disk is the
# thing that is short.
#
# ⚠ Linux load counts uninterruptible sleep, so a box thrashing its disk reads
# as busier than its idle CPU suggests. That error is in the safe direction
# here: a machine already waiting on a disk is precisely the one that should
# not be handed thirty-two more compile jobs.
#
# ⚠ WHY THIS FILE EXISTS RATHER THAN THE FUNCTION LIVING IN `gates/lib.sh`.
# The rule started there and the gates were its only readers. They are not any
# more: `smoke_embed_consumer.sh` and `check_clang_format.sh` are reached by a
# gate and a hook but are standalone scripts, and they cannot source
# `gates/lib.sh` — it `cd`s to the repository root and derives a gate slug from
# its caller, so sourcing it moves a script that is not a gate and makes it
# report as one. A rule with readers outside the gate library needs a home
# outside the gate library, which is the same conclusion
# `scripts/lib/sce_http_endpoint.sh` reached about the fixture endpoint.
#
# `$SCE_BUILD_JOBS` overrides, for a runner that really does own its cores.
#
# `$BX_GRANT_CORES` comes next: the cores bx granted the run this build is
# part of (bx RFC 0042; a unit of a check set is granted the `cores` its plan
# line names, bx RFC 0062 4.5, and `tools/git-hooks/gate_registry.py` says
# what each gate names). Inside a bx run that grant IS the decision, and the
# reading below would make it a second one: bx placed the run knowing the
# machine's other runs, and subtracting their run queue again asks for fewer
# cores than were granted. MEASURED 2026-11-21: on a build machine with 32
# cores at load 31, the reading below answered 1, whatever bx had granted.
#
# A GitHub-hosted runner (`RUNNER_ENVIRONMENT=github-hosted`, which the runner
# sets) comes after that, and answers every processor it has. Each job is a
# virtual machine of its own, so no other run shares it, and the load the
# reading below subtracts is the job's own previous step. A ctest mutation
# round's first build follows the configure, whose plan batch runs one
# generator per processor (`SCE_CODEGEN_PLAN_JOBS`, cmake/SCECodegenPlan.cmake,
# since 6135e2dc371 on 2026-11-03), so on a runner of four processors the
# reading is taken right after the machine was full. That first build of
# `static_datamodel_generated_cpp_test` was 24 minutes on 2026-10-26 (run
# 40406006492) and 56 to 78 in three jobs of one commit on 2026-11-24 (run
# 45318713297); the round did not then say how many jobs it asked for, and now
# does (`scripts/mutate`, "N job(s) at a time").
#
# Usage:
#   source "<repo>/scripts/lib/sce_build_jobs.sh"
#   cmake --build "$dir" --parallel "$(sce_build_jobs_value)"

sce_build_jobs_value() {
    if [ -n "${SCE_BUILD_JOBS:-}" ]; then
        printf '%s' "$SCE_BUILD_JOBS"
        return 0
    fi
    case "${BX_GRANT_CORES:-}" in
        '' | *[!0-9]* | 0) ;;
        *)
            printf '%s' "$BX_GRANT_CORES"
            return 0
            ;;
    esac
    if [ "${RUNNER_ENVIRONMENT:-}" = "github-hosted" ]; then
        printf '%s' "$(nproc)"
        return 0
    fi
    local cores queued jobs
    cores="$(nproc)"
    queued="$(awk '{printf "%d", ($1 == int($1)) ? $1 : int($1) + 1}' /proc/loadavg)"
    jobs=$(( cores - queued ))
    if [ "$jobs" -lt 1 ]; then jobs=1; fi
    printf '%s' "$jobs"
}

# The same count, as far as the memory of a declared action holds them:
# `sce_build_jobs_in_memory <MB a job takes> <MB taken beside them>`.
#
# An action of bx.toml that declares `memory` promises to stay inside the
# amount it is given (`$BX_GRANT_MEM_MB`, bx RFC 0021, 4.1), and bx then bounds
# its cores by nothing else: the step that takes memory by the job is what
# keeps the promise. So the amount is read where bx says that an action runs
# (`$BX_ACTION`) and nowhere else. A gate has promised nothing: what its unit
# is given is learned from what its runs took, and a run that did less because
# it was given less would teach the next one to ask for less still.
sce_build_jobs_in_memory() {
    local each="$1" beside="$2" jobs held
    jobs="$(sce_build_jobs_value)"
    case "${BX_ACTION:+${BX_GRANT_MEM_MB:-}}" in
        '' | *[!0-9]*) ;;
        *)
            held=$(( (10#$BX_GRANT_MEM_MB - beside) / each ))
            if [ "$held" -lt 1 ]; then held=1; fi
            if [ "$jobs" -gt "$held" ]; then jobs="$held"; fi
            ;;
    esac
    printf '%s' "$jobs"
}

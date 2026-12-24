#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# A commit that changes what a formal check says changes nothing beside it but
# documents, and names its reason in a bullet `- Spec: <why>` (docs/adr/0115,
# D11). Sourced by `commit-msg` (`formal_isolation_gate_commit`, over the
# commit being made).
#
# The same command holds what a repository takes on trust to a list that only
# shrinks (docs/adr/0238, D3), so a commit that adds an assumption to the seams
# manifest is refused here too.
#
# The rule is one commit's own: its files and its message. So it is judged where
# that commit is made, and not first hours later, when the landing queue runs
# the gate `formal-isolation` over the push (2026-12-18: four queue items were
# refused for two commits that changed a proved file's contracts and named no
# reason, and the repair was a reworded message).
#
# The hook holds no rule of its own. The judge is `sce-codegen formal
# isolation` (docs/adr/0146, order step 5), the command the gate runs over a
# push's ranges. The hook writes the commit being made as an object no ref
# names: the tree of the index git commits, the parent the commit will have,
# and the message without git's own scaffolding (its comment lines and what
# follows its scissors line). It hands the judge the range of that one commit,
# so the commit and the gate judge the same commit by one command and give one
# verdict (docs/adr/0115, D11, "Amended 2026-12-18").
#
# The parent the commit will have is HEAD, but for an amend, which git does not
# name to this hook: there the commit is HEAD written again, so its parent is
# HEAD's. A message that carries HEAD's `Change-Id` is HEAD written again
# (COMMIT_FORMAT.md "Trailers": the identity of a change, which an amend keeps).
#
# What the gate does not judge, the hook does not either: a merge is judged by
# the commits it brings, a first commit has no parent that declares a check, and
# a `fixup!`, `squash!` or `amend!` commit is folded into the commit it names,
# which is the one a push carries.
#
# The generator is found by the shell locator alone (`sce_codegen_current` in
# scripts/lib/sce_codegen.sh): one built from the sources of this tree, or none.
# A commit builds nothing, so where none is built the commit is not judged here,
# the hook says so, and the gate judges it at the push and in the landing queue,
# as pre-commit leaves a missing clang-format to CI. A generator built from other
# sources is not asked: its judge may not be this tree's, and a verdict of
# another judge would refuse or pass a commit the gate does not.

# formal_isolation_gate_commit <message file>
formal_isolation_gate_commit() {
    local msg="$1" top head_commit message id head_id parent tree candidate codegen status=0
    local -a parents=()
    top="$(git rev-parse --show-toplevel)" || return 1
    head_commit="$(git rev-parse -q --verify 'HEAD^{commit}')" || return 0
    if git rev-parse -q --verify MERGE_HEAD >/dev/null; then
        return 0
    fi
    case "$(head -n 1 "$msg")" in "fixup! "*|"squash! "*|"amend! "*) return 0 ;; esac

    if ! message="$(sed '/^# -\{24\} >8 -\{24\}$/,$d' "$msg" | git stripspace --strip-comments)"; then
        printf '\nERROR commit-msg: formal isolation could not read %s\n' "$msg" >&2
        return 1
    fi
    parent="$head_commit"
    id="$(grep -E '^Change-Id: I[0-9a-f]{40}$' <<<"$message" | tail -n 1 || true)"
    if [[ -n "$id" ]]; then
        head_id="$(git log -1 --format=%B "$head_commit" | grep -E '^Change-Id: I[0-9a-f]{40}$' | tail -n 1 || true)"
        if [[ "$id" == "$head_id" ]]; then
            read -r -a parents <<<"$(git rev-list --parents -n 1 "$head_commit")"
            # HEAD and its one parent; an amended first commit or merge is
            # judged by nothing, as the gate judges neither.
            (( ${#parents[@]} == 2 )) || return 0
            parent="${parents[1]}"
        fi
    fi

    local locator="$top/scripts/lib/sce_codegen.sh"
    if [[ ! -f "$locator" ]] || ! codegen="$(
        # shellcheck source=scripts/lib/sce_codegen.sh
        source "$locator" && sce_codegen_current "$top"
    )"; then
        printf 'commit-msg: formal isolation NOT judged at the commit: no sce-codegen is built from the sources of this tree, and a commit builds none.\n' >&2
        printf '  The gate formal-isolation judges it at the push and in the landing queue (docs/adr/0115, D11).\n' >&2
        return 0
    fi

    if ! tree="$(git write-tree)" \
        || ! candidate="$(printf '%s\n' "$message" | git commit-tree --no-gpg-sign "$tree" -p "$parent")"; then
        printf '\nERROR commit-msg: formal isolation could not write the commit being made\n' >&2
        return 1
    fi
    (cd "$top" && "$codegen" formal isolation "$parent..$candidate") >&2 || status=$?
    case "$status" in
        0) return 0 ;;
        20)
            printf '\nERROR commit-msg: formal isolation could not read the commit being made (%s..%s)\n' \
                "$parent" "$candidate" >&2
            return 1
            ;;
        *)
            printf '\nERROR commit-msg: the commit being made (%s) is refused as the lines above say.\n' \
                "${candidate:0:11}" >&2
            printf '  One that changes what a formal check says beside what it judges, or gives no reason\n' >&2
            printf '  (docs/adr/0115, D11): change the check in a commit of its own, with nothing beside\n' >&2
            printf '  it but documents, and name the reason in a bullet of its message: - Spec: <why>\n' >&2
            printf '  One that takes a premise on trust in docs/formal/seams.json (docs/adr/0238, D3):\n' >&2
            printf '  that list only shrinks, for whatever reason; write the seam that judges it.\n' >&2
            printf '  Bypass with SKIP_COMMIT_MSG=1 for genuine emergencies; the gate still judges it.\n' >&2
            return 1
            ;;
    esac
}

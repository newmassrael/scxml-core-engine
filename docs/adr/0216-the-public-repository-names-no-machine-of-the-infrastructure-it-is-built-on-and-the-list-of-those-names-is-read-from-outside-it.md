# ADR 0216 — The public repository names no machine of the infrastructure it is built on, and the list of those names is read from outside it

- Status: Accepted (2026-12-09, on the owner's instruction: the repository is public, so no internal build
  machine's name may be in it; the structure is the textbook one, decided without asking, the reasons and the
  alternatives recorded here).
- Date: 2026-12-09
- Scope: `tools/git-hooks/restricted-term-gate.sh` (a host tier beside the term tiers, run by `pre-commit` and
  `commit-msg`), `sce-build/tests/the_restricted_term_gate_runs_each_pattern_once.rs` (its cases, over a synthetic
  registry), and every tracked file that named a machine, an account, an integrator's path or a person's home.
- Related: the restricted-term gate (`restricted-term-gate.sh`, whose list is kept outside every repository for
  the same reason), `ident-gate.sh` (the identity a commit carries, refused before it is published).

## Context

The origin of this repository is public, and a push does not un-publish. The tree named the machines its gates and
landings run on: their ssh aliases in measured figures ("on <machine>, 2026-11-24"), the account the build machines
run under in a path a comment quoted, an example run spread over four named hosts in a test's documentation, the
integrator's checkout path and a person's home directory in a loop document and a sample configuration, and a
memory file's path keyed by the person's account. None of it was a decision anybody made: each was the honest place
a measurement happened, written where the measurement was recorded. Together they describe internal infrastructure
(which machines exist, what they are called, which account a build reaches them with), and that is not the
project's to publish.

Two things had to be decided: how the tree is cleaned, and what keeps a name from coming back. The second is the
lasting one. A name is written by whoever records a measurement, in a comment, a test, a document or a commit
message, and nothing at the commit asked whether it was one.

## Decision

### D1. A measurement says where it ran by its kind, not its name

A figure keeps what makes it meaningful (the cores, the memory, the toolchain, the date, the commit) and says "a
build machine", "the build account's home", "another build machine" for the place. An example that needs host names
uses neutral ones (`host-a`, `host-b`). A path that only works on one machine is written from the tree (a loop
document names its programs and its reading list relative to the checkout it stands in) or as a placeholder
(`/path/to/scxml-core-engine`, `/home/user/...`).

### D2. The names are read from the installation's own host registry, never written in the repository

A list of forbidden names committed here would publish exactly the names it keeps out, which is why the
restricted-term list already lives outside every repository. The names of the machines have an owner already: bx's
host registry, the `hosts.toml` that `bx-paths registry` names, with the `ssh_config` bx generates beside it.
The gate reads, at commit time and in this order, each name once with case ignored:

- each `[[host]]`'s `alias` and `account`;
- from the `ssh_config` beside the registry, every `Host` name that is not a pattern, every `HostName` and every
  `User`;
- this machine's own name (`uname -n`, unless it is `localhost`) and the home directory (`$HOME`, unless it is
  `/`), because a path under it names the person's account.

`SCE_HOST_REGISTRY` names another registry (a test's synthetic one, an installation without `bx-paths`). This is
the shape of git-secrets' and gitleaks' local rules: the mechanism is shared, the patterns are each installation's
own.

### D3. Each name is matched exactly, on the lines a commit adds and in its message

A name is a fixed string matched as a whole word with case ignored (`grep -F -w -i`). A general pattern (letters and
a number) was rejected: it refuses ordinary text (a register named the same way, a model number) and would teach
people to set the override. Only the lines a commit adds and its message are read: a file that already holds a name
is not the commit's to answer for, so an old line never blocks unrelated work. `pre-commit` and `commit-msg` run it,
inside the restricted-term gate's functions, before either hook's bypass, as the term tiers do; the one override,
`SCE_RESTRICTED_OVERRIDE=1`, covers it and says so. The report names a file, a line and the name's number, never the
name: a hook's output reaches terminals and logs. `restricted_term_gate_host_names` prints the numbered list to the
person who asks for it.

### D4. No registry is one line and no check; a registry that cannot be read refuses

A hosted runner or a contributor without bx has no registry, and no name of this installation to leak: the tier
says so in one line and checks nothing. A registry that exists and cannot be read (malformed, or no python3 with
`tomllib`) refuses the commit, as an unreadable term list does: a check that did not run is not reported as one
that passed.

### D5. History is not rewritten here

The cleaning commit removes every name from the tree as it stands. The commits before it still carry the names;
whether to rewrite the public history is the owner's decision, taken apart from this record, and nothing here
assumes either answer.

## Alternatives

- A list of the names in the repository (a denylist file, a regex in the hook): rejected, it is the disclosure.
- General patterns for the naming scheme: rejected, D3.
- Holding the names to the push range as well: not done. Commits made before this record carry names in lines they
  added, and a range check would refuse the landing of work already in flight for text the cleaning commit removes
  from the tree; the commit hooks cover every new line from here on. Adding it is a later decision once the history
  question (D5) is answered.
- A separate hook file for the host tier: rejected for one more copy of the staged-blob checkout, the added-line
  ranges and the override. The tier is a third reading of the same staged content and message.

## Consequences

- The tree names no build machine, account, integrator path or person's home; what a figure measured is kept.
- A commit on a machine with a registry is refused when an added line or the message names one of its machines; the
  refusal says which line and which number, not which name.
- Where there is no registry, every commit prints one line saying the names were not checked.
- A generated file that embeds an absolute path under the home directory is refused on that machine: the path was
  never one to publish, and the generator is the place to fix it (as `scripts/lib/reproducible_paths.sh` does for
  Cargo's paths).

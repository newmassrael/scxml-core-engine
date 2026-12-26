# ADR 0216 — The public repository names no machine of the infrastructure it is built on, and the list of those names is read from outside it

- Status: Accepted (2026-12-09, on the owner's instruction: the repository is public, so no internal build
  machine's name may be in it; the structure is the textbook one, decided without asking, the reasons and the
  alternatives recorded here).
- Date: 2026-12-09
- Scope: `tools/git-hooks/restricted-term-gate.sh` (a host tier beside the term tiers, run by `pre-commit` and
  `commit-msg`), `sce-repository-tests/tests/the_restricted_term_gate_runs_each_pattern_once.rs` (its cases, over a
  synthetic registry), and every tracked file that named a machine, an account, an integrator's path or a person's home.
- Related: the restricted-term gate (`restricted-term-gate.sh`, whose list is kept outside every repository for
  the same reason), `ident-gate.sh` (the identity a commit carries, refused before it is published).
- Amended 2026-12-19 (section "Amendment, 2026-12-19" below): an account is matched only where text uses it as an
  account; D3's whole-word match anywhere stays for machine names and the home directory.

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

## Amendment, 2026-12-19: an account is found where text uses it as one

D3 matched every name as a whole word anywhere. That is right for a machine's name, which identifies the machine
wherever it is written, and wrong for an account. An account is often an ordinary word: one installation's was a
common noun, and a scenario fixture whose turnstile event was spelled the same (`"event": "<the noun>"`) was refused
as naming a machine. The one way past was `SCE_RESTRICTED_OVERRIDE=1`, which turns the whole gate off, terms
included: a tier that refuses ordinary text teaches the override, which is what D3 set out to avoid. A bare word
names no account; an account is disclosed where text uses it as one. So the names are read with their kind, and the
kind decides where a name is found, as secret scanners such as gitleaks anchor a rule to the context in which a
string identifies something, to keep precision without losing recall there:

- A **machine** name (each `[[host]]`'s `alias`, an `ssh_config` `Host` that is not a pattern, every `HostName`,
  `uname -n`) and the **home** directory are matched as before: a fixed string, a whole word, case ignored.
- An **account** (each `[[host]]`'s `account`, an `ssh_config` `User`) is matched, case ignored and bounded on both
  sides by a character that is not a letter, a digit or `_`, only in an account's contexts: `<name>@` (user@host);
  a home path, `/home/<name>`, `/Users/<name>`, `C:\Users\<name>` (any number of `/` or `\`), `~<name>`; and
  after a key that names a user, an account or a login (`user`, `username`, `user_name`, `account`, `login`,
  also at the end of a longer key such as `remote_user`), followed by `=`, `:` or blanks and an optional quote
  (`User <name>`, `user=<name>`, `account = "<name>"`, `login: <name>`). The name is escaped for the extended
  regex before it is placed in the pattern.
- A name read as both a machine's and an account (an account that is also an alias) is a machine name: the stricter
  reading wins. Each name keeps the one number it was first read at, so the numbers a refusal prints and the list
  `restricted_term_gate_host_names` prints still agree; the list now prints each name's kind beside it.
- One helper, `_rt_host_grep`, runs the match for a name in both readings (the staged lines and the message), and a
  name is still one `grep` whatever its kind, so the gate's cost follows the name count as before.

What is given up: an account written as a bare word in prose (`ran as <account>`) is no longer refused. Such a line
does not say that the word is an account; the contexts above are the ones that do. The push range still holds no
host tier (the alternative recorded above).

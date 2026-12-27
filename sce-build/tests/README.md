# The integration tests of `sce-build`

A file here is a **module of a group**, not a target of its own. A target is linked with the generator whole, so the files
of one subject are the modules of one program. The groups are in `groups/`, the targets in `../Cargo.toml`, and the
reasons in [ADR 0245](../../docs/adr/0245-the-generator-is-cut-into-crates-along-the-layers-of-a-compiler-and-a-module-names-only-what-lies-below-it.md),
the amendment of 2026-12-27 on the integration tests.

## Run one file

```
python3 scripts/lib/test_groups.py command <file>            # prints the command
cargo test -p sce-build --test <group> -- <file>::           # what it prints, with the features the group needs
cargo test -p sce-build --test <group> -- <file>::<test>     # one test
```

`cargo test --test <file>` ends in "no test target named", except for the files that have a target of their own.
`scripts/mutate` and the casefiles in `mutations/` name the file itself.

## Name every check a line of commits owes

```
python3 scripts/lib/owed_checks.py origin/main..HEAD
```

It reads the change and prints the lint of each package, the unit tests of each module and the test files the change
owes, as commands, and beside each the run that answered it for the same content, or that none did. It starts nothing.
The head of the file says what is owed, and what a run has to show to be an answer.

## Add a file

1. Write `<file>.rs` here. What it shares with the others is `use crate::common;`, and a directory to write in is
   `common::scratch::directory("<label>")`, which no other test is given.
2. Name it in the root of the group of its subject, in order. A file that starts `sce-codegen` goes in a group named
   `..._by_command`; one that reads every tracked file, or every document, goes in `tree_wide` or
   `tree_wide_by_command`.
3. A file that changes its process (its environment, its working directory, its panic hook), starts its own program
   again or measures a time has a `[[test]]` of its own in `../Cargo.toml`, and declares `mod common;` itself.

A test that names nothing of the generator belongs to `sce-repository-tests`.
`each_test_file_stands_in_one_target` there holds these rules, and says of a file that breaks one what to do.

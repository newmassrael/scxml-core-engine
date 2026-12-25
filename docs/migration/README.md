# How a consumer follows SCE

A consumer that pins SCE at a commit and builds against it, or regenerates its code from it, reads this directory when
it moves the pin. Each file beside this one is an entry: what a landing changes for a consumer, who it concerns, and
what to do. The design behind a change is in the ADR the entry names. ADR 0078 makes the record a rule.

## Moving a pin

The entries between two commits, oldest first, each under the commit that brought it:

```sh
git log --reverse --no-renames --diff-filter=A --name-only --format='%n%h %s' <from>..<to> -- docs/migration ':!docs/migration/README.md'
```

Git has the order, so a file's name says only what is in it. A file listed that is not in `<to>` was named anew or
taken back before it landed.

The entries before this directory are sections of [SCE_CODEC_CONSUMER_MIGRATION.md](../SCE_CODEC_CONSUMER_MIGRATION.md),
which is closed. A pin older than this file reads first the sections that this shows as added:

```sh
git diff <from> <to> -- docs/SCE_CODEC_CONSUMER_MIGRATION.md
```

- Move the pin one entry at a time, regenerating and building at each. Each step's errors then come from one change
  and point at one replacement, where a single move across several mixes every change into one set of errors.
- Before regenerating at a new pin, check every codec document you own, and write the generated tree only once every
  document passes, so that a refused generation never leaves a tree that is half one pin and half the other. From
  Rust, `sce_build::check_forge_files(&paths, language, &include_dirs, &options)` answers every document's verdict in
  one call, in order, writing nothing (ADR 0078 §3). From a shell,
  `sce-codegen --error-format=json check <document> -l <language>` answers one document the same way.
- Where an entry does not describe what you met, say so: the entry is corrected.

## Adding an entry

The commit that changes what a consumer compiles against, what a decode accepts or refuses, or which declarations a
document may make adds its entry: one new file here, of this form.

```markdown
# <What lands, as a sentence, with the ADR it is of>

<What the sentence leaves out, where there is more to say.>

## Who it concerns

<Who meets the change, and who does not.>

## What to do

<What stops compiling or behaves differently, and how to write it now.>
```

- **The file is named by its title**, as an ADR is: in lower case, `C++` as `cpp`, apostrophes left out, and every
  other run of characters that are no letter and no digit as one hyphen. "A C++ machine's timer is lent" is
  `a-cpp-machines-timer-is-lent.md`. Two commits write one file only where they give one title, and git then
  stops the second. A number in a name would bring back what the directory ended, two branches that both take the next
  one, so a name has none, and the entry does not say which commit it is of.
- **An entry is of one landing.** The commits of its branch may add to it. One that has landed may have its text
  corrected, and is not renamed or removed, since other records link to it. A later landing adds an entry of its own.
- **A consumer is named by its role**, never by its name.

`tools/git-hooks/migration_entry.py` holds an entry to this form, at the commit and at the push. A change that looks
visible to a consumer and is not says so in a bullet of its commit message instead,
`- No consumer-visible change: <why>`.

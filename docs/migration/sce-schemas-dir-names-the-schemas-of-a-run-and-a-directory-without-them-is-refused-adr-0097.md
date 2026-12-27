# SCE_SCHEMAS_DIR names the schemas of a run, and a directory without them is refused (ADR 0097)

A run of the generator that was told by `SCE_SCHEMAS_DIR` of a directory with no `sce-forge.xsd` in it searched for the
schema elsewhere, and validated the document against what it found, or against nothing. It is refused now
(`xml/schema-validation`), and the message names the directory.

The schemas a document was validated against are also among the files a depfile (`--write-deps`) and a list of reads
(`--reads`) name, except where the run reads the schemas compiled into the generator.

## Who it concerns

It concerns a build that sets `SCE_SCHEMAS_DIR`, and one that reads the generator's depfiles. A
`generated-provenance.json` written by a generator built without debug assertions now says so (`generator.profile` is
`release`), and one built without the feature `xsd` or `swift-reader` no longer says `default,cli`.

## What to do

- **Point `SCE_SCHEMAS_DIR` at the directory that holds `sce-forge.xsd` and `sce-forge-ext.xsd`**, or do not set it.
- **Nothing for the depfiles.** An edit of a schema now runs the generations again whose documents it judges.

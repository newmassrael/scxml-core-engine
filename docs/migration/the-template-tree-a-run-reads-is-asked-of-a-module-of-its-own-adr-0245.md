# The template tree a run reads is asked of a module of its own (ADR 0245)

`sce_build::run_time_files` says whether a run reads the generator's run-time files from disk or from the copies compiled
in, and places the schemas. What reads the template tree by that answer stands in `sce_build::run_time_templates`, so that
the crate that reads a document is compiled without the templates. No answer moves.

## Who it concerns

Rust that calls `sce_build::run_time_files` for a template: `TemplateFile`, `template_file`, `read_template`,
`compiled_in_name`, `is_template_directory`, `file_names_in`. And Rust that dereferences
`sce_build::parser::RESERVED_CONTEXT_IDS`, which is the slice itself now and no lazily built one. Who runs `sce-codegen`
meets nothing.

## What to do

Name the six by `sce_build::run_time_templates`. Take the `*` from `*RESERVED_CONTEXT_IDS`.

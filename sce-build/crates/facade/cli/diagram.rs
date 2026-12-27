// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The `diagram` command: a document drawn as the figures of a printed page, by
//! the print diagram of `sce-gen-diagram`.

use super::*;

/// The page names `diagram --page` accepts: the diagram's own list, and
/// `fit` for the smallest of its ladder that holds the set.
pub(super) fn registered_pages() -> clap::builder::PossibleValuesParser {
    clap::builder::PossibleValuesParser::new(
        crate::diagram::fit::PAGES
            .iter()
            .map(|(name, _, _)| *name)
            .chain(std::iter::once(crate::diagram::fit::FIT)),
    )
}

/// Write `files` — a file name and the SVG it holds — into `out` and name
/// each path on stdout. Every name is decided by the caller before this is
/// called, so a refusal leaves no partial set behind.
fn write_diagram_files(out: &str, files: &[(String, String)]) {
    let dir = Path::new(out);
    ensure_output_dir(dir).unwrap_or_else(|e| {
        cli_exit(CliError::CreateOutputDir {
            path: out.to_string(),
            source: e,
        })
    });
    let mut written = Vec::new();
    for (name, svg) in files {
        let path = dir.join(name);
        emit_generated(&path, svg.as_bytes(), WritePolicy::IfChanged);
        written.push(path);
    }
    finish_generated_output();
    out_stream(|w| {
        for path in &written {
            writeln!(w, "{}", path.display())?;
        }
        Ok(())
    });
}

/// What one `diagram` run writes (`--format`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(super) enum DiagramFormat {
    /// One SVG file per figure, sheet and checklist page.
    Svg,
    /// One JSON document of every figure (`diagram::json`).
    Json,
}

/// The sheet every figure of one `diagram` run is set on: which page, the
/// smallest type the figures may be shrunk to, and the paper kept around
/// each figure.
pub(super) struct SheetOptions<'a> {
    pub(super) page: &'a str,
    pub(super) min_pt: f64,
    pub(super) margin_pt: f64,
}

/// Draw `document` as print figures, one SVG per figure, into `out` — and,
/// given the specification's manifest, the requirement checklist beside
/// them, on as many `checklist-<n>.svg` pages as it takes.
///
/// A document of any other kind is not boxes and arrows, so it is set as
/// the table of every value it states, on as many `fields-<n>.svg` pages as
/// it takes.
///
/// With `--format json` a statechart's figures — the same ones, fitted to
/// the same page — are written as one document instead (`diagram::json`).
///
/// Refused whole — nothing written — when any figure or checklist page
/// cannot be drawn or does not fit: a set of figures missing one reads
/// like a complete set.
pub(super) fn cmd_diagram(
    document: &str,
    out: &str,
    format: DiagramFormat,
    sheet: SheetOptions<'_>,
    lexicon: &str,
    manifest: Option<&str>,
    error_format: ErrorFormat,
) {
    use crate::diagram::fit::{self, Page, Refusal};

    let SheetOptions {
        page,
        min_pt,
        margin_pt,
    } = sheet;

    if !(min_pt.is_finite() && min_pt > 0.0) {
        cli_exit(CliError::Usage {
            detail: format!("--min-pt must be a positive number of points, got {min_pt}"),
        });
    }
    if !(margin_pt.is_finite() && margin_pt >= 0.0) {
        cli_exit(CliError::Usage {
            detail: format!(
                "--margin must be zero or a positive number of points, got {margin_pt}"
            ),
        });
    }
    let design = read_design(document, error_format);
    // Clap has refused names neither registry carries; a miss here is the
    // parser and a registry disagreeing, and says which.
    let lexicon = crate::forge::page::lexicon_named(lexicon).unwrap_or_else(|| {
        cli_exit(CliError::DiagramUnavailable {
            feature: format!("the '{lexicon}' lexicon is not in this build's registry"),
        })
    });
    // The pages to try, in order: the one named, or for `fit` the ladder from
    // the default page up, so that only the paper grows and never the type
    // shrinks (see `fit::FIT`).
    let names: &[&str] = if page == fit::FIT {
        fit::FIT_LADDER
    } else {
        std::slice::from_ref(&page)
    };
    let pages: Vec<(&str, Page)> = names
        .iter()
        .map(|&name| {
            let page = Page::named(name, min_pt)
                .unwrap_or_else(|| {
                    cli_exit(CliError::DiagramUnavailable {
                        feature: format!("the '{name}' page is not in the diagram's page list"),
                    })
                })
                .with_figure_margin(margin_pt);
            let (area_w, area_h) = page.area_pt();
            if area_w <= 0.0 || area_h <= 0.0 {
                cli_exit(CliError::Usage {
                    detail: format!(
                        "--margin {margin_pt} leaves the '{name}' page no printable area"
                    ),
                });
            }
            (name, page)
        })
        .collect();

    let refuse = |refusal: Refusal| -> ! {
        use crate::diagram::words::{self, Phrase};
        let does_not_fit = |figure: String, need_pt: (f64, f64), area_pt: (f64, f64)| {
            CliError::DiagramDoesNotFit {
                figure,
                min_pt,
                need_w: need_pt.0,
                need_h: need_pt.1,
                area_w: area_pt.0,
                area_h: area_pt.1,
            }
        };
        cli_exit(match refusal {
            Refusal::Box(e) => CliError::DiagramUnavailable {
                feature: e.to_string(),
            },
            Refusal::DoesNotFit {
                figure,
                need_pt,
                area_pt,
            } => does_not_fit(
                words::figure_title(lexicon, &figure).unwrap_or_else(|| format!("{figure:?}")),
                need_pt,
                area_pt,
            ),
            Refusal::ChecklistDoesNotFit { need_pt, area_pt } => does_not_fit(
                words::phrase(lexicon, Phrase::Checklist)
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("{:?}", Phrase::Checklist)),
                need_pt,
                area_pt,
            ),
            Refusal::SheetDoesNotFit {
                what,
                need_pt,
                area_pt,
            } => does_not_fit(what, need_pt, area_pt),
            unread @ (Refusal::NotATree(_) | Refusal::Unreadable(_)) => {
                CliError::DiagramUnavailable {
                    feature: unread.to_string(),
                }
            }
        })
    };

    // The paper a figure keeps around itself is written into each SVG after
    // the figure is drawn and fitted: the fit already counted it (see
    // `Page::with_figure_margin`), and a margin of zero changes no byte.
    let framed = |files: Vec<(String, String)>| -> Vec<(String, String)> {
        files
            .into_iter()
            .map(|(name, svg)| {
                let svg = crate::diagram::svg::with_margin(&svg, margin_pt).unwrap_or_else(|why| {
                    cli_exit(CliError::DiagramUnavailable {
                        feature: format!("{name}: {why}"),
                    })
                });
                (name, svg)
            })
            .collect()
    };

    // A figure of boxes and arrows is of a statechart: states, and the
    // transitions between them. A document of any other kind is a table, a
    // formula or a byte layout, and what is drawn of it is the table of
    // every value it states (Requirement-closure RFC §7: the review
    // artefact follows the kind's shape).
    if let (Design::Forge(parsed), Some(_)) = (&design, manifest) {
        let kind = parsed.document.kind().as_attr();
        cli_exit(CliError::DiagramUnavailable {
            feature: format!(
                "the requirement checklist names a statechart's boxes and table rows, \
                 and this is a {kind} document; its requirements are in \
                 sce-codegen acceptance-report"
            ),
        });
    }

    // The JSON form holds a statechart's figures, keyed by its states and
    // transitions. What is set as a table — a document of another kind, the
    // requirement checklist — has no such figure to hold, and a document
    // that left it out would read as the whole set.
    if format == DiagramFormat::Json {
        if let Design::Forge(parsed) = &design {
            let kind = parsed.document.kind().as_attr();
            cli_exit(CliError::DiagramUnavailable {
                feature: format!(
                    "--format json holds the figures of a statechart, and this is a {kind} \
                     document, which is set as tables; draw it with --format svg"
                ),
            });
        }
        if manifest.is_some() {
            cli_exit(CliError::DiagramUnavailable {
                feature: "--format json holds the figures of a statechart, and the requirement \
                          checklist --manifest adds is a table set as SVG pages; a host reads \
                          what each element claims from sce-codegen annotation-overlay, on the \
                          keys the figures carry"
                    .to_string(),
            });
        }
    }

    // Every file of the set, on one page. A refusal is returned rather than
    // exited on, so that `fit` can try the next page when it is of a size.
    let draw = |name: &str, page: Page| -> Result<Vec<(String, String)>, Refusal> {
        let model = match &design {
            Design::Statechart(model) => model.as_ref(),
            Design::Forge(parsed) => {
                let pictures = crate::diagram::kinds::pictures(parsed, lexicon, page)?;
                // A kind whose picture is a statechart figure (a procedure's
                // states) is drawn by the print pipeline and named as its
                // figures are.
                let figures = crate::diagram::kinds::figures(parsed, lexicon, page)?;
                let sheets = crate::diagram::fields::pages(parsed, lexicon, page)?;
                let mut files: Vec<(String, String)> = figures
                    .iter()
                    .map(|p| {
                        let stem = p.laid.name.file_stem().unwrap_or_else(|| {
                            cli_exit(CliError::DiagramUnavailable {
                                feature: format!(
                                    "the figure {:?} has no file name: its state id carries a \
                                     path separator or a control character",
                                    p.laid.name
                                ),
                            })
                        });
                        (format!("{stem}.svg"), crate::diagram::svg::render(p))
                    })
                    .collect();
                files.extend(pictures.iter().map(|p| {
                    (
                        format!("{}.svg", p.stem),
                        crate::diagram::svg::render_sheet(&p.sheet),
                    )
                }));
                files.extend(sheets.iter().enumerate().map(|(n, sheet)| {
                    (
                        format!("fields-{}.svg", n + 1),
                        crate::diagram::svg::render_sheet(sheet),
                    )
                }));
                return Ok(files);
            }
        };
        let printed = fit::print(model, lexicon, page)?;

        // The same figures as one document: the model and the geometry the
        // SVG below would draw, keyed by the document's identifiers.
        if format == DiagramFormat::Json {
            use crate::diagram::json;
            let document = json::document(
                crate::GENERATOR_SOURCE_DIGEST,
                &printed,
                json::Paper {
                    page: name.to_string(),
                    min_pt,
                    margin_pt,
                },
            );
            let text = serde_json::to_string_pretty(&document)
                .expect("the diagram document serialises: it holds strings and numbers");
            return Ok(vec![(json::FILE_NAME.to_string(), format!("{text}\n"))]);
        }

        // The checklist, when the specification's list was given: every
        // requirement, its outcome, and where these figures show it.
        let checklist = manifest
            .map(|path| {
                let loaded = load_requirement_manifest(path);
                let classification = crate::requirement_manifest::classify(model, &loaded);
                let diagram = crate::diagram::split(model, 1);
                let items =
                    crate::diagram::checklist::items(model, &classification, &diagram, &printed);
                crate::diagram::checklist::pages(&items, lexicon, page)
            })
            .transpose()?;

        // Every name is decided before anything is written, so a refusal
        // leaves no partial set behind.
        let stems: Vec<String> = printed
            .iter()
            .map(|p| {
                p.laid.name.file_stem().unwrap_or_else(|| {
                    cli_exit(CliError::DiagramUnavailable {
                        feature: format!(
                            "the figure {:?} has no file name: its state id carries a path \
                             separator or a control character",
                            p.laid.name
                        ),
                    })
                })
            })
            .collect();
        let mut files: Vec<(String, String)> = printed
            .iter()
            .zip(&stems)
            .map(|(p, stem)| (format!("{stem}.svg"), crate::diagram::svg::render(p)))
            .collect();
        files.extend(checklist.iter().flatten().enumerate().map(|(n, sheet)| {
            (
                format!("checklist-{}.svg", n + 1),
                crate::diagram::svg::render_checklist(sheet),
            )
        }));
        Ok(files)
    };

    // The first page that holds the whole set is the one it is drawn on. A
    // refusal of what the document is ends the run at once; one of a size is
    // kept, and the largest page's is the one said when no page holds it.
    let mut too_large = None;
    for (name, page) in pages {
        match draw(name, page) {
            Ok(files) => {
                // The paper round a figure is written into its SVG; the JSON
                // form states it (`paper.margin_pt`) for a host to keep.
                let files = match format {
                    DiagramFormat::Svg => framed(files),
                    DiagramFormat::Json => files,
                };
                write_diagram_files(out, &files);
                return;
            }
            Err(refusal) if refusal.is_too_large() => too_large = Some(refusal),
            Err(refusal) => refuse(refusal),
        }
    }
    refuse(too_large.expect("at least one page is tried"))
}

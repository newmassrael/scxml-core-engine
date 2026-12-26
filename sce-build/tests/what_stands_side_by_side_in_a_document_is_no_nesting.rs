// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a document holds side by side is written side by side.
//!
//! A compiler reads code to a depth of its own, and a document whose code goes
//! deeper than one of its language's does is refused in that language
//! (docs/adr/0245, the amendment of 2026-12-27 on them). That is a limit on how
//! deep a document nests, and it is one only where the code nests by nothing
//! else. An `else if` stands within the `if` before it, so a generator that
//! writes one for each of the transitions of a state nests a level for each of
//! them, and a flat document of a hundred would be refused as a deep one.
//!
//! So each kind of thing that a document may hold any number of is held to that
//! here, in every language: more of them than any compiler reads levels are
//! generated.

use std::path::{Path, PathBuf};

use sce_build::generator::Language;

/// More than any compiler reads levels of one kind (256, clang's brackets).
const WIDE: usize = 300;

/// What a C11 machine holds of states: its configuration is a word of 32 bits,
/// which its header asserts.
const C11_STATES: usize = 32;

/// What a document of a shape is written as with so many of a thing: the
/// document itself, last, and those it names, each with its file's name.
type Written = fn(usize) -> Vec<(String, String)>;

/// A kind of thing a document holds side by side.
struct Shape {
    name: &'static str,
    /// The most of them a language takes for a reason of its own, which is no
    /// depth.
    most: fn(Language) -> usize,
    written: Written,
}

const HEAD: &str =
    "xmlns=\"http://www.w3.org/2005/07/scxml\" xmlns:sce=\"http://sce.dev/ext\" version=\"1.0\"";

/// The statechart `wide` with `data` and, in its one state, `held` and the way
/// to its end, so that both its states are entered whatever `held` is.
fn machine(datamodel: &str, data: &str, held: &str) -> (String, String) {
    let total = match datamodel {
        "sce-static" => "<data id=\"total\" sce:type=\"uint32\" expr=\"0\"/>",
        _ => "<data id=\"total\" expr=\"0\"/>",
    };
    let text = format!(
        "<scxml {HEAD} initial=\"s\" datamodel=\"{datamodel}\" name=\"wide\">\n{data}\
         <state id=\"s\">\n{held}<transition event=\"end\" target=\"over\"/>\n\
         </state>\n<final id=\"over\"/>\n</scxml>\n",
        data = if data.contains("<sce:import") {
            data.replacen("<datamodel>", &format!("<datamodel>{total}"), 1)
        } else {
            format!("<datamodel>{total}{data}</datamodel>\n")
        },
    );
    ("wide.scxml".to_string(), text)
}

/// `count` of what `one` writes for each number.
fn each(count: usize, one: impl Fn(usize) -> String) -> String {
    (0..count).map(one).collect()
}

/// A block of `count` of one action, which `one` writes, in one transition.
fn block(datamodel: &str, count: usize, one: impl Fn(usize) -> String) -> Vec<(String, String)> {
    let held = format!(
        "<transition event=\"go\" type=\"internal\">\n{}</transition>\n",
        each(count, one)
    );
    vec![machine(datamodel, "", &held)]
}

fn guards(datamodel: &str, event: &str, count: usize) -> Vec<(String, String)> {
    let held = each(count, |n| {
        format!("<transition{event} cond=\"total === {n}\" target=\"over\"/>\n")
    });
    vec![machine(datamodel, "", &held)]
}

/// An event schema, whose event is `name`, of one number.
fn schema(name: &str) -> (String, String) {
    let text = format!(
        "<scxml {HEAD} sce:kind=\"event-schema\" name=\"{name}\" sce:event-name=\"{name}\">\n\
         <datamodel><data id=\"n\" sce:type=\"uint32\" sce:direction=\"in\"/></datamodel>\n\
         </scxml>\n"
    );
    (format!("{name}.scxml"), text)
}

/// `count` events whose data each has a type, and a guard that reads it.
fn typed_events(count: usize) -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = (0..count).map(|n| schema(&format!("ev{n}"))).collect();
    let imports = each(count, |n| {
        format!("<sce:import kind=\"event-schema\" src=\"ev{n}.scxml\" as=\"Ev{n}\"/>\n")
    });
    let held = each(count, |n| {
        format!("<transition event=\"ev{n}\" cond=\"_event.data.n === {n}\" target=\"over\"/>\n")
    });
    let data = format!("{imports}<datamodel></datamodel>\n");
    files.push(machine("sce-static", &data, &held));
    files
}

/// A union of `count` cases, which a machine reads and keeps.
fn union_cases(count: usize) -> Vec<(String, String)> {
    let variants = each(count, |n| {
        format!("<sce:variant name=\"v{n}\" value=\"{n}\"/>\n")
    });
    let cases = each(count, |n| {
        format!("<sce:case variant=\"v{n}\" record=\"Held\"/>\n")
    });
    let held = "<sce:import kind=\"event-schema\" src=\"held.scxml\" as=\"Held\"/>\n";
    let kind = "<sce:import kind=\"enum\" src=\"which.scxml\" as=\"Which\"/>\n";
    let union = "<sce:import kind=\"union\" src=\"choice.scxml\" as=\"Choice\"/>\n";
    vec![
        schema("held"),
        (
            "which.scxml".to_string(),
            format!(
                "<scxml {HEAD} sce:kind=\"enum\" name=\"which\" sce:underlying-type=\"uint16\">\n\
                 <datamodel><data id=\"variants\">\n{variants}</data></datamodel>\n</scxml>\n"
            ),
        ),
        (
            "choice.scxml".to_string(),
            format!(
                "<scxml {HEAD} sce:kind=\"union\" name=\"choice\">\n{kind}{held}\
                 <datamodel><data id=\"which\" sce:type=\"enum:Which\">\n{cases}</data>\
                 </datamodel>\n</scxml>\n"
            ),
        ),
        (
            "told.scxml".to_string(),
            format!(
                "<scxml {HEAD} sce:kind=\"event-schema\" name=\"told\" sce:event-name=\"told\">\n\
                 {union}<datamodel><data id=\"choice\" sce:type=\"union:Choice\" \
                 sce:direction=\"in\"/></datamodel>\n</scxml>\n"
            ),
        ),
        machine(
            "sce-static",
            &format!(
                "{kind}{held}{union}<sce:import kind=\"event-schema\" src=\"told.scxml\" \
                 as=\"Told\"/>\n<datamodel><data id=\"kept\" \
                 sce:type=\"optional&lt;union:Choice&gt;\" expr=\"null\"/></datamodel>\n"
            ),
            "<transition event=\"told\" type=\"internal\">\n\
             <assign location=\"kept\" expr=\"_event.data.choice\"/>\n\
             </transition>\n",
        ),
    ]
}

/// An invocation that starts one of `count` documents, and a send to it.
fn candidates(count: usize) -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = (0..count)
        .map(|n| {
            let text = format!(
                "<scxml {HEAD} initial=\"s\" datamodel=\"sce-static\" name=\"child{n}\">\n\
                 <state id=\"s\"><transition event=\"go\" target=\"over\"/></state>\n\
                 <final id=\"over\"/>\n</scxml>\n"
            );
            (format!("child{n}.scxml"), text)
        })
        .collect();
    let named = each(count, |n| format!("child{n}.scxml "));
    let held = format!(
        "<invoke type=\"scxml\" id=\"child\" srcexpr=\"pick\" sce:candidates=\"{}\"/>\n\
         <transition event=\"go\" type=\"internal\"><send event=\"go\" target=\"#_child\"/>\
         </transition>\n",
        named.trim_end()
    );
    let pick = "<data id=\"pick\" sce:type=\"string[48]\" expr=\"'child0.scxml'\"/>";
    files.push(machine("sce-static", pick, &held));
    files
}

fn any_number(_: Language) -> usize {
    WIDE
}

fn as_many_states(language: Language) -> usize {
    match language {
        // The two states the shape holds beside its own.
        Language::C11 => C11_STATES - 2,
        Language::Rust
        | Language::Cpp
        | Language::Kotlin
        | Language::Go
        | Language::Python
        | Language::Swift => WIDE,
    }
}

/// The most C++ reads levels, and a few: each candidate is a machine of its own.
fn a_few_more_than_msvc_reads(_: Language) -> usize {
    110
}

const SHAPES: &[Shape] = &[
    Shape {
        name: "guarded transitions of one event, sce-static",
        most: any_number,
        written: |n| guards("sce-static", " event=\"go\"", n),
    },
    Shape {
        name: "guarded transitions of one event, ecmascript",
        most: any_number,
        written: |n| guards("ecmascript", " event=\"go\"", n),
    },
    Shape {
        name: "guarded transitions of no event, sce-static",
        most: any_number,
        written: |n| guards("sce-static", "", n),
    },
    Shape {
        name: "guarded transitions of no event, ecmascript",
        most: any_number,
        written: |n| guards("ecmascript", "", n),
    },
    Shape {
        name: "guarded transitions of one event beside a region",
        most: any_number,
        written: |n| {
            let (name, one) = guards("sce-static", " event=\"go\"", n).remove(0);
            let two = one
                .replace("<state id=\"s\">", "<parallel id=\"both\"><state id=\"s\">")
                .replace("initial=\"s\"", "initial=\"both\"")
                .replace(
                    "</state>\n<final",
                    "</state><state id=\"t\"/></parallel>\n<final",
                );
            vec![(name, two)]
        },
    },
    Shape {
        name: "events",
        most: any_number,
        written: |n| {
            let held = each(n, |n| {
                format!("<transition event=\"ev{n}\" target=\"over\"/>\n")
            });
            vec![machine("sce-static", "", &held)]
        },
    },
    Shape {
        name: "events whose data has a type",
        most: any_number,
        written: typed_events,
    },
    Shape {
        name: "states",
        most: as_many_states,
        written: |n| {
            let (name, one) = machine(
                "sce-static",
                "",
                "<transition event=\"go\" target=\"n0\"/>\n",
            );
            let beside = each(n, |k| {
                format!(
                    "<state id=\"n{k}\"><transition event=\"go\" target=\"n{}\"/></state>\n",
                    (k + 1) % n
                )
            });
            vec![(name, one.replace("<final", &format!("{beside}<final")))]
        },
    },
    Shape {
        name: "cases of a union",
        most: any_number,
        written: union_cases,
    },
    Shape {
        name: "documents an invocation may start",
        most: a_few_more_than_msvc_reads,
        written: candidates,
    },
    Shape {
        name: "variables, sce-static",
        most: any_number,
        written: |n| {
            let data = each(n, |n| {
                format!("<data id=\"d{n}\" sce:type=\"uint32\" expr=\"{n}\"/>\n")
            });
            vec![machine("sce-static", &data, "")]
        },
    },
    Shape {
        name: "variables, ecmascript",
        most: any_number,
        written: |n| {
            let data = each(n, |n| format!("<data id=\"d{n}\" expr=\"{n}\"/>\n"));
            vec![machine("ecmascript", &data, "")]
        },
    },
    Shape {
        name: "blocks of an entry, ecmascript",
        most: any_number,
        written: |n| {
            let held = each(n, |n| {
                format!("<onentry><assign location=\"total\" expr=\"{n}\"/></onentry>\n")
            });
            vec![machine("ecmascript", "", &held)]
        },
    },
    Shape {
        name: "assignments, sce-static",
        most: any_number,
        written: |n| {
            block("sce-static", n, |n| {
                format!("<assign location=\"total\" expr=\"total + {n}\"/>\n")
            })
        },
    },
    Shape {
        name: "assignments, ecmascript",
        most: any_number,
        written: |n| {
            block("ecmascript", n, |n| {
                format!("<assign location=\"total\" expr=\"total + {n}\"/>\n")
            })
        },
    },
    Shape {
        name: "conditional blocks, sce-static",
        most: any_number,
        written: |n| {
            block("sce-static", n, |n| {
                format!(
                    "<if cond=\"total === {n}\"><assign location=\"total\" expr=\"{n}\"/>\
                     <else/><assign location=\"total\" expr=\"0\"/></if>\n"
                )
            })
        },
    },
    Shape {
        name: "conditional blocks, ecmascript",
        most: any_number,
        written: |n| {
            block("ecmascript", n, |n| {
                format!(
                    "<if cond=\"total === {n}\"><assign location=\"total\" expr=\"{n}\"/>\
                     <else/><assign location=\"total\" expr=\"0\"/></if>\n"
                )
            })
        },
    },
    Shape {
        name: "loops, ecmascript",
        most: any_number,
        written: |n| {
            block("ecmascript", n, |n| {
                format!(
                    "<foreach array=\"[1]\" item=\"v{n}\">\
                     <assign location=\"total\" expr=\"v{n}\"/></foreach>\n"
                )
            })
        },
    },
    Shape {
        name: "raised events",
        most: any_number,
        written: |n| {
            block("sce-static", n, |n| {
                format!("<raise event=\"raised{n}\"/>\n")
            })
        },
    },
    Shape {
        name: "sent events, ecmascript",
        most: any_number,
        written: |n| {
            block("ecmascript", n, |n| {
                format!("<send event=\"sent{n}\"><param name=\"p\" expr=\"total\"/></send>\n")
            })
        },
    },
    Shape {
        name: "scripts and logs, ecmascript",
        most: any_number,
        written: |n| {
            block("ecmascript", n, |n| {
                format!("<script>total = {n};</script><log label=\"l\" expr=\"total\"/>\n")
            })
        },
    },
    Shape {
        name: "parameters of one event, ecmascript",
        most: any_number,
        written: |n| {
            let params = each(n, |n| format!("<param name=\"p{n}\" expr=\"total\"/>\n"));
            block("ecmascript", 1, |_| {
                format!("<send event=\"sent\">\n{params}</send>\n")
            })
        },
    },
];

/// The document of `shape` with `count` of its things in `language`: generated,
/// or what is said of it.
fn generated(shape: &Shape, count: usize, language: Language, dir: &Path) -> Result<(), String> {
    let mut document = PathBuf::new();
    for (name, text) in (shape.written)(count) {
        document = dir.join(name);
        std::fs::write(&document, text).expect("write a document");
    }
    let templates = sce_build::locate_template_dir_for(language).expect("the templates");
    let name = document.to_str().expect("a path of characters");
    sce_build::stack::run(|| sce_build::compile_scxml_lang_typed(name, &templates, language))
        .map(|_| ())
        .map_err(|refused| refused.to_string())
}

/// Turns red if a thing that a document holds side by side with others is written
/// within them: a hundred of it are then refused as if they nested.
#[test]
fn as_many_things_as_a_document_holds_side_by_side_are_generated_in_every_language() {
    let mut refused = Vec::new();
    for shape in SHAPES {
        for &language in Language::ALL {
            let dir = tempfile::tempdir().expect("a scratch directory");
            let few = generated(shape, 2, language, dir.path());
            let count = (shape.most)(language);
            let many = generated(shape, count, language, dir.path());
            match (few, many) {
                (Ok(()), Ok(())) => {}
                (Err(said), _) => refused.push(format!("{language:?}, 2 {}: {said}", shape.name)),
                (_, Err(said)) => {
                    refused.push(format!("{language:?}, {count} {}: {said}", shape.name));
                }
            }
        }
    }
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}

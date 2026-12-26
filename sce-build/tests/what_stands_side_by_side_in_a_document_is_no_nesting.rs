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

/// A block of `count` sends of the machine to itself, which `one` writes, each
/// of an event `sent` or one below it, and the transition that takes them.
fn sends(count: usize, one: impl Fn(usize) -> String) -> Vec<(String, String)> {
    let mut files = block("ecmascript", count, one);
    for (_, text) in &mut files {
        *text = text.replacen(
            "<transition event=\"end\"",
            "<transition event=\"sent\" type=\"internal\"/>\n<transition event=\"end\"",
            1,
        );
    }
    files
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

/// The document `wide` of `kind`, whose root says `more` and holds `held`.
fn component(kind: &str, more: &str, held: &str) -> (String, String) {
    let text = format!("<scxml {HEAD} sce:kind=\"{kind}\" {more} name=\"wide\">\n{held}</scxml>\n");
    ("wide.scxml".to_string(), text)
}

/// The document `wide` of `kind` whose datamodel holds `data`.
fn datamodel(kind: &str, data: &str) -> Vec<(String, String)> {
    let held = format!("<datamodel>\n{data}</datamodel>\n");
    vec![component(kind, "", &held)]
}

/// An algorithm whose body is `count` of what `one` writes.
fn algorithm(count: usize, one: impl Fn(usize) -> String) -> Vec<(String, String)> {
    let held = format!(
        "<sce:signature><sce:param name=\"a\" type=\"uint32\"/>\
         <sce:param name=\"held\" type=\"list&lt;uint32&gt;[4]\"/>\
         <sce:return type=\"uint32\"/></sce:signature>\n\
         <sce:body><sce:var name=\"b\" type=\"uint32\" init=\"0\"/>\n{}\
         <sce:return expr=\"b\"/></sce:body>\n",
        each(count, one)
    );
    vec![component("algorithm", "", &held)]
}

/// The bytes of a codec that hold `count` flags, `f0` and up, eight a byte,
/// and how many they are.
fn flags(count: usize) -> (String, usize) {
    let bytes = count.div_ceil(8);
    let written = each(bytes, |byte| {
        let held = each(8.min(count - 8 * byte), |bit| {
            format!("<sce:flag name=\"f{}\" bit=\"{bit}\"/>", 8 * byte + bit)
        });
        format!(
            "<sce:flags id=\"x{byte}\" sce:type=\"uint8\" sce:byte=\"{byte}\" \
             sce:bit-size=\"8\">{held}</sce:flags>\n"
        )
    });
    (written, bytes)
}

/// A codec of `count` byte strings of one length, each present by a flag.
fn measured_contents(count: usize) -> Vec<(String, String)> {
    let (carriers, first) = flags(count);
    let contents = each(count, |n| {
        format!(
            "<sce:field id=\"b{n}\" sce:type=\"bytes\" sce:byte=\"{}\" \
             sce:bit-size=\"length-ref\" sce:length-field=\"len\" \
             sce:present-if=\"x{}.f{n}\"/>\n",
            first + 1 + n,
            n / 8
        )
    });
    let held = format!(
        "<datamodel>\n{carriers}<sce:field id=\"len\" sce:type=\"uint8\" sce:byte=\"{first}\" \
         sce:bit-size=\"8\"/>\n{contents}</datamodel>\n"
    );
    let more = "sce:encode-may-fail=\"true\" sce:default-endian=\"big\"";
    vec![component("codec", more, &held)]
}

/// A codec of one field that is there where any of `count` flags is set, whose
/// value has a case for every way the flags may be set.
fn ways_a_field_is_there(count: usize) -> Vec<(String, String)> {
    let (carriers, first) = flags(count);
    let any: Vec<String> = (0..count).map(|n| format!("x{}.f{n}", n / 8)).collect();
    let held = format!(
        "<datamodel>\n{carriers}<sce:field id=\"seq\" sce:type=\"uint16\" sce:byte=\"{first}\" \
         sce:bit-size=\"16\" sce:present-if=\"{}\"/>\n</datamodel>\n",
        any.join(" || ")
    );
    vec![component("codec", "sce:default-endian=\"big\"", &held)]
}

/// A codec of a variant of `count` arms, told apart by their first byte.
fn arms_of_a_variant(count: usize) -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = (0..count)
        .map(|n| {
            let text = format!(
                "<scxml {HEAD} sce:kind=\"codec\" sce:default-endian=\"big\" name=\"arm{n}\">\n\
                 <datamodel><sce:flags id=\"header\" sce:type=\"uint8\" sce:byte=\"0\" \
                 sce:bit-size=\"8\"><sce:flag name=\"kind\" bit=\"0\" width=\"8\" \
                 value=\"{n}\"/></sce:flags><sce:field id=\"n{n}\" sce:type=\"uint8\" \
                 sce:byte=\"1\" sce:bit-size=\"8\"/></datamodel>\n</scxml>\n"
            );
            (format!("arm{n}.scxml"), text)
        })
        .collect();
    let imports = each(count, |n| {
        format!("<sce:import src=\"arm{n}.scxml\" kind=\"codec\" as=\"arm{n}\"/>\n")
    });
    let arms = each(count, |n| {
        let first = if n == 0 { " default=\"true\"" } else { "" };
        format!("<sce:arm value=\"{n}\" type=\"arm{n}\"{first}/>\n")
    });
    let held = format!(
        "{imports}<datamodel><sce:variant tag=\"peek.kind\"><sce:peek-byte id=\"peek\" \
         sce:type=\"uint8\"><sce:flag name=\"kind\" bit=\"0\" width=\"8\"/></sce:peek-byte>\n\
         {arms}<sce:default type=\"arm0\"/></sce:variant></datamodel>\n"
    );
    files.push(component("codec", "sce:default-endian=\"big\"", &held));
    files
}

/// Seven, whose ways to be set are 127 with one set: more than MSVC reads
/// levels.
fn seven_flags(_: Language) -> usize {
    7
}

/// What a byte tells apart, one short of all.
fn as_many_as_a_byte_tells(_: Language) -> usize {
    255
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
            sends(n, |n| {
                format!("<send event=\"sent.n{n}\"><param name=\"p\" expr=\"total\"/></send>\n")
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
            sends(1, |_| format!("<send event=\"sent\">\n{params}</send>\n"))
        },
    },
    Shape {
        name: "assignments of an algorithm",
        most: any_number,
        written: |n| algorithm(n, |n| format!("<sce:assign target=\"b\" expr=\"{n}\"/>\n")),
    },
    Shape {
        name: "variables of an algorithm",
        most: any_number,
        written: |n| {
            algorithm(n, |n| {
                format!(
                    "<sce:var name=\"v{n}\" type=\"uint32\" init=\"a\"/>\
                     <sce:assign target=\"b\" expr=\"v{n}\"/>\n"
                )
            })
        },
    },
    Shape {
        name: "conditional blocks of an algorithm",
        most: any_number,
        written: |n| {
            algorithm(n, |n| {
                format!(
                    "<sce:if cond=\"a === {n}\"><sce:assign target=\"b\" expr=\"1\"/>\
                     <sce:else><sce:assign target=\"b\" expr=\"2\"/></sce:else></sce:if>\n"
                )
            })
        },
    },
    Shape {
        name: "loops of an algorithm",
        most: any_number,
        written: |n| {
            algorithm(n, |n| {
                format!(
                    "<sce:foreach item=\"v{n}\" in=\"held\">\
                     <sce:assign target=\"b\" expr=\"v{n}\"/></sce:foreach>\n\
                     <sce:while cond=\"b === {n}\" max-iter=\"2\">\
                     <sce:assign target=\"b\" expr=\"0\"/></sce:while>\n"
                )
            })
        },
    },
    Shape {
        name: "entries of a lookup",
        most: any_number,
        written: |n| {
            let entries = each(n, |n| format!("<sce:entry key=\"{n}\" value=\"V{n}\"/>\n"));
            let data = format!(
                "<data id=\"key\" sce:type=\"uint16\" sce:direction=\"in\"/>\n\
                 <data id=\"value\" sce:type=\"string\" sce:direction=\"out\"/>\n\
                 <data id=\"mapping\" sce:default=\"V0\">\n{entries}</data>\n"
            );
            datamodel("lookup", &data)
        },
    },
    Shape {
        name: "outputs of a transform",
        most: any_number,
        written: |n| {
            let outputs = each(n, |n| {
                format!(
                    "<data id=\"o{n}\" sce:type=\"float64\" sce:direction=\"out\" \
                     expr=\"raw * 0.5 + {n}\"/>\n"
                )
            });
            let raw = "<data id=\"raw\" sce:type=\"uint16\" sce:direction=\"in\"/>\n";
            datamodel("transform", &format!("{raw}{outputs}"))
        },
    },
    Shape {
        name: "inputs of a validator",
        most: any_number,
        written: |n| {
            let inputs = each(n, |n| {
                format!(
                    "<data id=\"i{n}\" sce:type=\"uint16\" sce:direction=\"in\" \
                     sce:range-min=\"1\" sce:range-max=\"800\"/>\n"
                )
            });
            let valid = "<data id=\"valid\" sce:type=\"bool\" sce:direction=\"out\"/>\n";
            datamodel("validator", &format!("{inputs}{valid}"))
        },
    },
    Shape {
        name: "points of an interpolation",
        most: any_number,
        written: |n| {
            let axis: Vec<String> = (0..n).map(|n| n.to_string()).collect();
            let values: Vec<String> = (0..n).map(|n| format!("{n}.5")).collect();
            let data = format!(
                "<data id=\"rpm\" sce:type=\"uint16\" sce:direction=\"in\"/>\n\
                 <data id=\"limit\" sce:type=\"float64\" sce:direction=\"out\" \
                 sce:interpolation=\"linear\" sce:out-of-bounds=\"clamp\" \
                 sce:axis-rpm=\"{}\">{}</data>\n",
                axis.join(" "),
                values.join(" ")
            );
            datamodel("interpolation", &data)
        },
    },
    Shape {
        name: "monitors of an observer",
        most: any_number,
        written: |n| {
            let monitors = each(n, |n| {
                format!(
                    "<data id=\"m{n}\" sce:monitor=\"threshold\" sce:enter=\"t &gt; {}.0\" \
                     sce:leave=\"t &lt; {n}.0\" sce:on-enter=\"raised{n}\" \
                     sce:on-leave=\"cleared{n}\"/>\n",
                    n + 1
                )
            });
            let read = "<data id=\"t\" sce:type=\"float64\" sce:direction=\"in\"/>\n";
            datamodel("observer", &format!("{read}{monitors}"))
        },
    },
    Shape {
        name: "values of an enum",
        most: any_number,
        written: |n| {
            let values = each(n, |n| {
                format!("<sce:variant name=\"v{n}\" value=\"{n}\"/>\n")
            });
            let held = format!("<datamodel><data id=\"variants\">\n{values}</data></datamodel>\n");
            vec![component("enum", "sce:underlying-type=\"uint16\"", &held)]
        },
    },
    Shape {
        name: "fields of a codec",
        most: any_number,
        written: |n| {
            let fields = each(n, |n| {
                format!(
                    "<sce:field id=\"b{n}\" sce:type=\"uint8\" sce:byte=\"{n}\" \
                     sce:bit-size=\"8\"/>\n"
                )
            });
            let held = format!("<datamodel>\n{fields}</datamodel>\n");
            vec![component("codec", "sce:default-endian=\"big\"", &held)]
        },
    },
    Shape {
        name: "contents of one length in a codec",
        most: any_number,
        written: measured_contents,
    },
    Shape {
        name: "flags a field of a codec is there by",
        most: seven_flags,
        written: ways_a_field_is_there,
    },
    Shape {
        name: "arms of a variant of a codec",
        most: as_many_as_a_byte_tells,
        written: arms_of_a_variant,
    },
];

/// The document of `shape` with `count` of its things in `language`: generated,
/// or what is said of it.
fn generated(shape: &Shape, count: usize, language: Language, dir: &Path) -> Result<(), String> {
    let mut document = PathBuf::new();
    let mut wide = String::new();
    for (name, text) in (shape.written)(count) {
        document = dir.join(name);
        std::fs::write(&document, &text).expect("write a document");
        wide = text;
    }
    if wide.contains("sce:kind=") {
        let label = sce_build::DocumentLabel::symmetric("wide");
        // The Go of a component names another's package by its module's path.
        let options = sce_build::ForgeCompileOptions {
            go_module_prefix: Some("wide".to_string()),
            ..Default::default()
        };
        return sce_build::stack::run(|| {
            sce_build::compile_forge_with_imports(&wide, label, language, dir, &options)
        })
        .map(|_| ())
        .map_err(|refused| refused.to_string());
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

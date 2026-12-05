// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The generic documents the tests of docs/adr/0166 read: an algorithm, an
//! event schema, a union and a CBOR codec, each with the parameters a test
//! gives it, and an importer of a generic record and a generic codec.
//!
//! One set of documents for the check once (D4) and the condition of data
//! independence (D7), so both are read of documents the reader accepts in
//! the same shapes; and the one tree two reads of a document are compared
//! by (C5).

#![allow(dead_code)]

use std::path::Path;

use sce_build::forge::model::ParsedForge;
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::DocumentLabel;

pub const LABEL: DocumentLabel<'static> = DocumentLabel {
    identifier: "probe",
    diagnostic_label: "probe.scxml",
};

/// An algorithm `probe` whose root holds `declarations`, whose signature holds
/// `signature` and whose body holds `body`.
pub fn algorithm(declarations: &str, signature: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="algorithm" name="probe">
{declarations}
  <sce:signature>
{signature}
  </sce:signature>
  <sce:body>
{body}
  </sce:body>
</scxml>
"#
    )
}

/// An event schema `entry` of revision `revision` whose root holds
/// `declarations` and whose datamodel holds `fields`.
pub fn schema(revision: u32, declarations: &str, fields: &str) -> String {
    let revision = if revision > 1 {
        format!(r#" sce:revision="{revision}""#)
    } else {
        String::new()
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="entry" sce:event-name="probe.entry"{revision}>
{declarations}
  <datamodel>
{fields}
  </datamodel>
</scxml>
"#
    )
}

/// The enum `Kind` of the union `choice` reads its tag from `kind.scxml`:
/// its variants `empty` and `full`.
pub const KIND: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="kind" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="empty" value="0"/>
      <sce:variant name="full" value="1"/>
    </data>
  </datamodel>
</scxml>
"#;

/// A union `choice` over the enum `Kind` whose case `full` is the type
/// parameter `R`, declared of `classes`.
pub fn union(classes: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="union" name="choice">
  <sce:type-param name="R" of="{classes}"/>
  <sce:import kind="enum" src="kind.scxml" as="Kind"/>
  <datamodel>
    <data id="kind" sce:type="enum:Kind">
      <sce:case variant="empty"/>
      <sce:case variant="full" record="$R"/>
    </data>
  </datamodel>
</scxml>
"#
    )
}

/// A CBOR codec `wrap` whose one entry is the type parameter `V`, declared of
/// `classes`, and whose root says `may_fail` of its encode.
pub fn codec(classes: &str, may_fail: bool) -> String {
    let may_fail = if may_fail {
        r#" sce:encode-may-fail="true""#
    } else {
        ""
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encoding="cbor" sce:codec-format="2" name="wrap" version="1.0"{may_fail}>
  <sce:type-param name="V" of="{classes}"/>
  <datamodel>
    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="value" sce:type="$V" sce:key="0" sce:direction="out"/>
  </datamodel>
</scxml>
"#
    )
}

/// A parse as one JSON tree, with the arguments each of its imports passes
/// left out: what two reads of one document agree on, node for node
/// (docs/adr/0166, C5).
pub fn tree_without_arguments(parsed: &ParsedForge) -> serde_json::Value {
    let mut tree = serde_json::to_value(parsed).expect("a parse serializes");
    if let Some(imports) = tree
        .get_mut("imports")
        .and_then(serde_json::Value::as_array_mut)
    {
        for import in imports {
            if let Some(import) = import.as_object_mut() {
                import.remove("arguments");
            }
        }
    }
    tree
}

/// `text`, read where every reader reads a document under [`LABEL`], and
/// accepted.
pub fn parse(text: &str) -> ParsedForge {
    parse_forge_with_imports(text, LABEL)
        .unwrap_or_else(|e| panic!("the generic is accepted: {e:?}"))
        .expect("a forge document")
}

/// Into `dir`: a generic event schema `entry.scxml` whose field is its type
/// parameter `E` of `record_classes`, and a generic CBOR codec `wrap.scxml`
/// whose entry is its type parameter `V` of `codec_classes`.
pub fn write_record_and_codec(dir: &Path, record_classes: &str, codec_classes: &str) {
    std::fs::write(
        dir.join("entry.scxml"),
        schema(
            1,
            &format!(r#"  <sce:type-param name="E" of="{record_classes}"/>"#),
            r#"    <data id="element" sce:type="$E" sce:direction="in"/>"#,
        ),
    )
    .expect("write the record");
    std::fs::write(dir.join("wrap.scxml"), codec(codec_classes, true)).expect("write the codec");
}

/// A generic algorithm of `$T` of `classes` that imports the record and the
/// codec `write_record_and_codec` writes, each at `$T`.
pub fn importer_of(classes: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="algorithm" name="reader">
  <sce:type-param name="T" of="{classes}"/>
  <sce:import kind="event-schema" src="entry.scxml" as="Entry">
    <sce:type-arg name="E" type="$T"/>
  </sce:import>
  <sce:import kind="codec" src="wrap.scxml" as="wrap">
    <sce:type-arg name="V" type="$T"/>
  </sce:import>
  <sce:signature>
    <sce:param name="e" type="record:Entry"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="true"/>
  </sce:body>
</scxml>
"#
    )
}

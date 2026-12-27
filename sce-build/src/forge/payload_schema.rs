// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The payload schema of an event schema (docs/adr/0087, section 1): the wire
//! form of a value of the payload, stated twice, as a JSON Schema (2020-12) and
//! as a GBNF grammar, folded from the one value type by the recursion that
//! sizes it ([`crate::forge::value_type::json_schema_of`],
//! [`crate::forge::value_type::gbnf_of`]).
//!
//! The JSON Schema is the canonical form, compact, its size that of the type
//! and not of its bounds: every schema unit declares it, `JSON_SCHEMA`, beside
//! `EVENT_NAME`, `REVISION`, `DATA_MAX_LEN` and `SCHEMA_ID`, each bound as the
//! build resolved it. The GBNF grammar counts every text's bytes exactly, so
//! its size is linear in the largest text bound; it is a compilation target
//! written only where a grammar is used: `sce-codegen payload-schema --format
//! gbnf`, and the table of the answer schemas a machine names
//! (docs/adr/0087, "Owner's answers", item 4). `sce-codegen payload-schema`
//! prints the unit's JSON Schema byte for byte. The JSON Schema is a wire
//! surface (SCE_WIRE_CONTRACTS.md, the "Payload schema" row), whose subset of
//! 2020-12 is `schemas/sce-payload-schema.v1.schema.json`; the GBNF grammar is
//! its second spelling, in a format SCE does not own, held by the goldens of
//! [`crate::forge::value_type`] and by the recognizer of this module's tests.
//! Both texts are ASCII: a character past it is escaped.
//!
//! Both describe the answer to write; the reader of a payload decides what is
//! accepted, and accepts every text of their languages and more. Both state a
//! record's keys in the order its document declares them, since a decoder
//! held to either writes them in the order it states
//! ([`crate::forge::value_type::SchemaObject`]); the reader takes them in any
//! order.
//!
//! A union document has a payload schema of its own (docs/adr/0092, section
//! 3.1, item 4), so a union may be named as an answer by itself: the same two
//! texts, whose root is the `oneOf` of its cases and the alternation of them,
//! not a record, named by its tag enum's revision (section 8.1).

use std::path::Path;

use crate::forge::model::{EventSchemaModel, ForgeImport, UnionModel};
use crate::forge::value_type::{
    gbnf_object, gbnf_union, json_schema_object, json_schema_union, GbnfRules, GrammarError,
    Keyword, SchemaDefs, SchemaNode, SchemaObject, ScopedUnion, TypeEnv, ValueType,
};

/// The stability status of `schemas/sce-payload-schema.v1.schema.json`, held to
/// the schema file's own header by `schema_file_declares_status`.
/// `SCE_WIRE_CONTRACTS.md` requires one commit to move both.
pub const PAYLOAD_SCHEMA_STATUS: &str = "pre-release";

/// The dialect every payload schema is written in.
pub const DIALECT: &str = "https://json-schema.org/draft/2020-12/schema";

/// What a payload schema's `description` says of its texts' bounds.
pub const BOUND_NOTE: &str =
    "x-sce-max-bytes bounds a text in UTF-8 bytes; maxLength counts characters";

/// The id of the payload schema of the schema `name` at `revision`: its
/// `$id`, and the `SCHEMA_ID` of its unit.
pub fn schema_id(name: &str, revision: u32) -> String {
    format!("urn:sce:schema:{name}:{revision}")
}

/// Which of the two spellings of a payload schema is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PayloadFormat {
    /// The JSON Schema (2020-12).
    JsonSchema,
    /// The GBNF grammar.
    Gbnf,
}

/// The payload schema of an event schema, or of a union document: its id and
/// its two texts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayloadSchema {
    /// `urn:sce:schema:<document name>:<revision>` ([`schema_id`]).
    pub id: String,
    /// The JSON Schema, compact: each object's keywords in the order of
    /// [`Keyword`], a record's keys in the order its document declares them.
    pub json_schema: String,
    /// The GBNF grammar, one rule a line, `root` first.
    pub gbnf: String,
}

/// The JSON Schema of the payload of the schema `name` at `revision`, a record
/// of `fields` read in `env`: what every schema unit declares as
/// `JSON_SCHEMA`. `source_hash` is the `source-hash` of the files the schema
/// is written into (`forge::drift`), carried as `x-sce-source-hash`; a run
/// that writes no headed file has none, and the key is left out. The text is
/// ASCII, every other character escaped.
pub fn json_schema(
    name: &str,
    revision: u32,
    fields: &[(String, ValueType)],
    env: &dyn TypeEnv,
    source_hash: Option<&str>,
) -> Result<String, GrammarError> {
    let mut defs = SchemaDefs::default();
    let root = json_schema_object(fields, env, &mut defs)?;
    Ok(headed(root, name, revision, defs, source_hash))
}

/// The JSON Schema of a value of `union`, the union document of that name at
/// `revision`, its tag enum's (docs/adr/0092, sections 3.1 and 8.1): the
/// `oneOf` of its cases at the root, under the header [`json_schema`] writes.
pub fn union_json_schema(
    revision: u32,
    union: &ScopedUnion,
    source_hash: Option<&str>,
) -> Result<String, GrammarError> {
    let mut defs = SchemaDefs::default();
    let root = json_schema_union(union, &mut defs)?;
    Ok(headed(root, &union.name, revision, defs, source_hash))
}

/// `root`, the schema of the value, with what names the schema and what it
/// says of itself, and the definitions its fold gathered: the text of the
/// payload schema of `name` at `revision`.
fn headed(
    mut root: SchemaObject,
    name: &str,
    revision: u32,
    defs: SchemaDefs,
    source_hash: Option<&str>,
) -> String {
    root.insert(Keyword::Schema, SchemaNode::value(DIALECT));
    root.insert(Keyword::Id, SchemaNode::value(schema_id(name, revision)));
    if let Some(hash) = source_hash {
        root.insert(Keyword::SourceHash, SchemaNode::value(hash));
    }
    root.insert(Keyword::Description, SchemaNode::value(BOUND_NOTE));
    if let Some(defs) = defs.into_node() {
        root.insert(Keyword::Defs, defs);
    }
    root.text()
}

/// The GBNF grammar of the payload, a record of `fields` read in `env`: a
/// compilation target of the type, written where a grammar is used
/// (`sce-codegen payload-schema --format gbnf`, an answer schema's table), not
/// by every unit, since its size is linear in its largest text bound. The text
/// is ASCII, every other character escaped.
pub fn gbnf(fields: &[(String, ValueType)], env: &dyn TypeEnv) -> Result<String, GrammarError> {
    let mut rules = GbnfRules::default();
    let body = gbnf_object(fields, env, &mut rules)?;
    Ok(rules.grammar(&body))
}

/// The GBNF grammar of a value of `union`: its `root` one alternative per
/// case, each beginning with its tag (docs/adr/0092, section 3.1).
pub fn union_gbnf(union: &ScopedUnion) -> Result<String, GrammarError> {
    let mut rules = GbnfRules::default();
    let body = gbnf_union(union, &mut rules)?;
    Ok(rules.grammar(&body))
}

/// The union the union document `model`, read from `path`, is, with the
/// imports `imports` written relative to its directory, and its revision,
/// which is its tag enum's (docs/adr/0092, section 8.1). A tag enum that
/// cannot be read leaves the union no grammar, refused as an alias that names
/// nothing; the import pass reports why in its own words.
fn read_union(
    model: &UnionModel,
    imports: &[ForgeImport],
    path: &Path,
) -> Result<(u32, ScopedUnion), GrammarError> {
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let unresolved = || GrammarError::Unresolved {
        alias: model.tag_enum.clone(),
    };
    let revision = crate::forge::import_source::enum_model_in(imports, base_dir, &model.tag_enum)
        .ok_or_else(unresolved)?
        .revision();
    let union = crate::forge::import_source::scoped_written_union(path, model, imports, base_dir)
        .ok_or_else(unresolved)?;
    Ok((revision, union))
}

/// The text of `format` of a value of the union document `model`, read from
/// `path` with its imports `imports`: what `sce-codegen payload-schema` prints
/// for a union document (docs/adr/0092, section 3.1, item 4).
pub fn text_of_union(
    model: &UnionModel,
    imports: &[ForgeImport],
    path: &Path,
    format: PayloadFormat,
    source_hash: Option<&str>,
) -> Result<String, GrammarError> {
    let (revision, union) = read_union(model, imports, path)?;
    match format {
        PayloadFormat::JsonSchema => union_json_schema(revision, &union, source_hash),
        PayloadFormat::Gbnf => union_gbnf(&union),
    }
}

/// The text of `format` of the payload of `schema`, whose imports `imports`
/// are written relative to `base_dir`, the schema's directory: what
/// `sce-codegen payload-schema` prints, read in the scope a unit's sizes are
/// read in ([`crate::forge::import_source::type_scope`]).
pub fn text_of_event_schema(
    schema: &EventSchemaModel,
    imports: &[ForgeImport],
    base_dir: &Path,
    format: PayloadFormat,
    source_hash: Option<&str>,
) -> Result<String, GrammarError> {
    let scope = crate::forge::import_source::type_scope(imports, base_dir);
    let fields = schema.typed_fields();
    match format {
        PayloadFormat::JsonSchema => json_schema(
            &schema.name,
            schema.revision(),
            &fields,
            &scope,
            source_hash,
        ),
        PayloadFormat::Gbnf => gbnf(&fields, &scope),
    }
}

impl PayloadSchema {
    /// Both texts of the payload schema of the schema `name` at `revision`
    /// ([`json_schema`], [`gbnf`]): what a table of the answer schemas a
    /// machine names holds for each.
    pub fn of(
        name: &str,
        revision: u32,
        fields: &[(String, ValueType)],
        env: &dyn TypeEnv,
        source_hash: Option<&str>,
    ) -> Result<Self, GrammarError> {
        Ok(Self {
            id: schema_id(name, revision),
            json_schema: json_schema(name, revision, fields, env, source_hash)?,
            gbnf: gbnf(fields, env)?,
        })
    }

    /// Both texts of the payload schema of `schema`, read as
    /// [`text_of_event_schema`] reads it.
    pub fn of_event_schema(
        schema: &EventSchemaModel,
        imports: &[ForgeImport],
        base_dir: &Path,
        source_hash: Option<&str>,
    ) -> Result<Self, GrammarError> {
        let scope = crate::forge::import_source::type_scope(imports, base_dir);
        Self::of(
            &schema.name,
            schema.revision(),
            &schema.typed_fields(),
            &scope,
            source_hash,
        )
    }

    /// Both texts of the payload schema of a value of `union`, the union
    /// document of that name at `revision` ([`union_json_schema`],
    /// [`union_gbnf`]).
    pub fn of_union(
        revision: u32,
        union: &ScopedUnion,
        source_hash: Option<&str>,
    ) -> Result<Self, GrammarError> {
        Ok(Self {
            id: schema_id(&union.name, revision),
            json_schema: union_json_schema(revision, union, source_hash)?,
            gbnf: union_gbnf(union)?,
        })
    }

    /// Both texts of the payload schema of the union document `model`, read
    /// as [`text_of_union`] reads it.
    pub fn of_union_document(
        model: &UnionModel,
        imports: &[ForgeImport],
        path: &Path,
        source_hash: Option<&str>,
    ) -> Result<Self, GrammarError> {
        let (revision, union) = read_union(model, imports, path)?;
        Self::of_union(revision, &union, source_hash)
    }

    /// The text of one spelling.
    pub fn text(&self, format: PayloadFormat) -> &str {
        match format {
            PayloadFormat::JsonSchema => &self.json_schema,
            PayloadFormat::Gbnf => &self.gbnf,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // What the two spellings hold is judged in
    // `sce-build/tests/a_payload_schema_holds_what_its_type_holds.rs`, with the
    // runtime's reader of the values.
    const SCHEMA: &str = include_str!("../../../schemas/sce-payload-schema.v1.schema.json");

    #[test]
    fn schema_file_declares_status() {
        let schema: serde_json::Value =
            serde_json::from_str(SCHEMA).expect("the payload schema's schema is JSON");
        assert_eq!(
            schema["x-sce-schema-status"].as_str(),
            Some(PAYLOAD_SCHEMA_STATUS),
            "schemas/sce-payload-schema.v1.schema.json x-sce-schema-status disagrees with \
             PAYLOAD_SCHEMA_STATUS; SCE_WIRE_CONTRACTS.md requires one commit to move both",
        );
    }
}

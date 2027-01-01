// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// SCE Forge: Extended SCXML kind system for multi-pattern code generation.
//
// Extends W3C SCXML with `sce:kind` attribute to support code generation
// beyond state machines: transforms, lookups, conditions, codecs, and more.

pub mod algorithm_end;
pub mod algorithm_graph;
// The judges of an algorithm body, in the order they are asked.
pub mod algorithm_judgement;
pub(crate) mod algorithm_names;
pub mod algorithm_reads;
// What the names of an algorithm body are typed as.
pub mod algorithm_types;
pub mod algorithm_union;
pub mod ast_export;
pub mod audit_entry;
pub mod bit_layout;
pub mod blob_ref;
pub mod body_reads;
pub mod bound_expr;
pub mod bound_spelling;
pub mod budget;
pub mod buffer_call;
pub mod buffer_pool_fsm;
// Whether a C11 algorithm builds the value it returns where its caller holds it.
pub mod built_in_place;
pub mod c11_reasons;
// The C11 readings that answer a value or that there is none.
pub mod c11_results;
pub mod c11_scratch;
// What a call of an algorithm's body names.
pub mod call_target;
pub mod cbor_codec;
// Where the admission of a chain and its entry identifier read an entry.
pub mod chain_admission;
// The table a walk of a chain is made of.
pub mod chain_scan;
pub mod chain_site;
pub mod chain_tables;
pub mod check_once;
pub mod codec_call;
pub mod codec_constraints;
pub mod codec_door;
pub mod codec_end;
pub mod codec_failure;
pub mod codec_format;
pub mod codec_roles;
pub mod codec_size;
pub mod codec_table;
// Which constructs of a codec each backend prints.
pub mod codec_support;
pub mod codec_totality;
pub mod codegen_markers;
pub mod codegen_matrix;
pub mod composed_lowering;
pub mod const_fold;
pub mod content_line_codec;
pub mod content_line_enum;
pub mod contract;
pub mod cost_term;
pub mod coverage;
pub mod cross_doc_registry;
pub mod cross_kind_check;
pub mod cross_plan;
pub mod cross_print;
pub mod cycle_check;
pub mod cycle_expand;
pub mod data_independence;
pub mod decimal_lanes;
pub mod decimal_result;
pub mod declared_names;
pub mod delay_count;
pub mod deployment;
pub mod diagnostic;
// What the golden records of a family of errors are held to, whichever crate
// raises them (docs/adr/0245, D4). Only a test build has it.
#[cfg(test)]
pub(crate) mod diagnostic_records;
pub mod document_digest;
pub mod drift;
pub mod encode_failure;
pub mod encode_plan;
// The declaration of an enum document in the languages that print one from its model.
pub mod enum_declaration;
pub mod enum_naming;
pub mod error;
pub mod event_schema_check;
pub mod exemption;
pub mod expr;
pub mod expression_site;
pub mod extern_emit;
pub mod extern_unit;
pub mod extern_validator;
pub(crate) mod field_walk;
pub mod grammar;
pub mod grammar_codec;
pub mod grammar_walk;
pub mod graph;
pub mod held_kinds;
pub mod host_handle;
pub mod host_invoker_interface;
pub mod http_form;
// An import of a forge document as every backend reads it, resolved.
pub mod import_context;
// What an import is named by in each language, from the document it names.
pub mod import_identity;
pub mod import_source;
pub mod import_use;
// What the codecs a codec imports say of it, read down the chain of imports.
pub mod imported_codec;
pub mod inductive;
pub mod inline_size;
pub mod instance;
pub mod int_ranges;
pub mod intrinsic_registry;
pub mod iteration_bound;
pub mod journal;
// What the ECMAScript of a static document calls the runtime it is installed with.
pub mod js_names;
pub mod json_depth;
pub mod json_object_lanes;
pub mod json_object_positions;
pub mod kind_basis;
pub mod kind_catalog;
// A type and a value as one language spells them, the imports of a document known.
pub mod lang_ctx;
pub mod lent;
pub mod lift;
pub mod limit_term;
pub mod limits;
pub mod link_close;
pub mod link_coupling;
pub mod link_cpp;
pub mod link_dial;
pub mod link_framing;
pub mod link_handle;
pub mod link_rows;
pub mod link_send;
// The name an id of a forge document is bound to in a function of its unit.
pub mod local_spelling;
pub mod manifest;
pub(crate) mod map_order;
pub mod map_searches;
pub mod message_catalog;
pub mod message_format;
pub mod model;
pub mod model_answer;
pub mod namespace;
pub mod narrowing;
pub mod native_action;
pub mod normal_form;
pub mod open_value_lanes;
pub(crate) mod optional_record_call;
pub mod ownership_contract;
pub mod page;
pub mod param_bounds;
// The bits of a carrier a codec derives from the arm a value it holds has.
pub mod parent_tag;
pub mod parser;
// A field of a typed record of a machine: its type, and the JSON it is on the wire.
pub mod payload_fields;
// What a machine calls the typed data of an event.
pub mod payload_names;
pub mod payload_record;
pub mod payload_schema;
pub mod pool_registry;
pub mod present_if;
pub mod previous_value;
pub mod principal;
pub mod print;
// What a document that imports a codec reads of the form the codec is printed in.
pub mod printed_form;
pub mod provenance;
pub mod pseudo;
pub mod quantity;
pub mod quantity_check;
pub mod quantity_codegen;
pub mod record_map;
pub mod record_view;
pub mod regexp_literal;
pub mod regexp_value;
pub mod requirement_nodes;
pub mod retention;
pub mod review_table;
pub mod revocation;
pub mod ring_ops;
pub mod rust_algorithm_map;
// How a generated Rust test writes a byte string in the test log.
pub mod rust_canonical;
pub mod rust_codec_call;
pub mod rust_optional;
pub mod saved_migration;
pub mod schema_revision;
pub mod schema_unit_type;
pub mod seam;
pub mod seam_call;
// The names of a seam, as its interface and its callers write them.
pub mod seam_names;
pub mod sensitivity;
pub(crate) mod shared_admissions;
pub mod shared_bodies;
pub mod shared_chain_bodies;
pub(crate) mod shared_head_writes;
pub(crate) mod shared_scans;
pub mod shared_view_reads;
pub mod size_model;
pub mod sourcemap;
pub mod stack_sum;
pub mod standard_host;
// The one function a stateless forge document is called by.
pub mod stateless_function;
pub mod static_datamodel;
pub mod static_enum;
pub mod static_imports;
pub mod static_lowering;
pub mod stdlib;
// What a storage profile of a Rust codec answers for.
pub mod storage_fields;
// What of a codec the Swift backend does not write.
pub mod swift_codec_unlowered;
// What of a document the Swift backend does not write.
pub mod swift_unlowered;
pub mod symbol_mangling;
pub mod target_plugin;
pub mod tensor_graph;
pub mod term;
pub mod test_profile;
pub mod test_profile_assembly;
pub mod test_template_check;
pub mod text_bound;
pub mod text_lift;
pub mod text_template;
pub mod transform_dep_check;
pub mod turn_sample;
pub mod type_ctx;
pub mod type_param;
// How each language spells the type of a value a forge document declares.
pub mod type_spelling;
pub mod typed_invoke;
pub mod types;
pub mod union_check;
// Which documents are generated from the pinned Unicode and CLDR data.
mod unicode_data;
// What the unit generated from a forge document is named, and what it declares.
pub mod unit_names;
pub mod unpseudo;
// The use lines of a Rust module, made of the names its code writes.
pub mod use_lines;
pub mod validate;
pub mod value_path;
// How each language spells a value a forge document writes.
pub mod value_spelling;
pub mod value_type;
pub mod view;
pub mod xsd_validator;

/// The canonical tag of a language and its parent locales, which a catalog is checked by and a host
/// chooses a language by: one code of both sides (docs/adr/0158, D2 and D5).
pub use sce_rust_text::language as language_tag;

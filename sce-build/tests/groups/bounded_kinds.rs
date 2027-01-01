// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Forge kinds that hold state in bounded storage: queues, pools, caches, logs, timers,
//! workers.

#[path = "../common/mod.rs"]
mod common;

#[path = "../a_gated_arm_is_compiled_only_where_its_feature_is_on.rs"]
mod a_gated_arm_is_compiled_only_where_its_feature_is_on;
#[path = "../broadcast_log_kind.rs"]
mod broadcast_log_kind;
#[path = "../c1_timer.rs"]
mod c1_timer;
#[path = "../c2_worker_codegen.rs"]
mod c2_worker_codegen;
#[path = "../c2_worker_outbox.rs"]
mod c2_worker_outbox;
#[path = "../c2_worker_scheduler_codes.rs"]
mod c2_worker_scheduler_codes;
#[path = "../c2_worker_schema.rs"]
mod c2_worker_schema;
#[path = "../c3_no_std_codegen.rs"]
mod c3_no_std_codegen;
#[path = "../c3_no_std_template.rs"]
mod c3_no_std_template;
#[path = "../c5_cache_maintenance.rs"]
mod c5_cache_maintenance;
#[path = "../c6_bounded_collection.rs"]
mod c6_bounded_collection;
#[path = "../c6_bounded_collection_cross_doc.rs"]
mod c6_bounded_collection_cross_doc;
#[path = "../c6_bounded_collection_go_python_c11_emit.rs"]
mod c6_bounded_collection_go_python_c11_emit;
#[path = "../c6_bounded_collection_rust_emit.rs"]
mod c6_bounded_collection_rust_emit;
#[path = "../c7_get_by_slot_foundation.rs"]
mod c7_get_by_slot_foundation;
#[path = "../c7_keyexpr_field_match.rs"]
mod c7_keyexpr_field_match;
#[path = "../c7_keyexpr_fixture.rs"]
mod c7_keyexpr_fixture;
#[path = "../c7_keyexpr_match.rs"]
mod c7_keyexpr_match;
#[path = "../codec_totality.rs"]
mod codec_totality;
#[path = "../cross_kind_typed_binding.rs"]
mod cross_kind_typed_binding;
#[path = "../enum_kind.rs"]
mod enum_kind;
#[path = "../event_schema_kind.rs"]
mod event_schema_kind;
#[path = "../extern_emit_sidecar.rs"]
mod extern_emit_sidecar;
#[path = "../extern_intrinsic_registry.rs"]
mod extern_intrinsic_registry;
#[path = "../extern_target_plugin.rs"]
mod extern_target_plugin;
#[path = "../feature_conditions.rs"]
mod feature_conditions;
#[path = "../feature_model_kind.rs"]
mod feature_model_kind;
#[path = "../history_overlaps_differential.rs"]
mod history_overlaps_differential;
#[path = "../queue_kind.rs"]
mod queue_kind;

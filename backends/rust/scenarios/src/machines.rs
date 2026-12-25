// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The table that says which committed machine ([`crate::integration`]) replays
//! which scenario.

use crate::hosts::ChildHosts;
use crate::{hosts, replay_with_hosts, Hosts};
use sce_rust_runtime::saved_state::SavedState;
use sce_rust_runtime::{Engine, SceClock};

/// The session id every replayed machine is given (docs/adr/0045, "Questions the
/// owner answered" 2). A replay reads the machine through its saved state, which
/// names the session, and `wasm32-unknown-unknown` has no source of randomness to
/// draw one from, so its host gives it where it builds the machine, as every host
/// there does (a machine there has no constructor that does not take one).
const REPLAY_SESSION_ID: &str = "replay";

/// The incarnation every replayed machine is given with its id (docs/adr/0150,
/// D6), for the same reason: a machine on a target with no randomness is given
/// both by its host, and a replay is the same run each time it is made.
const REPLAY_INCARNATION: ::sce_rust_runtime::helpers::session_id::Incarnation = [0x7e; 16];

/// The machine's policy as a row builds it, written into `$slot` (docs/adr/0175,
/// D6): a machine with `<sce:action>`s takes the host that records them, and a
/// machine whose children are given hosts takes the host `hosts::<builder>`
/// makes, which writes each child's into the book. Each is built under
/// [`REPLAY_SESSION_ID`] and [`REPLAY_INCARNATION`].
macro_rules! policy {
    ($slot:ident, $policy:ident) => {
        $policy::new_with_identity_in_place($slot, REPLAY_SESSION_ID, REPLAY_INCARNATION)
            .expect("the replay's session id is an Nmtoken")
    };
    ($slot:ident, $policy:ident, host $host:ident) => {
        $policy::new_with_identity_in_place(
            $slot,
            REPLAY_SESSION_ID,
            REPLAY_INCARNATION,
            $host::default(),
        )
        .expect("the replay's session id is an Nmtoken")
    };
    // A machine that states a duty refuses a host that only simulates it, and the
    // recording host simulates, so a replay that drives one with it says so
    // (docs/adr/0038).
    ($slot:ident, $policy:ident, simulated $host:ident) => {
        $policy::new_simulated_with_identity_in_place(
            $slot,
            REPLAY_SESSION_ID,
            REPLAY_INCARNATION,
            $host::default(),
        )
        .expect("the replay's session id is an Nmtoken")
    };
    ($slot:ident, $policy:ident, children $builder:ident, $book:ident) => {
        $policy::new_with_identity_in_place(
            $slot,
            REPLAY_SESSION_ID,
            REPLAY_INCARNATION,
            hosts::$builder(&$book),
        )
        .expect("the replay's session id is an Nmtoken")
    };
    // A machine built from the values its deployment supplies (docs/adr/0109, D12)
    // takes them last, a copy for each machine the row builds.
    ($slot:ident, $policy:ident, deployed $values:ident, $deployment:ident) => {
        $policy::new_with_identity_in_place(
            $slot,
            REPLAY_SESSION_ID,
            REPLAY_INCARNATION,
            $deployment.clone(),
        )
        .expect("the replay's session id is an Nmtoken")
    };
    // ... after the host that only simulates its duties, for a machine that states
    // one.
    ($slot:ident, $policy:ident, simulated $host:ident, deployed $values:ident, $deployment:ident) => {
        $policy::new_simulated_with_identity_in_place(
            $slot,
            REPLAY_SESSION_ID,
            REPLAY_INCARNATION,
            $host::default(),
            $deployment.clone(),
        )
        .expect("the replay's session id is an Nmtoken")
    };
    // A machine opened with values (docs/adr/0206, D3) is opened, never built: it
    // takes them, and the runs its maps are held over, made for the replay's life
    // at the lengths the values need, new for each machine the row opens.
    ($slot:ident, $policy:ident, opened $open:ident, $opened:ident) => {
        $policy::open_with_identity_in_place(
            $slot,
            ::sce_rust_runtime::helpers::session_id::SessionId::new(REPLAY_SESSION_ID),
            REPLAY_INCARNATION,
            $opened,
            $opened
                .needs()
                .expect("the scenario's `open` is in the range its machine declares")
                .for_life(),
        )
        .expect("the machine opens over runs of the lengths its values need")
    };
}

/// The values a row's machine is built from: for a row marked `^ <Values>`, the
/// scenario's `deployment` read by `<Values>::read` and bound to `$deployment`;
/// for every other row, a scenario that gives none.
macro_rules! read_deployment {
    ($deployment:ident, $text:expr) => {
        crate::no_deployment($text)
    };
    ($deployment:ident, $text:expr, $values:ident) => {
        let $deployment = crate::deployment_of($text, $values::read);
    };
}

/// The values a row's machine is opened with: for a row marked `% <Open>`, the
/// scenario's `open` read by `<Open>::read` and bound to `$opened`; for every
/// other row, a scenario that gives none.
macro_rules! read_open {
    ($opened:ident, $text:expr) => {
        crate::no_open($text)
    };
    ($opened:ident, $text:expr, $open:ident) => {
        let $opened = crate::open_of($text, $open::read);
    };
}

/// The clock a row's machine is restored on: the manual one at zero for a row
/// marked `@ Manual`, which the saved state's waiting sends are measured from as
/// they were saved at it, and the engine's own default for every other.
macro_rules! restore_clock {
    () => {
        SceClock::default()
    };
    ($manual:ident) => {
        SceClock::$manual(0)
    };
}

/// A row's replay: with the reader of what its host recorded, or of what its
/// children's hosts did, or without; and with `$restore`, which builds the
/// machine again from a saved state for a step that restores (docs/adr/0045).
macro_rules! replay_row {
    ($engine:ident, $restore:expr, $text:expr) => {
        replay_with_hosts(
            $engine,
            |engine| engine.save_at(0).expect("saves"),
            Hosts::none().restorer($restore),
            $text,
        )
    };
    ($engine:ident, $restore:expr, $text:expr, calls $calls:ident) => {{
        let mut seen = 0usize;
        replay_with_hosts(
            $engine,
            |engine| engine.save_at(0).expect("saves"),
            Hosts::none()
                .host_calls(|engine| hosts::$calls(engine, &mut seen))
                .restorer($restore),
            $text,
        )
    }};
    // ... and that gives its host the values of the machine's inputs the scenario
    // states (docs/adr/0172, D4).
    ($engine:ident, $restore:expr, $text:expr, calls $calls:ident, inputs $inputs:ident) => {{
        let mut seen = 0usize;
        replay_with_hosts(
            $engine,
            |engine| engine.save_at(0).expect("saves"),
            Hosts::none()
                .host_calls(|engine| hosts::$calls(engine, &mut seen))
                .inputs(hosts::$inputs)
                .restorer($restore),
            $text,
        )
    }};
    // The builder is named by the row so that the repetition that carries the book
    // is the one that carries it; the policy was built with it already.
    ($engine:ident, $restore:expr, $text:expr, children $book:ident $builder:ident) => {
        replay_with_hosts(
            $engine,
            |engine| engine.save_at(0).expect("saves"),
            Hosts::none()
                .child_hosts(|| $book.take())
                .restorer($restore),
            $text,
        )
    };
}

/// Runs one row of the table in a frame of its own, which ends before [`run`]
/// returns.
///
/// A machine that keeps its collections in itself (`Inline`, docs/adr/0086,
/// section 16.3) is as large as its bounds, so a row builds its machine, and the
/// machine its restore builds, in a box (docs/adr/0175, D6). What stays in a
/// row's frame is what the row holds beside them: its host, its readers and its
/// closures. Built in `run`'s own frame, those of each row would be slots of
/// that one frame wherever the compiler does not overlap them, so the stack
/// every replay starts on would grow with each row the table gains, whichever
/// row runs. Kept out of line, a row's slots are its own frame's: the stack a
/// replay needs is what its own row needs, the same for a table of any length.
#[inline(never)]
fn in_a_frame_of_its_own(row: impl FnOnce()) {
    row();
}

/// One row per scenario: the file it is read from, and the machine that replays
/// it. A machine may serve several scenarios (`static_counter_bound` replays the
/// machine `static_counter` does), which is why this is a table and not a rule on
/// the names.
///
/// A row marked `@ Manual` is replayed on a manual clock at zero, which the
/// scenario's `advance_ms` and `advance_us` steps move on: a scenario of a
/// delayed send waits the time it names and not the time the replay happened to
/// take. Every other row
/// keeps the clock the engine starts on, and that is the point of leaving it
/// alone: on `wasm32-unknown-unknown` the engine's own default is host-owned
/// time, and a replay that set a clock for every engine would never use it.
///
/// A row marked `+ <Host> => <reader>` is a machine with `<sce:action>`s: it takes
/// the host of that name, which records what it is asked, and `hosts::<reader>`
/// turns that into the calls a scenario's `host_calls` states.
///
/// A row marked `~ <Host> => <reader>` is the same for a machine that states a duty
/// (docs/adr/0038): the host records and so only simulates, and the machine is built
/// through `new_simulated` to say that it means to run on one.
///
/// A row marked `& <builder>` is a machine whose children are given hosts: its
/// policy takes the host `hosts::<builder>` makes of the book the row replays with,
/// and the scenario's `child_hosts` are read from that book.
///
/// A row marked `< <writer>` is a machine with inputs (docs/adr/0172, D4), whose host
/// is a `+` row's: `hosts::<writer>` gives that host the value of each input the
/// scenario states, which the machine reads from the next turn it opens on.
///
/// A row marked `^ <Values>` is a machine built from the values its deployment
/// supplies (docs/adr/0109, D12): `<Values>` is the type its build wrote for them,
/// whose reader reads the scenario's `deployment` as a host reads a configuration
/// file, and the machine and the one its restore builds are each built from them.
/// A row with no mark replays a scenario that gives no `deployment`.
///
/// A row marked `% <Open>` is a machine opened with values (docs/adr/0206, D3):
/// `<Open>` is the type its build wrote for them, whose reader reads the
/// scenario's `open`, and the machine and the one its restore opens are each
/// opened with them, over runs made for the replay's life at the lengths they
/// need. A row without it replays a scenario that gives no `open`.
///
/// What a machine sends its Mesh peers needs no mark: the replay records it for
/// every machine, and a scenario's `sent` is held to what was recorded.
macro_rules! scenarios {
    ($($name:literal => $module:ident::{$policy:ident, $persist:ident} $(@ $manual:ident)? $(+ $host:ident => $calls:ident)? $(~ $shost:ident => $scalls:ident)? $(& $builder:ident)? $(< $inputs:ident)? $(^ $values:ident)? $(% $open:ident)?;)*) => {
        /// The scenarios this crate can replay, by file name.
        pub const NAMES: &[&str] = &[$($name),*];

        /// The text of the scenario `name`, from the file it is committed in.
        pub fn scenario_text(name: &str) -> Option<&'static str> {
            match name {
                $($name => Some(include_str!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../../sce-build/tests/fixtures/static_datamodel/scenarios/",
                    $name,
                    ".json"
                ))),)*
                _ => None,
            }
        }

        /// The module of the machine that replays the scenario `name`, its
        /// row's `<stem>_sm`: what a test that holds every row of one machine
        /// to something names them by. `None` for a name that is not a
        /// scenario of this table.
        pub fn machine_of(name: &str) -> Option<&'static str> {
            match name {
                $($name => Some(stringify!($module)),)*
                _ => None,
            }
        }

        /// Replay the scenario `name` against its machine. Panics, with the step
        /// and what differed, where the machine does not do what the scenario
        /// holds it to; and for a name that is not a scenario of this table.
        pub fn run(name: &str) {
            match name {
                $($name => in_a_frame_of_its_own(|| {
                    use crate::integration::static_datamodel::$module::{$persist, $policy $(, $host)? $(, $shost)? $(, $values)? $(, $open)?};
                    #[allow(unused_variables)]
                    let book = ChildHosts::default();
                    let text = scenario_text($name).expect("the table names its own scenario");
                    read_deployment!(deployment, text $(, $values)?);
                    read_open!(opened, text $(, $open)?);
                    // docs/adr/0175, D6: the machine is built in its box, its policy
                    // written there, so no frame holds a copy of it.
                    #[allow(unused_mut)]
                    let mut engine = Engine::new_boxed_with(|slot| {
                        Ok::<_, std::convert::Infallible>(policy!(slot, $policy $(, host $host)? $(, simulated $shost)? $(, children $builder, book)? $(, deployed $values, deployment)? $(, opened $open, opened)?))
                    })
                    .unwrap_or_else(|never| match never {});
                    $(engine.set_clock(SceClock::$manual(0));)?
                    // docs/adr/0045: the machine a step that restores takes in
                    // place of the one it saved, built as this one was, in a box
                    // of its own.
                    let restore = |saved: &SavedState| {
                        <Engine<_> as $persist>::restore_boxed(
                            |slot| Ok(policy!(slot, $policy $(, host $host)? $(, simulated $shost)? $(, children $builder, book)? $(, deployed $values, deployment)? $(, opened $open, opened)?)),
                            saved,
                            restore_clock!($($manual)?),
                            0,
                        )
                        .expect("the saved machine restores")
                    };
                    replay_row!(
                        engine,
                        restore,
                        text
                        $(, calls $calls)?
                        $(, calls $scalls)?
                        $(, children book $builder)?
                        $(, inputs $inputs)?
                    );
                }),)*
                other => panic!("`{other}` is not a scenario of this table"),
            }
        }
    };
}

/// The scenarios of the directory this table has no row for yet, each with why:
/// the generator refuses their machine for Rust by name
/// (`generate/unsupported-feature`), so there is no module a row could build it
/// from. The step that lowers the construct on Rust generates the machine, takes
/// the entry off and adds the row. Emptied when Rust came to hold a list of
/// texts (docs/adr/0086, section 7.3), the last that held `linkstate_interest`
/// back, and again when Rust came to walk a map in the order of the comparison
/// its type names (docs/adr/0207, "Order of work", step 4), which held
/// `static_map_key_order` back while the Interpreter alone walked one, and
/// once more when a Rust algorithm came to be lent such a map and to return
/// one (step 7), which held `static_map_key_order_lent` back.
pub const NOT_YET_LOWERED: &[(&str, &str)] = &[];

scenarios! {
    "linkstate_interest" => linkstate_interest_sm::{LinkstateInterestPolicy, LinkstateInterestPersist};
    "presence_peer_alice" => presence_peer_sm::{PresencePeerPolicy, PresencePeerPersist} @ Manual;
    "presence_peer_bob" => presence_peer_sm::{PresencePeerPolicy, PresencePeerPersist} @ Manual;
    "presence_peer_server" => presence_peer_sm::{PresencePeerPolicy, PresencePeerPersist} @ Manual;
    "record_list_alone" => record_list_sm::{RecordListPolicy, RecordListPersist};
    "record_list_change" => record_list_sm::{RecordListPolicy, RecordListPersist};
    "record_list_concurrent_clears" => record_list_parent_sm::{RecordListParentPolicy, RecordListParentPersist};
    "record_list_journal" => record_list_sm::{RecordListPolicy, RecordListPersist};
    "record_list_offline" => record_list_sm::{RecordListPolicy, RecordListPersist};
    "record_list_out_of_causal_order_is_not_given" => record_list_sm::{RecordListPolicy, RecordListPersist};
    "record_list_parent" => record_list_parent_sm::{RecordListParentPolicy, RecordListParentPersist};
    "record_list_person" => record_list_sm::{RecordListPolicy, RecordListPersist};
    "record_list_provisional" => record_list_sm::{RecordListPolicy, RecordListPersist};
    "record_list_raise" => record_list_sm::{RecordListPolicy, RecordListPersist};
    "record_list_recall" => record_list_sm::{RecordListPolicy, RecordListPersist};
    "record_list_restore" => record_list_sm::{RecordListPolicy, RecordListPersist};
    "record_list_retire" => record_list_sm::{RecordListPolicy, RecordListPersist};
    "record_list_verdict" => record_list_parent_sm::{RecordListParentPolicy, RecordListParentPersist};
    "sheet_peer_alice" => sheet_peer_sm::{SheetPeerPolicy, SheetPeerPersist};
    "sheet_peer_bob" => sheet_peer_sm::{SheetPeerPolicy, SheetPeerPersist};
    "sheet_peer_server" => sheet_peer_sm::{SheetPeerPolicy, SheetPeerPersist};
    "static_block_ends" => static_block_ends_sm::{StaticBlockEndsPolicy, StaticBlockEndsPersist};
    "static_block_ends_list" => static_block_ends_list_sm::{StaticBlockEndsListPolicy, StaticBlockEndsListPersist};
    "static_bytes" => static_bytes_sm::{StaticBytesPolicy, StaticBytesPersist};
    "static_bytes_wire" => static_bytes_wire_sm::{StaticBytesWirePolicy, StaticBytesWirePersist};
    "static_cancel_expr" => static_cancel_expr_sm::{StaticCancelExprPolicy, StaticCancelExprPersist} @ Manual;
    "static_child_host" => static_child_host_sm::{StaticChildHostPolicy, StaticChildHostPersist} & static_child_host;
    "static_child_host_hybrid" => static_child_host_hybrid_sm::{StaticChildHostHybridPolicy, StaticChildHostHybridPersist} & static_child_host_hybrid;
    "static_child_mesh" => static_child_mesh_sm::{StaticChildMeshPolicy, StaticChildMeshPersist};
    "static_composed_content" => static_composed_content_sm::{StaticComposedContentPolicy, StaticComposedContentPersist};
    "static_composed_payload" => static_composed_payload_sm::{StaticComposedPayloadPolicy, StaticComposedPayloadPersist};
    "static_composed_relay" => static_composed_relay_sm::{StaticComposedRelayPolicy, StaticComposedRelayPersist};
    "static_counter" => static_counter_sm::{StaticCounterPolicy, StaticCounterPersist};
    "static_counter_bound" => static_counter_sm::{StaticCounterPolicy, StaticCounterPersist};
    "static_deployed_frames" => static_deployed_frames_sm::{StaticDeployedFramesPolicy, StaticDeployedFramesPersist} @ Manual ~ RecordingStaticDeployedFramesActions => static_deployed_frames ^ StaticDeployedFramesDeployment;
    "static_deployed_table" => static_deployed_table_sm::{StaticDeployedTablePolicy, StaticDeployedTablePersist} ^ StaticDeployedTableDeployment;
    "static_deployed_table_empty" => static_deployed_table_sm::{StaticDeployedTablePolicy, StaticDeployedTablePersist} ^ StaticDeployedTableDeployment;
    "static_deployment" => static_deployment_sm::{StaticDeploymentPolicy, StaticDeploymentPersist} ^ StaticDeploymentDeployment;
    "static_donedata" => static_donedata_sm::{StaticDonedataPolicy, StaticDonedataPersist};
    "static_donedata_content" => static_donedata_content_sm::{StaticDonedataContentPolicy, StaticDonedataContentPersist};
    "static_donedata_content_lost" => static_donedata_content_sm::{StaticDonedataContentPolicy, StaticDonedataContentPersist};
    "static_donedata_content_text" => static_donedata_content_sm::{StaticDonedataContentPolicy, StaticDonedataContentPersist};
    "static_donedata_content_value" => static_donedata_content_sm::{StaticDonedataContentPolicy, StaticDonedataContentPersist};
    "static_donedata_record" => static_donedata_record_sm::{StaticDonedataRecordPolicy, StaticDonedataRecordPersist};
    "static_enum" => static_enum_sm::{StaticEnumPolicy, StaticEnumPersist};
    "static_enum_number" => static_enum_number_sm::{StaticEnumNumberPolicy, StaticEnumNumberPersist};
    "static_event_arrival" => static_event_arrival_sm::{StaticEventArrivalPolicy, StaticEventArrivalPersist};
    "static_event_wildcard" => static_event_wildcard_sm::{StaticEventWildcardPolicy, StaticEventWildcardPersist};
    "static_foreach" => static_foreach_sm::{StaticForeachPolicy, StaticForeachPersist};
    "static_forge_calls" => static_forge_calls_sm::{StaticForgeCallsPolicy, StaticForgeCallsPersist};
    "static_history" => static_history_sm::{StaticHistoryPolicy, StaticHistoryPersist};
    "static_host_call" => static_host_call_sm::{StaticHostCallPolicy, StaticHostCallPersist} + RecordingStaticHostCallActions => static_host_call;
    "static_host_duty" => static_host_duty_sm::{StaticHostDutyPolicy, StaticHostDutyPersist} ~ RecordingStaticHostDutyActions => static_host_duty;
    "static_invoke" => static_invoke_sm::{StaticInvokePolicy, StaticInvokePersist};
    "static_invoke_abort" => static_invoke_sm::{StaticInvokePolicy, StaticInvokePersist};
    "static_invoke_channels" => static_invoke_channels_sm::{StaticInvokeChannelsPolicy, StaticInvokeChannelsPersist};
    "static_invoke_channels_restored" => static_invoke_channels_sm::{StaticInvokeChannelsPolicy, StaticInvokeChannelsPersist};
    "static_invoke_optional" => static_invoke_optional_sm::{StaticInvokeOptionalPolicy, StaticInvokeOptionalPersist};
    "static_invoke_params" => static_invoke_params_sm::{StaticInvokeParamsPolicy, StaticInvokeParamsPersist};
    "static_invoke_string" => static_invoke_string_sm::{StaticInvokeStringPolicy, StaticInvokeStringPersist};
    "static_invoke_tree" => static_invoke_tree_sm::{StaticInvokeTreePolicy, StaticInvokeTreePersist} @ Manual;
    "static_json_object" => static_json_object_sm::{StaticJsonObjectPolicy, StaticJsonObjectPersist};
    "static_json_object_union" => static_json_object_union_sm::{StaticJsonObjectUnionPolicy, StaticJsonObjectUnionPersist};
    "static_lease" => static_lease_sm::{StaticLeasePolicy, StaticLeasePersist} @ Manual + RecordingStaticLeaseActions => static_lease < static_lease_input;
    "static_lift" => static_lift_sm::{StaticLiftPolicy, StaticLiftPersist};
    "static_lift_list" => static_lift_list_sm::{StaticLiftListPolicy, StaticLiftListPersist};
    "static_lift_version" => static_lift_version_sm::{StaticLiftVersionPolicy, StaticLiftVersionPersist};
    "static_map" => static_map_sm::{StaticMapPolicy, StaticMapPersist};
    "static_map_composite_key" => static_map_composite_key_sm::{StaticMapCompositeKeyPolicy, StaticMapCompositeKeyPersist};
    "static_map_full" => static_map_full_sm::{StaticMapFullPolicy, StaticMapFullPersist};
    "static_map_key_order" => static_map_key_order_sm::{StaticMapKeyOrderPolicy, StaticMapKeyOrderPersist};
    "static_map_key_order_lent" => static_map_key_order_lent_sm::{StaticMapKeyOrderLentPolicy, StaticMapKeyOrderLentPersist};
    "static_map_list" => static_map_list_sm::{StaticMapListPolicy, StaticMapListPersist};
    "static_map_nested" => static_map_nested_sm::{StaticMapNestedPolicy, StaticMapNestedPersist};
    "static_map_order" => static_map_order_sm::{StaticMapOrderPolicy, StaticMapOrderPersist};
    "static_map_record" => static_map_record_sm::{StaticMapRecordPolicy, StaticMapRecordPersist};
    "static_map_record_list" => static_map_record_list_sm::{StaticMapRecordListPolicy, StaticMapRecordListPersist};
    "static_map_record_map" => static_map_record_map_sm::{StaticMapRecordMapPolicy, StaticMapRecordMapPersist};
    "static_map_returned" => static_map_returned_sm::{StaticMapReturnedPolicy, StaticMapReturnedPersist};
    "static_map_take" => static_map_take_sm::{StaticMapTakePolicy, StaticMapTakePersist};
    "static_code_bits" => static_code_bits_sm::{StaticCodeBitsPolicy, StaticCodeBitsPersist};
    "static_list" => static_list_sm::{StaticListPolicy, StaticListPersist};
    "static_list_assign" => static_list_assign_sm::{StaticListAssignPolicy, StaticListAssignPersist};
    "static_list_call" => static_list_call_sm::{StaticListCallPolicy, StaticListCallPersist};
    "static_list_index" => static_list_index_sm::{StaticListIndexPolicy, StaticListIndexPersist};
    "static_list_text" => static_list_text_sm::{StaticListTextPolicy, StaticListTextPersist};
    "static_open_frames" => static_open_frames_sm::{StaticOpenFramesPolicy, StaticOpenFramesPersist} % StaticOpenFramesOpen;
    "static_open_frames_wide" => static_open_frames_sm::{StaticOpenFramesPolicy, StaticOpenFramesPersist} % StaticOpenFramesOpen;
    "static_optional" => static_optional_sm::{StaticOptionalPolicy, StaticOptionalPersist};
    "static_optional_list_payload" => static_optional_list_payload_sm::{StaticOptionalListPayloadPolicy, StaticOptionalListPayloadPersist};
    "static_optional_record" => static_optional_record_sm::{StaticOptionalRecordPolicy, StaticOptionalRecordPersist};
    "static_optional_widened" => static_optional_widened_sm::{StaticOptionalWidenedPolicy, StaticOptionalWidenedPersist};
    "static_overflow" => static_overflow_sm::{StaticOverflowPolicy, StaticOverflowPersist};
    "static_payload" => static_payload_sm::{StaticPayloadPolicy, StaticPayloadPersist};
    "static_payload_bytes" => static_payload_bytes_sm::{StaticPayloadBytesPolicy, StaticPayloadBytesPersist};
    "static_payload_enum" => static_payload_enum_sm::{StaticPayloadEnumPolicy, StaticPayloadEnumPersist};
    "static_payload_enum_grown" => static_payload_enum_grown_sm::{StaticPayloadEnumGrownPolicy, StaticPayloadEnumGrownPersist};
    "static_payload_relay" => static_payload_relay_sm::{StaticPayloadRelayPolicy, StaticPayloadRelayPersist};
    "static_print" => static_print_sm::{StaticPrintPolicy, StaticPrintPersist};
    "static_real" => static_real_sm::{StaticRealPolicy, StaticRealPersist};
    "static_real32" => static_real32_sm::{StaticReal32Policy, StaticReal32Persist};
    "static_record" => static_record_sm::{StaticRecordPolicy, StaticRecordPersist};
    "static_record_bytes" => static_record_bytes_sm::{StaticRecordBytesPolicy, StaticRecordBytesPersist};
    "static_record_call" => static_record_call_sm::{StaticRecordCallPolicy, StaticRecordCallPersist};
    "static_record_enum" => static_record_enum_sm::{StaticRecordEnumPolicy, StaticRecordEnumPersist};
    "static_record_fields" => static_record_fields_sm::{StaticRecordFieldsPolicy, StaticRecordFieldsPersist};
    "static_record_list" => static_record_list_sm::{StaticRecordListPolicy, StaticRecordListPersist};
    "static_record_list_fields" => static_record_list_fields_sm::{StaticRecordListFieldsPolicy, StaticRecordListFieldsPersist};
    "static_whole_field" => static_whole_field_sm::{StaticWholeFieldPolicy, StaticWholeFieldPersist};
    "static_record_list_index" => static_record_list_index_sm::{StaticRecordListIndexPolicy, StaticRecordListIndexPersist};
    "static_record_list_rows" => static_record_list_rows_sm::{StaticRecordListRowsPolicy, StaticRecordListRowsPersist};
    "static_record_real" => static_record_real_sm::{StaticRecordRealPolicy, StaticRecordRealPersist};
    "static_record_real32" => static_record_real32_sm::{StaticRecordReal32Policy, StaticRecordReal32Persist};
    "static_record_string" => static_record_string_sm::{StaticRecordStringPolicy, StaticRecordStringPersist};
    "static_render" => static_render_sm::{StaticRenderPolicy, StaticRenderPersist};
    "static_schema_revision" => static_schema_revision_sm::{StaticSchemaRevisionPolicy, StaticSchemaRevisionPersist};
    "static_send_content" => static_send_content_sm::{StaticSendContentPolicy, StaticSendContentPersist};
    "static_send_delay" => static_send_delay_sm::{StaticSendDelayPolicy, StaticSendDelayPersist} @ Manual;
    "static_send_event" => static_send_event_sm::{StaticSendEventPolicy, StaticSendEventPersist};
    "static_send_idlocation" => static_send_idlocation_sm::{StaticSendIdlocationPolicy, StaticSendIdlocationPersist} @ Manual;
    "static_send_namelist" => static_send_namelist_sm::{StaticSendNamelistPolicy, StaticSendNamelistPersist};
    "static_send_params" => static_send_params_sm::{StaticSendParamsPolicy, StaticSendParamsPersist};
    "static_send_target" => static_send_target_sm::{StaticSendTargetPolicy, StaticSendTargetPersist};
    "static_send_type" => static_send_type_sm::{StaticSendTypePolicy, StaticSendTypePersist};
    "static_set" => static_set_sm::{StaticSetPolicy, StaticSetPersist};
    "static_state_algorithm" => static_state_algorithm_sm::{StaticStateAlgorithmPolicy, StaticStateAlgorithmPersist};
    "static_state_algorithm_enum" => static_state_algorithm_enum_sm::{StaticStateAlgorithmEnumPolicy, StaticStateAlgorithmEnumPersist};
    "static_state_algorithm_optional" => static_state_algorithm_optional_sm::{StaticStateAlgorithmOptionalPolicy, StaticStateAlgorithmOptionalPersist};
    "static_regexp" => static_regexp_sm::{StaticRegexpPolicy, StaticRegexpPersist};
    "static_string_capacity" => static_string_capacity_sm::{StaticStringCapacityPolicy, StaticStringCapacityPersist};
    "static_string_literal" => static_string_literal_sm::{StaticStringLiteralPolicy, StaticStringLiteralPersist};
    "static_text_record" => static_text_record_sm::{StaticTextRecordPolicy, StaticTextRecordPersist};
    "static_timers" => static_timers_sm::{StaticTimersPolicy, StaticTimersPersist} @ Manual;
    "static_timers_stop" => static_timers_sm::{StaticTimersPolicy, StaticTimersPersist} @ Manual;
    "static_union" => static_union_sm::{StaticUnionPolicy, StaticUnionPersist};
    "static_whole_payload" => static_whole_payload_sm::{StaticWholePayloadPolicy, StaticWholePayloadPersist};
    "static_wire_enum" => static_wire_enum_sm::{StaticWireEnumPolicy, StaticWireEnumPersist};
    "static_wire_wide" => static_wire_wide_sm::{StaticWireWidePolicy, StaticWireWidePersist};
    "static_wrapping_counter" => static_wrapping_counter_sm::{StaticWrappingCounterPolicy, StaticWrappingCounterPersist};
    "sync_client" => sync_client_sm::{SyncClientPolicy, SyncClientPersist};
    "todo_peer_alice" => todo_peer_sm::{TodoPeerPolicy, TodoPeerPersist};
    "todo_peer_bob" => todo_peer_sm::{TodoPeerPolicy, TodoPeerPersist};
    "todo_peer_carol" => todo_peer_sm::{TodoPeerPolicy, TodoPeerPersist};
}

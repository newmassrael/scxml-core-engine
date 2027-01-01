// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A machine served as a keyed pool of sessions (`sessions:`, SCE_MESH.md
//! section 14.4) by a host with no allocator and no session store: the C11
//! runtime, and the Rust one generated `--no-std` (docs/adr/0113, D7 as amended
//! on 2026-12-05).
//!
//! The host lends the pool its storage, a run of slots no longer than the
//! deployment's `max_live`, and hands it every input with the key it names; the
//! rule the pool keeps is written once per runtime (`sce_rust_runtime::keyed_pool`
//! and the C11 runtime's `sce/keyed_pool.h`), and both are held to
//! `tests/mesh/keyed_pool_bounded.json`. What the build writes for the machine is
//! its plan alone: where a key is read and how wide it may be, and the most
//! instances live at once, read from the resolution of `sessions:`
//! ([`super::topology::resolve_keyed_pool`]) a host core's peer table is written
//! from, so the two forms cannot read one deployment two ways.
//!
//! What that form cannot serve is refused by name
//! ([`CodegenError::BoundedKeyedPoolUnsupported`]) rather than left out of a pool
//! that would still build: a key read from a request's data, a journal the pool
//! keeps or follows, what the deployment promised to keep, an open machine, and every part
//! of the deployment that wires the machine to a Mesh transport.

use super::codegen::{host_template_env, MeshCodegenInputs};
use super::deploy::{CustomTcpTransportConfig, SessionKeySource};
use super::error::{BoundedPoolGap, CodegenError};
use super::topology::KeyedPool;
use crate::generator::{GeneratedOutput, Language};

/// Whether `language` keeps a machine's keyed pool in storage its host lends:
/// the C11 runtime, which has no Mesh core, and the Rust runtime when it is
/// generated `--no-std`, where the host core's pool and its session store are
/// not there. A Rust machine generated with `std` is served by the host core.
pub(crate) fn serves(language: Language, no_std: bool) -> bool {
    match language {
        Language::C11 => true,
        Language::Rust => no_std,
        Language::Cpp | Language::Kotlin | Language::Swift | Language::Go | Language::Python => {
            false
        }
    }
}

/// The template a backend's plan is written from, and the file it is written
/// to, named the way the backend names the machine's other generated files.
fn plan_template(language: Language, machine_name: &str) -> Option<(&'static str, String)> {
    match language {
        Language::C11 => Some((
            "mesh_router/c/keyed_pool.h.jinja2",
            format!("{machine_name}_keyed_pool.h"),
        )),
        Language::Rust => Some((
            "mesh_router/rust/keyed_pool.rs.jinja2",
            format!("{machine_name}_keyed_pool.rs"),
        )),
        Language::Cpp | Language::Kotlin | Language::Swift | Language::Go | Language::Python => {
            None
        }
    }
}

/// The part of the machine's deployment, beside its key, that wires it to a
/// Mesh transport, the first of them in the order the deployment states them;
/// `None` for a machine whose host hands it every input.
fn transport_of(inputs: &MeshCodegenInputs<'_>) -> Option<&'static str> {
    if !inputs.targets.is_empty() {
        Some("a binding to a peer")
    } else if inputs.server.is_some() {
        Some("a `server:` block")
    } else if !inputs.subscriptions.is_empty() {
        Some("a subscription")
    } else if inputs
        .custom_tcp_config
        .is_some_and(CustomTcpTransportConfig::hosts_server)
    {
        Some("a device `transports.custom_tcp.listen:` endpoint")
    } else if !inputs.partition_wire21_outbound.is_empty()
        || !inputs.partition_wire21_inbound.is_empty()
    {
        Some("`partitions:` routes between its partitions")
    } else if !inputs.scxml_remote_outbound_peers.is_empty()
        || !inputs.scxml_remote_inbound_peers.is_empty()
    {
        Some("a remote `<invoke type=\"scxml\">`")
    } else {
        None
    }
}

/// What of the machine's deployment, beside its key, a pool in storage its
/// host lends does not serve, the first of it; `None` when it serves all of it.
fn gap(inputs: &MeshCodegenInputs<'_>, pool: &KeyedPool) -> Option<BoundedPoolGap> {
    if inputs.journal || !pool.follows.is_empty() || pool.position_field.is_some() {
        return Some(BoundedPoolGap::Journal);
    }
    if inputs.durable {
        return Some(BoundedPoolGap::Durable);
    }
    if pool.tables_by_rows {
        return Some(BoundedPoolGap::Tables);
    }
    if let Some(open) = inputs.open_machine {
        return Some(BoundedPoolGap::OpenMachine {
            machine: open.to_string(),
        });
    }
    transport_of(inputs).map(|by| BoundedPoolGap::Transport { by })
}

/// The plan of the machine's pool for `language`, one of the backends
/// [`serves`] names, or the refusal of what of its deployment the pool does
/// not serve.
pub(crate) fn generate(
    inputs: MeshCodegenInputs<'_>,
    pool: &KeyedPool,
    language: Language,
) -> Result<GeneratedOutput, CodegenError> {
    let refuse = |part: BoundedPoolGap| CodegenError::BoundedKeyedPoolUnsupported {
        machine: inputs.deploy_machine_name.to_string(),
        backend: language.canonical_name().to_string(),
        part,
    };
    // The key is the host's to name with each input, or there is none; a key
    // read from a request's data needs the data wire such a host does not carry.
    let key = match &pool.key_from {
        SessionKeySource::Client => "client",
        SessionKeySource::One => "one",
        SessionKeySource::Field(field) => {
            return Err(refuse(BoundedPoolGap::KeyFromField {
                field: field.clone(),
            }))
        }
    };
    if let Some(part) = gap(&inputs, pool) {
        return Err(refuse(part));
    }
    let Some((template_name, file)) = plan_template(language, inputs.machine_name) else {
        return Err(CodegenError::UnsupportedLanguage(format!("{language:?}")));
    };
    let env = host_template_env(inputs.template_base, template_name, language)?;
    let code = env
        .get_template(template_name)
        .and_then(|template| {
            template.render(minijinja::context! {
                machine => inputs.deploy_machine_name,
                document => inputs.machine_name,
                source_location => inputs.source_location,
                key => key,
                max_key_bytes => pool.max_key_bytes,
                max_live => pool.max_live,
            })
        })
        .map_err(|e| CodegenError::TemplateRender(e.to_string()))?;
    Ok(GeneratedOutput {
        files: vec![(file, code)],
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::deploy::{DedupConfig, MembersConfig, OrderingTimings, ReceiptConfig};
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    /// What [`MeshCodegenInputs`] borrows for a machine `row` deployed alone,
    /// bound to no peer: the empty maps and lists, and the template tree.
    struct Deployment {
        wire21_outbound: BTreeMap<String, String>,
        wire21_inbound: Vec<String>,
        service_ids: BTreeMap<String, u16>,
        members: BTreeMap<String, MembersConfig>,
        store_pools: BTreeMap<String, KeyedPool>,
        values: crate::mesh::subscribable::Values,
        template_base: PathBuf,
    }

    impl Deployment {
        fn new() -> Self {
            Self {
                wire21_outbound: BTreeMap::new(),
                wire21_inbound: Vec::new(),
                service_ids: BTreeMap::new(),
                members: BTreeMap::new(),
                store_pools: BTreeMap::new(),
                values: crate::mesh::subscribable::Values::default(),
                template_base: crate::locate_template_base().expect("the template tree"),
            }
        }

        fn inputs<'a>(&'a self, pool: &'a KeyedPool, no_std: bool) -> MeshCodegenInputs<'a> {
            MeshCodegenInputs {
                machine_name: "row",
                deploy_machine_name: "row",
                device_name: Some("board"),
                targets: &[],
                server: None,
                zenoh_session: None,
                someip_config: None,
                custom_tcp_config: None,
                dds_config: None,
                subscriptions: &[],
                machine_ordering: OrderingTimings::default_const(),
                machine_dedup: DedupConfig::default_const(),
                machine_liveliness: None,
                machine_outbound_buffer: None,
                partition_self_name: None,
                partition_wire21_outbound: &self.wire21_outbound,
                partition_wire21_inbound: &self.wire21_inbound,
                scxml_remote_outbound_peers: &[],
                scxml_remote_inbound_peers: &[],
                someip_invoke_service_ids: &self.service_ids,
                someip_liveness_service_ids: &self.service_ids,
                someip_machine_liveness_service_ids: &self.service_ids,
                deployment_machines: 1,
                source_location: None,
                template_base: &self.template_base,
                sessions: Some(pool),
                durable: false,
                machine_receipt: ReceiptConfig::DEFAULT,
                open_machine: None,
                open: false,
                open_members: &self.members,
                store_pools: &self.store_pools,
                http_request: None,
                upload_bound: None,
                journal: false,
                no_std,
                values: &self.values,
                reads: &[],
            }
        }
    }

    /// The pool of `key_from` with the deployment's defaults for the rest.
    fn pool(key_from: SessionKeySource, max_key_bytes: u32) -> KeyedPool {
        KeyedPool {
            key_from,
            max_key_bytes,
            idle_ms: 30_000,
            max_live: 8,
            max_inbox: 64,
            commit_delay_us: 0,
            follows: Vec::new(),
            followed: Vec::new(),
            position_field: None,
            observes: None,
            tables_by_rows: false,
        }
    }

    /// The backends this module writes a plan for, as `generate_mesh` reaches
    /// them: C11, and Rust without `std`.
    const BOUNDED: [(Language, bool); 2] = [(Language::C11, false), (Language::Rust, true)];

    /// The one file a generation wrote, by its name and text.
    fn sole_file(output: GeneratedOutput) -> (String, String) {
        let mut files = output.files;
        assert_eq!(files.len(), 1, "one plan, and nothing else: {files:?}");
        files.remove(0)
    }

    /// A pool keyed by the name its host gives reaches the plan of each
    /// backend with the widest key a name holds and the deployment's
    /// `max_live`. Red when the plan reads the key, the bound or the limit from
    /// anywhere but the resolved pool, or names its file otherwise.
    #[test]
    fn a_pool_keyed_by_its_hosts_names_is_written_as_its_plan() {
        let deployment = Deployment::new();
        let client = pool(SessionKeySource::Client, 256);
        let (name, text) = sole_file(
            generate(deployment.inputs(&client, false), &client, Language::C11)
                .expect("C11 keeps the pool in lent storage"),
        );
        assert_eq!(name, "row_keyed_pool.h");
        for expected in [
            "#include <sce/keyed_pool.h>",
            "#define ROW_KEYED_POOL_KEY_BYTES 256u",
            "#define ROW_KEYED_POOL_MAX_LIVE 8u",
            "static inline sce_keyed_pool_plan_t row_keyed_pool_plan(void) {",
            "plan.key = SCE_KEYED_POOL_KEY_CLIENT;",
        ] {
            assert!(text.contains(expected), "missing `{expected}`:\n{text}");
        }

        let (name, text) = sole_file(
            generate(deployment.inputs(&client, true), &client, Language::Rust)
                .expect("Rust without std keeps the pool in lent storage"),
        );
        assert_eq!(name, "row_keyed_pool.rs");
        for expected in [
            "use sce_rust_runtime::keyed_pool::{PoolKey, PoolPlan, PoolSlot};",
            "pub const KEY_BYTES: usize = 256;",
            "key: PoolKey::Client,",
            "max_key_bytes: KEY_BYTES,",
            "max_live: 8,",
            "pub type Slot<I> = PoolSlot<I, KEY_BYTES>;",
        ] {
            assert!(text.contains(expected), "missing `{expected}`:\n{text}");
        }
    }

    /// A pool that keeps one instance (`key_from: none`) reads no key, and
    /// lends no byte for one. Red when the plan of either backend gives it a
    /// key or room for one.
    #[test]
    fn a_pool_that_keeps_one_instance_is_written_with_no_room_for_a_key() {
        let deployment = Deployment::new();
        let one = pool(SessionKeySource::One, 0);
        let (_, c) =
            sole_file(generate(deployment.inputs(&one, false), &one, Language::C11).expect("C11"));
        assert!(
            c.contains("#define ROW_KEYED_POOL_KEY_BYTES 0u")
                && c.contains("plan.key = SCE_KEYED_POOL_KEY_ONE;"),
            "{c}"
        );
        let (_, rust) =
            sole_file(generate(deployment.inputs(&one, true), &one, Language::Rust).expect("Rust"));
        assert!(
            rust.contains("pub const KEY_BYTES: usize = 0;") && rust.contains("key: PoolKey::One,"),
            "{rust}"
        );
    }

    /// What a pool in lent storage cannot serve is refused by what the author
    /// wrote, under the keyed pool's code, on each backend that keeps one. Red
    /// when a part of the deployment is left out of a plan that still builds,
    /// or is refused as another part.
    #[test]
    fn what_a_pool_in_lent_storage_cannot_serve_is_refused_by_name() {
        let mut deployment = Deployment::new();
        let field = pool(SessionKeySource::Field("room".to_string()), 16);
        let following = KeyedPool {
            follows: vec!["rooms".to_string()],
            ..pool(SessionKeySource::One, 0)
        };
        let client = pool(SessionKeySource::Client, 256);
        let refused = |result: Result<GeneratedOutput, CodegenError>| match result {
            Err(CodegenError::BoundedKeyedPoolUnsupported { machine, part, .. }) => {
                assert_eq!(machine, "row");
                part
            }
            Err(other) => panic!("refused as a part of the pool, got {other:?}"),
            Ok(output) => panic!(
                "refused as a part of the pool, and wrote {:?}",
                output
                    .files
                    .iter()
                    .map(|(name, _)| name)
                    .collect::<Vec<_>>()
            ),
        };
        for (language, no_std) in BOUNDED {
            assert_eq!(
                refused(generate(
                    deployment.inputs(&field, no_std),
                    &field,
                    language
                )),
                BoundedPoolGap::KeyFromField {
                    field: "room".to_string()
                },
                "{language:?}"
            );
            assert_eq!(
                refused(generate(
                    deployment.inputs(&following, no_std),
                    &following,
                    language
                )),
                BoundedPoolGap::Journal,
                "{language:?}"
            );
            let keeping = MeshCodegenInputs {
                journal: true,
                ..deployment.inputs(&client, no_std)
            };
            assert_eq!(
                refused(generate(keeping, &client, language)),
                BoundedPoolGap::Journal,
                "{language:?}"
            );
            let durable = MeshCodegenInputs {
                durable: true,
                ..deployment.inputs(&client, no_std)
            };
            assert_eq!(
                refused(generate(durable, &client, language)),
                BoundedPoolGap::Durable,
                "{language:?}"
            );
            let by_rows = KeyedPool {
                tables_by_rows: true,
                ..client.clone()
            };
            assert_eq!(
                refused(generate(
                    deployment.inputs(&by_rows, no_std),
                    &by_rows,
                    language
                )),
                BoundedPoolGap::Tables,
                "{language:?}"
            );
            let beside_open = MeshCodegenInputs {
                open_machine: Some("phone"),
                ..deployment.inputs(&client, no_std)
            };
            assert_eq!(
                refused(generate(beside_open, &client, language)),
                BoundedPoolGap::OpenMachine {
                    machine: "phone".to_string()
                },
                "{language:?}"
            );
        }
        deployment.wire21_inbound.push("left".to_string());
        for (language, no_std) in BOUNDED {
            assert_eq!(
                refused(generate(
                    deployment.inputs(&client, no_std),
                    &client,
                    language
                )),
                BoundedPoolGap::Transport {
                    by: "`partitions:` routes between its partitions"
                },
                "{language:?}"
            );
        }
    }

    /// `generate_mesh` takes the pool to this module for C11 and Rust without
    /// `std`, and leaves Rust with `std` to the host core's peer table and
    /// every other backend to its refusal. Red when the routing of
    /// `generate_mesh` drifts from [`serves`].
    #[test]
    fn generate_mesh_routes_a_pool_by_whether_its_host_lends_the_storage() {
        let deployment = Deployment::new();
        let client = pool(SessionKeySource::Client, 256);
        let written = |language: Language, no_std: bool| {
            crate::mesh::codegen::generate_mesh(deployment.inputs(&client, no_std), language).map(
                |output| {
                    output
                        .files
                        .into_iter()
                        .map(|(name, _)| name)
                        .collect::<Vec<_>>()
                },
            )
        };
        assert_eq!(
            written(Language::C11, false).expect("C11"),
            ["row_keyed_pool.h"]
        );
        assert_eq!(
            written(Language::Rust, true).expect("Rust without std"),
            ["row_keyed_pool.rs"]
        );
        assert_eq!(
            written(Language::Rust, false).expect("the Rust host core"),
            ["row_mesh_peers.rs"]
        );
        assert!(matches!(
            written(Language::Cpp, false),
            Err(CodegenError::KeyedPoolUnsupported { .. })
        ));
    }

    /// The backends that keep a pool in lent storage are the C11 runtime and
    /// the Rust one without `std`, and each has a plan template. Red when a
    /// backend is served here with no template to write its plan from, or a
    /// Rust machine with `std` is taken from the host core.
    #[test]
    fn a_backend_that_keeps_a_pool_in_lent_storage_has_a_plan_template() {
        for &language in Language::ALL {
            for no_std in [false, true] {
                if serves(language, no_std) {
                    let (template, _) = plan_template(language, "rooms")
                        .unwrap_or_else(|| panic!("{language:?} has no plan template"));
                    assert!(
                        crate::template_registry::EMBEDDED_TEMPLATES
                            .iter()
                            .any(|(embedded, _)| *embedded == template),
                        "{template} is not embedded"
                    );
                }
            }
        }
        assert!(serves(Language::C11, false));
        assert!(serves(Language::Rust, true));
        assert!(!serves(Language::Rust, false));
        assert!(!serves(Language::Cpp, true));
    }
}

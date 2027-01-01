// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// SCE Mesh deploy.yaml parser — topology, device-level shared transport
// config, per-target bindings, scheduler.
//
// Schema shape (SCE_MESH.md §mesh-14):
//   topology.<device>.transports.<transport>   — device-shared session config
//   topology.<device>.machines.<name>.bindings — per-target binding config
//
// Device-shared transports (e.g. zenoh_keyexpr opens one Session per device, shared
// by all machines on that device) declare their session-level config under
// `transports:`. Per-target keys (e.g. zenoh_keyexpr `key:`, someip `service_id:`)
// stay on individual bindings. This mirrors the runtime semantics: there
// is exactly one session per device and many bindings per session.
//
// Per-target binding extras use `serde(flatten)` so transport-native
// settings pass through to Jinja2 templates without the parser needing
// to know every key.

use crate::forge::model::LinkClass;
pub use crate::inline_child::SYNTH_INVOKE_INFIX;
use crate::mesh::error::{
    DeployError, JournalDeclaration, LinkEndpointsWritten, OneWayBinding,
    PartitionTransportBindingFailure, RxBusyPollFault, WorkerThreadsFault,
};
use crate::mesh::target::TargetId;
use crate::mesh::transport::ServerDeadlineNotice;
pub use crate::platform_class::{
    ExecutionContext, OsKind, PlatformClass, QueuePlacement, SidePlacement,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// What a deployment says of one codec (docs/adr/0077 §7).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CodecDeployConfig {
    /// How many bytes or entries each field's storing forms hold, by field id.
    #[serde(default)]
    pub capacity: BTreeMap<String, u32>,
}

/// Top-level deploy.yaml structure.
///
/// `deny_unknown_fields` catches typos at parse time — e.g. `topolgy:`
/// instead of `topology:` would otherwise be silently ignored.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeployConfig {
    /// Schema version. The compiler rejects unknown versions to prevent
    /// silent misinterpretation when the schema evolves.
    pub version: Option<String>,
    /// Device → `DeviceConfig` map. A deployment of codecs alone has none.
    #[serde(default)]
    pub topology: HashMap<String, DeviceConfig>,
    /// Reserved `discovery:` top-level key. Parsed as opaque `Value` so
    /// the parse-time validator can surface a spec-linked diagnostic
    /// instead of the generic `deny_unknown_fields` error. SCE Mesh §mesh-3.3
    /// is the invariant: transport-native routing is the source of truth
    /// for peer availability; SCE does not maintain a peer table, and
    /// the §mesh-13 rejected list — which rejects SCE-maintained peer tables
    /// and a `discovery.mode: static | dynamic` deploy switch — holds
    /// unconditionally. For per-binding runtime target
    /// selection use value-field placeholders (§mesh-14.4); for
    /// transport-level peer discovery configure external OEM config
    /// (zenoh.json5 scouting, vsomeip.json service-discovery).
    pub discovery: Option<serde_yaml_ng::Value>,
    /// Aggressive-distribution partition declarations (SCE_MESH.md §mesh-14
    /// "Partition resolution rules" + §mesh-16). A machine whose name does
    /// not appear in any partition's `contains:` runs monolithically on
    /// its device — the absence of a `partitions:` block is the normal
    /// single-process case. Absent ⇒ `None`; present ⇒ `Some(map)` with
    /// per-partition validation applied by [`parse_deploy_str`].
    ///
    /// The map type is [`PartitionMap`] rather than a raw `BTreeMap`
    /// because `serde_yaml_ng`'s typed map parse silently dedupes
    /// duplicate YAML keys (last-wins). `PartitionMap` installs a
    /// custom [`serde::Deserialize`] that rejects redeclarations via a
    /// sentinel-tagged error message — parse_deploy_str intercepts the
    /// sentinel and surfaces it as
    /// [`DeployError::PartitionDuplicateName`] (§mesh-14 rule 6).
    #[serde(default)]
    pub partitions: Option<PartitionMap>,
    /// SCE_MESH.md §mesh-16.3 — strict vs permissive distributability
    /// mode. `strict` fails the build on any R1/R2 violation;
    /// `permissive` (the absent-value default) auto-merges offending
    /// regions per §mesh-16.4 and records a [`crate::mesh::distributability::MergeNotice`].
    /// The knob is meaningful only when `partitions:` is present; an
    /// absent key means "permissive".
    #[serde(default)]
    pub distributability: Option<DistributabilityMode>,
    /// SCE Protocol-Synthesis RFC §synth-5-I — target-plugin path
    /// pointer for `<sce:extern>` whitelist extension: a path-pointed
    /// YAML file (loaded via
    /// [`crate::forge::target_plugin::parse_target_plugin_yaml`]),
    /// single plugin per deploy. Plugin entries
    /// extend the §synth-5-I baseline registry; baseline-shadowing
    /// surfaces as `extern/target-plugin-symbol-conflict` at plugin
    /// load time.
    ///
    /// Absent ⇒ baseline-only registry (the deploy-unaware default).
    /// Consumer-gated plugin-extension axes ride through the same
    /// field's reserved keys (`linker_flavor`,
    /// `fuzz_coverage_transport`); the plugin file itself accepts
    /// these forward-compat slots so today's sce-build can load a
    /// plugin authored for a later extension without a schema bump.
    #[serde(default)]
    pub extern_symbols: Option<ExternSymbolsConfig>,

    /// Variant-default overlay — consumer-shaped default
    /// arm choice for `<sce:variant>` peek-byte dispatch.
    ///
    /// SCE-side SCXMLs declare wire-spec invariants only — the bit
    /// positions and MID values of each codec's header are wire facts
    /// shared by every consumer. But the *choice* of which arm a
    /// freshly-constructed `Default::default()` instance dispatches to
    /// is a per-consumer convention: a zenoh client may default a
    /// request to query (0x03), a zenoh router may default to push
    /// (0x1d), and neither choice contradicts the wire spec.
    ///
    /// `variant_defaults` carries this per-codec convention out of the
    /// SCXML and into the deploy overlay. Map keys are codec names
    /// (matching the SCXML root `name="..."`); values are the chosen
    /// arm's discriminator value (matching a declared `<sce:arm
    /// value="X"/>`).
    ///
    /// Resolution order at codegen time:
    ///   1. If `variant_defaults` names this codec, that arm wins.
    ///   2. Otherwise the SCXML's `<sce:arm default="true"/>` marker
    ///      wins (Atomic α-γ legacy path — unchanged).
    ///   3. Otherwise `codec/variant-no-default-arm` fires.
    ///
    /// Codec names listed here that do not exist in the doc set fire
    /// `codec/variant-default-overlay-codec-not-found` at deploy
    /// validation time. Absent ⇒ legacy path only, all existing
    /// fixtures and consumers compile unchanged.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub variant_defaults: BTreeMap<String, u64>,

    /// `codecs:` block (docs/adr/0077 §7): what this deployment's storing
    /// forms hold of each codec's fields. A codec's bound is its protocol's and
    /// stays in its document; a capacity is this deployment's. Absent ⇒ every
    /// field at its bound.
    #[serde(default)]
    pub codecs: BTreeMap<String, CodecDeployConfig>,

    /// `codec_storage:` (docs/adr/0077 §7): which kind of node this
    /// deployment's storing forms run on, and so what they hold a field in.
    /// Absent ⇒ `inline`.
    #[serde(default)]
    pub codec_storage: crate::forge::deployment::NodeStorage,

    /// `streams:` (docs/adr/0114, D6): the observed streams of the deployment,
    /// by name, each another system's facts and the event schemas they are
    /// records of. No session appends to one: the application's adapter gives
    /// the store each entry with the id the other system gave it, and a
    /// machine takes the entries in by naming the stream in `follows:`. A
    /// stream and a machine of one deployment have different names (D4).
    /// Checked by [`validate_journal`]. Absent ⇒ none.
    #[serde(default)]
    pub streams: BTreeMap<String, StreamConfig>,

    /// `build:` block — facts about the build environment that SCE
    /// records but does not act on.
    ///
    /// Absent ⇒ nothing declared, which is the normal case: every key
    /// under it is optional and descriptive.
    #[serde(default)]
    pub build: Option<BuildConfig>,

    /// `reaction_budget_ticks:` (docs/adr/0169, D2 item 5): the most ticks one
    /// macrostep of any machine this deployment places may cost, the deadline
    /// of a reaction under the synchronous hypothesis. A machine whose
    /// macrostep's cost passes it is refused where it is generated
    /// (`obligation/cost-over-budget`, at `generate`), beside the budget its
    /// own document declares. A positive number; absent, only the document's
    /// budget holds.
    #[serde(default)]
    pub reaction_budget_ticks: Option<std::num::NonZeroU64>,

    /// `languages:` (docs/adr/0158, D5): the languages the application shows its
    /// messages in. Every message set a catalog of the build is of has a text of
    /// each case in each of them, inherited along CLDR's parent locales or its
    /// own. Checked by [`validate_languages`], and against the catalogs where the
    /// set is compiled. Absent, the catalogs are held to each other alone.
    #[serde(default)]
    pub languages: Option<LanguagesConfig>,

    /// The path this deployment was read from, as its reader was given it:
    /// the `location.file` of every refusal of a fact this deployment states
    /// (SCE_ERROR_CONTRACT.md §2.2). Not a key of the file; set by
    /// [`parse_deploy`] and by a caller that reads the text itself, and
    /// `None` for a text parsed with no path ([`Self::label`]).
    #[serde(skip)]
    pub source: Option<String>,

    /// The text this deployment was read from, set by [`parse_deploy_str`]:
    /// a refusal of a fact it states is placed at the row and column of the
    /// key it names by reading this text again, with marks
    /// ([`Self::mark_of`], docs/adr/0106 #76). Not a key of the file; `None`
    /// for a deployment built in code.
    #[serde(skip)]
    pub text: Option<std::sync::Arc<str>>,
}

/// `languages:` of a deployment (docs/adr/0158, D5).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LanguagesConfig {
    /// The languages a person may be shown, each a language identifier in its
    /// canonical form.
    pub supported: Vec<String>,
    /// The one of them a person is shown whose own languages are none of them.
    pub default: String,
}

/// The name a deployment given as text, with no path, is labelled by: the
/// file's conventional name, the only one it has.
pub const DEPLOY_FILE_NAME: &str = "deploy.yaml";

/// `build:` block in deploy.yaml. Today carries one key.
///
/// The block exists as its own type rather than as a flat
/// `static_analyzer:` at the top level because what it describes is the
/// *build*, not the topology — and the spec's other build-environment
/// axes (compiler, defensive-layer opt-out) land beside it rather than
/// beside `topology:`.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildConfig {
    /// SCE Protocol-Synthesis RFC, synth-5-E — which commercial
    /// analyzer this deployment relies on for the ownership contract.
    ///
    /// Descriptive, never load-bearing. The spec is explicit: SCE
    /// records the declaration so deploy review can confirm CI runs
    /// that analyzer, and "does not verify or gate on the claim". No
    /// emission changes with this key, and no build fails for its
    /// absence.
    ///
    /// The one configuration the spec calls unenforced — defensive layer
    /// off with no analyzer declared — is reachable only by passing
    /// `-DSCE_DEFENSIVE_OWNERSHIP=0` downstream, which SCE cannot
    /// observe. Declaring an analyzer here is therefore the author's
    /// statement of intent, and SCE's job is to carry it somewhere a
    /// reviewer can read it rather than to adjudicate it.
    #[serde(default)]
    pub static_analyzer: Option<StaticAnalyzer>,
}

/// The commercial analyzers SCE's analyzer layer speaks to.
///
/// Closed rather than a free string, and the closure is the spec's, not
/// a convenience: synth-5-E rules out Polyspace (its in-source comments
/// justify findings rather than describe function behaviour — that is
/// `-code-behavior-specifications`, a separate XML file) and rules out
/// Clang-Tidy (the typestate macros expand to nothing on a C build, so
/// it cannot report the violations it would be mandated for). A free
/// string would let a deployment declare either and read as covered.
///
/// The two variants here are exactly the two forms
/// [`crate::forge::ownership_contract::OwnershipContract::rendered_lines`]
/// emits — `pc_lint_annotation` and `coverity_annotations`. That
/// correspondence is held by a test rather than derived, because the
/// renderers are methods rather than an enumerable registry; adding a
/// third renderer without a variant here fails it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum StaticAnalyzer {
    /// PC-lint Plus, which reads the `-sem(...)` semantics.
    PcLintPlus,
    /// Coverity, which reads the `coverity[...]` model primitives.
    Coverity,
}

impl StaticAnalyzer {
    /// The spelling authored in deploy.yaml.
    ///
    /// Also what the `sce-codegen generate` manifest echoes, so the
    /// value a reviewer reads out of the manifest is the value the
    /// author wrote — round-tripping through this one function rather
    /// than through a second table that could disagree.
    pub fn as_str(self) -> &'static str {
        match self {
            StaticAnalyzer::PcLintPlus => "pc-lint-plus",
            StaticAnalyzer::Coverity => "coverity",
        }
    }
}

/// `extern_symbols:` block in deploy.yaml. Today carries one field.
/// `ordering_default` (§synth-5-I) is absent because the per-symbol
/// `ordering` it would default is already required at every declaration
/// site — a default has nothing to fill in until that requirement is
/// relaxed.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternSymbolsConfig {
    /// Path (deploy-relative or absolute) to the target plugin YAML
    /// file extending the §synth-5-I whitelist. §synth-5-I
    /// verbatim: `extern_symbols.target_plugin: <path>`.
    pub target_plugin: Option<PathBuf>,
}

/// SCE_MESH.md §mesh-16.3 strict/permissive toggle. Default is
/// [`DistributabilityMode::Permissive`] so authors who author a
/// partition plan that happens to violate R1/R2 still get a
/// minimum-merge build rather than a hard failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub enum DistributabilityMode {
    Strict,
    #[default]
    Permissive,
}

// SCE_MESH.md §mesh-14 rules 6-10 — partitions schema.
//
// The typed parse of a YAML mapping into `BTreeMap<String, T>` silently
// drops duplicate keys (last-wins). Rule 6 (partition names globally
// unique) therefore needs a dedicated detector; the other rules operate
// on the parsed [`PartitionDecl`] graph and live in their own
// validators below.

/// Sentinel token embedded in the custom serde error when
/// [`PartitionMap::deserialize`] observes a redeclaration. The token is
/// chosen to be unlikely to appear in authored text yet still visible
/// in the wrapped YAML error string, so [`parse_deploy_str`] can
/// promote the generic parse failure into the structured
/// [`DeployError::PartitionDuplicateName`] diagnostic.
const PARTITION_DUP_SENTINEL: &str = "__sce_partition_duplicate_name__";

/// Deserializer-backed `partitions:` map. Wraps a [`BTreeMap`] so
/// downstream validators can walk the entries in a deterministic order
/// (BTree ordering matches the source-free expectation of
/// CI-reproducible diagnostics).
#[derive(Debug, Clone, Default)]
pub struct PartitionMap(BTreeMap<String, PartitionDecl>);

impl PartitionMap {
    /// Iterate partitions in BTreeMap (lexicographic) order.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &PartitionDecl)> {
        self.0.iter()
    }

    /// Lookup a partition by name.
    pub fn get(&self, name: &str) -> Option<&PartitionDecl> {
        self.0.get(name)
    }

    /// True iff there are no partitions declared.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Partition count.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Construct a [`PartitionMap`] from an already-validated
    /// [`BTreeMap`]. Internal use only — the public deserialization
    /// path goes through the custom
    /// [`PartitionMap::deserialize`] visitor, which enforces rule-6
    /// uniqueness. Callers that build a map from post-merge state
    /// (§mesh-16.4 resolver) have already walked the original
    /// [`PartitionMap`] and therefore carry the rule-6 guarantee by
    /// construction; they merely rearrange entries.
    pub(crate) fn from_map(map: BTreeMap<String, PartitionDecl>) -> Self {
        PartitionMap(map)
    }
}

impl<'de> serde::Deserialize<'de> for PartitionMap {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct MapVisitor;
        impl<'de> serde::de::Visitor<'de> for MapVisitor {
            type Value = PartitionMap;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a mapping of partition name to PartitionDecl")
            }
            fn visit_map<A>(self, mut map: A) -> Result<PartitionMap, A::Error>
            where
                A: serde::de::MapAccess<'de>,
            {
                let mut out: BTreeMap<String, PartitionDecl> = BTreeMap::new();
                while let Some(key) = map.next_key::<String>()? {
                    let value: PartitionDecl = map.next_value()?;
                    if out.insert(key.clone(), value).is_some() {
                        // Encode the collision as a serde custom error
                        // whose message embeds both the sentinel and the
                        // offending key. `parse_deploy_str` scans the
                        // wrapped YAML error for the sentinel and
                        // recovers the key verbatim.
                        return Err(<A::Error as serde::de::Error>::custom(format!(
                            "{PARTITION_DUP_SENTINEL}{key}"
                        )));
                    }
                }
                Ok(PartitionMap(out))
            }
        }
        deserializer.deserialize_map(MapVisitor)
    }
}

/// One partition entry under `partitions:`. A partition is the unit of
/// single-process execution for a machine's parallel regions and/or
/// invokes (SCE_MESH.md §mesh-14).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartitionDecl {
    /// Host device. Omitted ⇒ defaults to the first device declared in
    /// `topology:` at runtime resolution time (rule 7 still constrains
    /// the partition to one device).
    #[serde(default)]
    pub device: Option<String>,
    /// Machines whose pieces this partition hosts. Rule 9 requires
    /// every `contains:` entry to reference a machine in this list.
    pub machines: Vec<String>,
    /// Orthogonal units this partition runs.
    pub contains: PartitionContains,
    /// Transport used for inter-partition traffic within the same
    /// machine. Defaults handled at codegen time per SCE_MESH.md §mesh-14
    /// rule 4 (shm for single-device, custom_tcp otherwise).
    #[serde(default)]
    pub transport_binding: Option<String>,
    /// Per-partition parallel-final barrier timeout (SCE_MESH.md
    /// §mesh-16.5). `None` means "use the W3C normative default"
    /// (infinity). Only meaningful on partitions hosting the root of
    /// a `<parallel>`.
    #[serde(default)]
    pub barrier_timeout_ms: Option<u32>,
    /// Distributed `<parallel>`s this partition claims as the root
    /// (SCE_MESH.md §mesh-14 rule 12). Each entry names a
    /// `<parallel>` in one of the partition's listed machines; the
    /// rule-12 cross-reference validator (see
    /// [`crate::mesh::partitions::validate_parallel_root_designation`])
    /// enforces per-`<parallel>` uniqueness of claimants, rule-9 shape
    /// on `machine:`, and co-hosting of at least one region of the
    /// claimed parallel. A `<parallel>` whose regions live entirely in
    /// a single partition has that partition as implicit root; the
    /// field may be omitted in that case. Absent ⇒ `None` (no claims);
    /// empty list ⇒ `Some(vec![])` (treated identically to absent, but
    /// the authors can keep the key visible in source-controlled
    /// deploys if they prefer the explicit marker).
    #[serde(default)]
    pub hosts_parallel_roots: Option<Vec<HostsParallelRoot>>,
    /// Author-pinned vsomeip `service_t` for this partition's §mesh-16.4
    /// region-partition liveness service (RFC F.X-3 D3). Optional —
    /// when `None`, the F.X-3 assigner
    /// ([`crate::mesh::transport::someip::assign_liveness_service_ids`])
    /// auto-assigns the lowest unreserved slot in lex order from
    /// [`SCXML_LIVENESS_SERVICE_BASE`](crate::mesh::transport::someip::SCXML_LIVENESS_SERVICE_BASE)
    /// (`crate::mesh::transport::someip::SCXML_LIVENESS_SERVICE_BASE`).
    /// Pinned values are validated to fall inside the F.X-3 sub-range
    /// `[0x8180, 0x81FF]` and to be unique across partitions; pin-vs-auto
    /// collision is impossible by construction (counter skips reserved
    /// slots).
    ///
    /// Use case: pin the IDs of long-lived partitions whose Wireshark
    /// captures or cross-team contracts depend on a stable service ID.
    /// New auto-assigned partitions will not shift pinned ones.
    ///
    /// Lives on the partition (not the machine) because the participant
    /// key `<machine>__P__<partition>` is partition-grained — two
    /// partitions of the same machine need distinct service IDs.
    #[serde(default, deserialize_with = "deserialize_someip_liveness_service_id")]
    pub someip_liveness_service_id: Option<u16>,
}

/// Custom deserializer for [`PartitionDecl::someip_liveness_service_id`].
/// Parallel to [`deserialize_someip_service_id`] for §mesh-16.4 region-liveness
/// pins (RFC F.X-3). Accepts both YAML integer literals and quoted hex
/// strings; bare hex strings without `0x` prefix are rejected.
fn deserialize_someip_liveness_service_id<'de, D>(deserializer: D) -> Result<Option<u16>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum HexOrInt {
        Int(u16),
        Hex(String),
    }

    let opt = Option::<HexOrInt>::deserialize(deserializer)?;
    match opt {
        None => Ok(None),
        Some(HexOrInt::Int(n)) => Ok(Some(n)),
        Some(HexOrInt::Hex(s)) => {
            let trimmed = if let Some(rest) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"))
            {
                rest
            } else {
                return Err(serde::de::Error::custom(format!(
                    "someip_liveness_service_id: hex string '{s}' must start with `0x` \
                     (e.g. `\"0x8185\"`); raw decimal integers are also accepted \
                     (e.g. `33157`) but bare hex strings without the prefix are \
                     rejected to avoid `0x8185` vs `8185` confusion"
                )));
            };
            u16::from_str_radix(trimmed, 16).map(Some).map_err(|e| {
                serde::de::Error::custom(format!(
                    "someip_liveness_service_id: cannot parse hex literal '{s}' as u16: {e} \
                     (expected `0x8180`-style hex inside [0x0000, 0xFFFF])"
                ))
            })
        }
    }
}

/// One entry under `partitions.<name>.hosts_parallel_roots:` — a
/// `(machine, parallel)` pair naming the `<parallel>` this partition
/// claims as the root (SCE_MESH.md §mesh-14 rule 12). `parallel` is the
/// `<parallel>` element's `id` attribute as authored in the SCXML
/// document for `machine`.
#[derive(Debug, Clone, Deserialize, Eq, PartialEq, Hash)]
#[serde(deny_unknown_fields)]
pub struct HostsParallelRoot {
    /// SCXML machine name (deploy.yaml `machines.<name>` key). Must be
    /// one of the partition's `machines:` entries — rule 9 shape
    /// enforced by [`crate::mesh::partitions::validate_parallel_root_designation`].
    pub machine: String,
    /// `<parallel id>` in the named machine's SCXML document.
    pub parallel: String,
}

/// Orthogonal units assigned to a partition — parallel regions and
/// invokes, both of which are distribution axes per §mesh-16.3 + §mesh-14.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartitionContains {
    /// Child `<state>` IDs directly under a `<parallel>`.
    #[serde(default)]
    pub parallel_regions: Vec<PartitionUnitRef>,
    /// `<invoke>` IDs (including synthesized `__sce_synth_invoke__*`
    /// machines from §mesh-9.6.6).
    #[serde(default)]
    pub invokes: Vec<PartitionInvokeRef>,
}

/// A parallel-region unit reference — the (machine, region) pair is
/// the §mesh-14 rule 8 uniqueness key.
#[derive(Debug, Clone, Deserialize, Eq, PartialEq, Hash)]
#[serde(deny_unknown_fields)]
pub struct PartitionUnitRef {
    /// SCXML machine name (deploy.yaml `machines.<name>` key).
    pub machine: String,
    /// `<state id>` of the region (direct child of `<parallel>`).
    pub region: String,
}

/// An invoke unit reference — the (machine, invoke) pair is the §mesh-14
/// rule 8 uniqueness key.
#[derive(Debug, Clone, Deserialize, Eq, PartialEq, Hash)]
#[serde(deny_unknown_fields)]
pub struct PartitionInvokeRef {
    /// SCXML machine name hosting the invoke site.
    pub machine: String,
    /// `<invoke id>` of the invoke. May be a synthesized
    /// `<parent>__sce_synth_invoke__<id>` identifier per §mesh-9.6.6.
    pub invoke: String,
}

/// What a target has for read-modify-write atomics: the value of
/// `platform.atomic_rmw_width` (SCE Protocol-Synthesis RFC §synth-5-P). A closed
/// set of three, read from a YAML integer, so a width the RFC has no queue for
/// (16, 128) is refused where the deploy is read and not guessed at later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtomicRmwWidth {
    /// No read-modify-write atomic at all.
    None,
    /// Up to 32 bits.
    Bits32,
    /// Up to 64 bits.
    Bits64,
}

impl AtomicRmwWidth {
    /// The number of bits, as the deploy writes it.
    pub fn bits(self) -> u32 {
        match self {
            AtomicRmwWidth::None => 0,
            AtomicRmwWidth::Bits32 => 32,
            AtomicRmwWidth::Bits64 => 64,
        }
    }
}

impl<'de> Deserialize<'de> for AtomicRmwWidth {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match u32::deserialize(deserializer)? {
            0 => Ok(AtomicRmwWidth::None),
            32 => Ok(AtomicRmwWidth::Bits32),
            64 => Ok(AtomicRmwWidth::Bits64),
            other => Err(serde::de::Error::custom(format!(
                "platform.atomic_rmw_width must be 0, 32 or 64, not {other}"
            ))),
        }
    }
}

/// Per-machine platform descriptor (SCE Mesh §mesh-14, SCE Protocol-Synthesis RFC
/// §synth-5-K). Captures the target's class/OS plus cache and core-count
/// invariants the codegen-matrix walker (RFC §synth-5-J-4 / §synth-5-J-5) and the
/// §synth-5-E cache-policy validator consume.
///
/// Field-specific numeric checks are not enforced here at schema time —
/// each lands alongside its codegen consumer per the RFC §synth-7
/// sequence. Both of the ones this struct used to name have since
/// landed with the §synth-5-E cache validator that reads them:
/// `dcache_line_size` power-of-2 as
/// `mem/dcache-line-size-not-power-of-two`, and
/// `has_speculative_prefetch` REQUIRED as
/// `pool/speculative-prefetch-flag-missing`. The single invariant
/// validated at parse time is `class` ↔ `os` consistency
/// (`validate_platform_class_os_consistency`), which is intrinsic to
/// the schema rather than a downstream codegen rule.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlatformConfig {
    /// Target class. Required when the section is present.
    pub class: PlatformClass,
    /// Target OS. Required when the section is present.
    pub os: OsKind,
    /// `true` when the target core has a data cache. Drives §synth-5-E
    /// cache-maintenance emission (cache invalidate before DMA-RX,
    /// flush after DMA-TX). Optional at parse time; consumer-specific
    /// follow-up rules (e.g. `has_speculative_prefetch` REQUIRED when
    /// `has_dcache=true` on M7+ class cores) land with the codegen
    /// consumer per RFC §synth-5-K.
    #[serde(default)]
    pub has_dcache: Option<bool>,
    /// Cache-line granularity in bytes (e.g. 32, 64). Consumed by
    /// §synth-5-E cache-maintenance emission. Optional at parse time.
    #[serde(default)]
    pub dcache_line_size: Option<u32>,
    /// `true` for cores with speculative load / hardware prefetcher
    /// (Cortex-M7, M85, A-class). Drives §synth-5-E pre-DMA-RX invalidate
    /// emission. Optional at parse time.
    #[serde(default)]
    pub has_speculative_prefetch: Option<bool>,
    /// Number of cores; enables cross-core ordering checks in later
    /// phases. Optional at parse time.
    #[serde(default)]
    pub core_count: Option<u32>,
    /// The bytes of stack the threads that run the machine are given
    /// (docs/adr/0086, section 16.11): the payload of an event a Rust machine
    /// carries, which a frame always holds whole, may reserve no more in place,
    /// or the generator refuses the machine
    /// (`codegen/inline-value-over-stack-budget`), and a machine that reserves
    /// more as a value is written with no constructor that returns it by value.
    /// Optional; with none the
    /// budget is 2 MiB, the least stack a hosted Rust program gives a thread it
    /// starts by default (a spawned `std::thread`, a tokio worker); a platform
    /// whose threads have more states it. What a C++ machine holds on one stack at
    /// once is held to it too, and with none to 512 KiB
    /// ([`crate::forge::stack_sum`]; section 16.12). Zero is refused where the
    /// deploy is read.
    #[serde(default)]
    pub stack_budget: Option<std::num::NonZeroU64>,
    /// Width in bits of the widest read-modify-write atomic the target has
    /// (SCE Protocol-Synthesis RFC §synth-5-P, Backends and Counter width): 64,
    /// 32, or 0 for a target with none at all (ARMv6-M, for instance). It
    /// decides which queue a C11 backend lowers a `sce:kind="queue"` document
    /// to: a 64-bit one gets the SCQ ring over 64-bit entries, a 32-bit one the
    /// same over 32-bit entries (whose wrap bound is 2^30 operations, so the
    /// deploy must state `queues.<q>.min_wrap_ops`), and 0 gets the ring under
    /// an interrupt-masked critical section, which gives `blocking` and is
    /// supported only with `core_count` 1. Optional at parse time; an SCQ row on
    /// the C11 backend requires it or a device `target` triple the generator
    /// knows (`queue/atomic-width-unstated`), because the `sce_atomic_*` symbols
    /// it is built on are implemented by the platform where the generator
    /// cannot see them. A known triple is the hardware's width, and a stated one
    /// it contradicts is refused (`queue/atomic-width-contradicts-target`): on
    /// Rust, whose atomics are the hardware's, any other width; on C11, whose
    /// platform may offer fewer, a wider one.
    #[serde(default)]
    pub atomic_rmw_width: Option<AtomicRmwWidth>,
    /// Core clock frequency in MHz (SCE Protocol-Synthesis RFC §synth-5-K).
    /// Drives the stage-copy WCET formula (`expected_p99_bytes ×
    /// memcpy_cycles_per_byte / clock_freq_mhz`) gated by
    /// `reassembly/stage-copy-wcet-exceeds-slot-budget` (RFC §synth-5-M,
    /// §synth-5-M reassembly consumer) and the §synth-5-B aggregate WCET
    /// roll-up. Optional at parse time; the reassembly cross-doc
    /// validators require it when a reassembly-variant buffer pool is
    /// bound to a link on this machine.
    #[serde(default)]
    pub clock_freq_mhz: Option<u32>,
    /// Per-target memcpy cost in cycles-per-byte (SCE Protocol-Synthesis RFC
    /// §synth-5-K). Architecture defaults per spec:
    /// M0/M0+ = 4.0, M3/M4 = 2.0, M7 = 1.0, A-class = 0.5. Used by the
    /// §synth-5-M `reassembly/stage-copy-wcet-exceeds-slot-budget` consumer
    /// alongside `clock_freq_mhz`. Optional at parse time;
    /// consumer-side validators raise when missing AND a
    /// reassembly-variant pool is bound.
    #[serde(default)]
    pub memcpy_cycles_per_byte: Option<f32>,
    /// Per-byte VLE decode cost (SCE Protocol-Synthesis RFC §synth-5-K).
    /// Architecture defaults per spec: M0/M0+ = 12.0, M3/M4 = 8.0,
    /// M7 = 6.0, A-class = 3.0. REQUIRED at the §synth-5-B aggregate WCET
    /// consumer when any codec on the deploy contains a `vle_*` field
    /// AND `scheduler.kind=cooperative`. Optional at parse time
    /// (presence enforced by §synth-5-B consumer when load-bearing).
    #[serde(default)]
    pub vle_decode_cycles_per_byte: Option<f32>,
    /// Fixed cost per TLV chain entry in microseconds (SCE Protocol-Synthesis
    /// RFC §synth-5-K). id-byte + length VLE + dispatch.
    /// Architecture defaults per spec: M0/M0+ = 1.5, M3/M4 = 0.8,
    /// M7 = 0.5, A-class = 0.2. REQUIRED at §synth-5-B aggregate WCET when
    /// any codec on the deploy contains a `tlv-chain` AND
    /// `scheduler.kind=cooperative`. Optional at parse time.
    #[serde(default)]
    pub tlv_chain_per_entry_overhead_us: Option<f32>,
    /// SCE Protocol-Synthesis RFC §synth-5-O — escalation flag for the
    /// `traceability/symbol-name-exceeds-c-identifier-limit`
    /// diagnostic. Default `None` = warn-only (the sourcemap still
    /// emits, the long identifier still ships to downstream compilers
    /// that allow >31 chars). `Some(true)` = hard-error: codegen
    /// refuses to write any artifact when any mangled symbol exceeds
    /// the C99 §5.2.4.1 external-identifier limit. Authors needing
    /// strict ANSI-C portability set this; targets with relaxed
    /// linkers (modern GCC/Clang/MSVC all allow much longer) leave
    /// the default.
    #[serde(default)]
    pub strict_c99_identifiers: Option<bool>,
    /// SCE Protocol-Synthesis RFC §5.2 — search root for `<sce:driver
    /// href="..."/>` resolution. When set, `href` values are resolved
    /// relative to this directory; otherwise resolution falls back to
    /// the SCXML file's parent directory. Optional at parse time;
    /// consumed by the driver-header resolver at compile-model time
    /// alongside `mcu/driver-header-not-found`.
    #[serde(default)]
    pub driver_root: Option<String>,
    /// SCE Protocol-Synthesis RFC §5.2 — C11-backend-only linker
    /// section attribute injection. When `class` is set, every emitted
    /// statechart function definition is placed in the named section.
    /// When `driver` is set, the same is intended for emitted
    /// driver-glue functions (parsed but not yet consumed by codegen —
    /// only the `class` half is emitted today). Non-C11 backends reject
    /// this section with `mcu/section-attribute-on-non-mcu-target` (the
    /// same non-MCU reject pattern as `<sce:extern>`).
    ///
    /// Both toolchain families are emitted, selected by the compiler
    /// that is actually running: `__attribute__((section("...")))` for
    /// GCC / Clang / Keil, `#pragma location` for IAR
    /// (`__IAR_SYSTEMS_ICC__`). The section name is a property of the
    /// deployment and lives here; the syntax is a property of the
    /// compiler and is not configurable.
    #[serde(default)]
    pub c11_section_attribute: Option<C11SectionAttribute>,
}

/// SCE Protocol-Synthesis RFC §5.2 — C11 linker section attribute
/// injection knobs. Set on `machines.<n>.platform.c11_section_attribute`
/// in `deploy.yaml`. `class` controls statechart function placement;
/// `driver` is reserved for the driver-glue half — parsed but
/// not yet consumed by codegen.
///
/// The emitter carries both toolchain spellings behind a compiler
/// check, so one generated file builds under either family:
/// `__attribute__((section("<class>")))` on GCC / Clang / Keil, and
/// `#pragma location="<class>"` on IAR. The name is validated against
/// the portable section-name subset before emission — it lands inside a
/// string literal on one arm and inside a nested one on the other
/// (`mcu/section-attribute-name-invalid`). Non-C11 backends
/// (cpp / rust / kotlin / go / python) raise
/// `mcu/section-attribute-on-non-mcu-target` when this section is
/// present, matching the `<sce:extern>` non-MCU reject pattern.
#[derive(Debug, Clone, Deserialize, Default, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct C11SectionAttribute {
    /// Section name for statechart class functions. When set, every
    /// emitted statechart function definition lands in it. Examples:
    /// `.app_code`, `.text.statechart`.
    ///
    /// Accepted characters are letters, digits, `.`, `_`, `$` and `-` —
    /// the portable intersection of what GNU ld, armlink and IAR's
    /// ILINK take, and narrow enough that the name cannot escape the
    /// string literal it is emitted into on either toolchain arm.
    #[serde(default)]
    pub class: Option<String>,
    /// Section name for driver-glue functions. Parsed today but
    /// its codegen consumer (driver-glue emission) does not exist yet.
    /// Reserved.
    #[serde(default)]
    pub driver: Option<String>,
}

/// Trust-class enum for `machines.<n>.links.<name>.domain_attrs.trust_class`
/// (SCE Protocol-Synthesis RFC §synth-5-K + §synth-5-M). Three
/// values determine what traffic the link may carry and whether
/// reassembly pools may bind to it:
/// - `untrusted` — Scout / Hello only (small, never fragmented). Pool
///   binding **forbidden**.
/// - `session_arming` — INIT / OPEN handshake (small). Pool binding
///   **forbidden**.
/// - `established_session` — Frame / data plane (may fragment). Pool
///   binding **required** for reassembly.
///
/// The parser carries the enum; the reassembly validators (`reassembly/
/// untrusted-link-binding` + `reassembly/trust-class-missing-on-fragmenting-link`)
/// consume it at cross-doc resolution time. No
/// default; required when `domain_attrs` is declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrustClass {
    /// Scout / Hello traffic only. Reassembly-pool binding raises
    /// `reassembly/untrusted-link-binding` (RFC §synth-5-M).
    Untrusted,
    /// INIT / OPEN handshake traffic. Anti-flood fields apply.
    /// Reassembly-pool binding raises `reassembly/untrusted-link-binding`.
    SessionArming,
    /// Post-handshake Frame / data plane traffic. ONLY trust class
    /// eligible for reassembly-pool binding (RFC §synth-5-M).
    EstablishedSession,
}

impl TrustClass {
    /// Snake-case wire label matching the `#[serde(rename_all = "snake_case")]`
    /// rendition. Used by diagnostic message text + `actual` payload so
    /// the wire form stays stable across Rust edition / `Debug`-impl
    /// changes. The reassembly cross-doc validator emits this
    /// in the `actual` field of `reassembly/untrusted-link-binding`.
    pub fn as_str(self) -> &'static str {
        match self {
            TrustClass::Untrusted => "untrusted",
            TrustClass::SessionArming => "session_arming",
            TrustClass::EstablishedSession => "established_session",
        }
    }
}

/// Explicit cross-document listener-role declaration for a
/// deploy.yaml link.
/// Decouples the historic implicit "trust_class: session_arming =
/// listener" claim into an explicit named-role contract that pairs
/// with the SCXML-side `<sce:session-role kind="..."/>` declaration.
///
/// Top-level peer of `bind`, `driver`, `mtu_bytes`, `domain_attrs`
/// (NOT nested under `domain_attrs` so the
/// role and trust-tier remain conceptually distinct fields).
///
/// Cardinality: optional. Default `None` = "this link does not
/// participate in a listener-pair role" (the common case for plain
/// `established_session` links and for non-session-FSM machines).
/// The parser captures the field; `crate::resolve_listener_links`
/// joins it with the SCXML-side declaration and
/// `crate::validate_cross_doc_listener_roles` enforces the
/// partial-claim contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkRole {
    /// Pre-handshake listener half of the session-FSM accept-side
    /// pair. Pairs with a machine SCXML that declares
    /// `<sce:session-role kind="accept-side"/>`. Per the
    /// role/trust-class matrix, a
    /// `Listener` role on a link with `trust_class != session_arming`
    /// fires the typed validator
    /// `link/role-listener-with-non-session-arming-trust-class`.
    Listener,
    /// Initiator-side wire role. v1 is forward-compat — declaring it
    /// captures the intent on the model but the orchestrator silently
    /// passes it (no codegen path consumes the variant yet). Lands
    /// when a reachable consumer requires initiator-side sibling
    /// synthesis.
    Initiator,
}

impl LinkRole {
    /// Snake-case wire label. Used in diagnostic `actual` / `expected`
    /// payloads (the listener-role partial-claim codes) and in
    /// deploy.yaml deserialization.
    pub fn as_str(self) -> &'static str {
        match self {
            LinkRole::Listener => "listener",
            LinkRole::Initiator => "initiator",
        }
    }
}

/// RX-dispatch policy for `machines.<n>.links.<name>.rx_dispatch`
/// (SCE Protocol-Synthesis RFC §synth-5-K).
///
/// - `isr_to_pool` — RX-complete IRQ immediately re-arms next slot
///   from descriptor ring (wire-rate absorption). Required when
///   `burst_pps` declared.
/// - `worker_tick` — RX only progresses on cooperative tick (simpler,
///   lower wire-rate ceiling).
///
/// Conditional default per §synth-5-K: `IsrToPool`
/// when `burst_pps` declared, `WorkerTick` otherwise. Applied at the
/// field-resolver layer (post-parse), not parser-tier — same pattern
/// as the queue placement resolver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RxDispatch {
    /// IRQ-driven RX, descriptor ring re-arm. Wire-rate absorption.
    IsrToPool,
    /// Cooperative-tick-driven RX. Lower wire-rate ceiling, simpler
    /// driver. Default when `burst_pps` is absent.
    WorkerTick,
}

/// Machine-wide stage-copy policy enum (SCE Protocol-Synthesis RFC §synth-5-K).
/// Drives the policy promotion of
/// `reassembly/expected-fragmentation-rate-high` (warning under
/// `warn`) to `pool/stage-copy-policy-error` (hard error under
/// `error` / `forbid`), and gates the per-link `<sce:accept-stage-
/// copy-rate>` opt-out (still allowed under `warn` / `error`,
/// rejected outright under `forbid` via `pool/stage-copy-accept-
/// rejected-under-forbid`).
///
/// Default = `Warn` (§synth-5-K default). The default applies
/// only when both `pool_defaults` and `pool_defaults.stage_copy_policy`
/// are present in declaration syntax but treated as their literal
/// default; absence of `pool_defaults` entirely keeps the validator's
/// pre-`pool_defaults` behavior unchanged via [`MachineConfig::resolved_stage_copy_policy`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StageCopyPolicy {
    /// §synth-5-K: default. §synth-5-M / ARCHITECTURE §9.3
    /// stage-copy-rate gate emits `reassembly/expected-fragmentation-
    /// rate-high` as a warning; the per-link
    /// `<sce:accept-stage-copy-rate>` opt-out suppresses it.
    Warn,
    /// §synth-5-K: warning is promoted to hard error
    /// (`pool/stage-copy-policy-error`). The per-link opt-out is
    /// still honored.
    Error,
    /// §synth-5-K: same promotion as `Error` AND
    /// `<sce:accept-stage-copy-rate>` itself is rejected via
    /// `pool/stage-copy-accept-rejected-under-forbid`. For
    /// safety-critical deploys (medical / automotive / aerospace)
    /// where any stage-copy is unacceptable.
    Forbid,
}

impl StageCopyPolicy {
    /// Wire-format label matching the `#[serde(rename_all = "snake_case")]`
    /// rendition. Used by diagnostic payload + Fix::ReplaceOneOf
    /// candidate list of `deploy/stage-copy-policy-unknown` so the
    /// closed-set the spec names is the exact set the diagnostic
    /// surfaces.
    pub fn as_str(self) -> &'static str {
        match self {
            StageCopyPolicy::Warn => "warn",
            StageCopyPolicy::Error => "error",
            StageCopyPolicy::Forbid => "forbid",
        }
    }
    /// Closed-set repair candidates for
    /// `deploy/stage-copy-policy-unknown`. §synth-5-K lists
    /// {warn, error, forbid} verbatim — this method is the single
    /// source of truth for the diagnostic's `Fix::ReplaceOneOf`.
    pub const ALL: &'static [&'static str] = &["warn", "error", "forbid"];
}

/// Machine-wide pool-defaults block (SCE Protocol-Synthesis RFC §synth-5-K).
/// Today carries only `stage_copy_policy`, which is
/// the one pool default the RFC names with a defined effect. Further
/// fields land here additively; the block exists precisely so that
/// adding one is a field rather than a new schema shape.
///
/// `#[serde(deny_unknown_fields)]` parse-rejects unknown nested keys
/// — future fields (`cache_default_policy`, `dma_alignment_floor`,
/// etc.) must land alongside their consumers, not as anticipatory
/// schema entries.
///
/// **Schema type for `stage_copy_policy`**: `String` (not the typed
/// `StageCopyPolicy` enum) — mirrors the `LinkConfig::driver: String`
/// precedent for closed-set fields. Serde would reject unknown enum
/// values via a generic "unknown variant" error before
/// `validate_pool_defaults` could fire the spec-named
/// `deploy/stage-copy-policy-unknown` diagnostic; the String shape
/// lets the post-parse validator surface that typo guard verbatim
/// (RFC §synth-5-K).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PoolDefaults {
    /// §synth-5-K: warn (default) | error | forbid.
    /// Validated by [`validate_pool_defaults`] which fires
    /// `deploy/stage-copy-policy-unknown` on closed-set miss; typed
    /// access via [`MachineConfig::resolved_stage_copy_policy`] which
    /// runs `StageCopyPolicy::from_wire_str` (infallible after parse-
    /// time validation per the contract).
    #[serde(default = "default_stage_copy_policy_str")]
    pub stage_copy_policy: String,
}

fn default_stage_copy_policy_str() -> String {
    "warn".to_string()
}

impl StageCopyPolicy {
    /// Inverse of [`Self::as_str`] — maps the validated wire string
    /// back to the typed enum. Returns `None` on unknown values;
    /// callers downstream of [`validate_pool_defaults`] should never
    /// hit `None` since that validator parse-rejects unknown values
    /// before this conversion is ever invoked.
    pub fn from_wire_str(s: &str) -> Option<Self> {
        match s {
            "warn" => Some(StageCopyPolicy::Warn),
            "error" => Some(StageCopyPolicy::Error),
            "forbid" => Some(StageCopyPolicy::Forbid),
            _ => None,
        }
    }
}

/// HMAC primitive used by the `stateless_accept` cookie scheme
/// (SCE Protocol-Synthesis RFC §synth-5-K). Today's MVP variant is
/// `cookie_hmac_sha256`; alternative primitives (e.g. Blake2s for
/// SoCs without SHA-256 acceleration) land as new enum values when
/// the need is concrete per §synth-5-K — not preemptively.
/// Serde rejects unknown values with the generic "unknown variant"
/// error, which surfaces as `DeployError::Yaml` at parse time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HmacMode {
    /// HMAC-SHA-256 truncated to 32 bytes (§synth-5-K).
    CookieHmacSha256,
}

/// Per-peer tracking table parameters (SCE Protocol-Synthesis RFC §synth-5-K + §synth-5-M).
/// Author-declared capacity of the
/// peer-tracking table the FSM maintains for anti-flood and per-peer
/// quota accounting. C13 deferred-2 carries only `capacity`; future
/// per-peer parameters (e.g. eviction policy) land alongside their
/// consumers per [[feedback-silently-broken-hooks]].
///
/// Spec dot-notation `peer_table.capacity` is mirrored as a nested
/// sub-struct so authors and the spec text share one schema shape.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeerTable {
    /// §synth-5-K + §synth-5-M — capacity of the
    /// per-peer tracking table. Build invariant per §synth-5-K:
    /// `session_arming_quota × max_handshake_time_s ≤
    /// peer_table.capacity` (else
    /// `deploy/session-arming-quota-vs-peer-table-invariant-violated`
    /// fires). Required when the `peer_table` block is declared.
    pub capacity: u32,
}

/// Stateless-accept cookie scheme block (SCE Protocol-Synthesis RFC §synth-5-K).
/// REQUIRED when `LinkDomainAttrs.untrusted_source`
/// is `true`; optional but recommended on `trust_class:
/// session_arming` links facing >0 untrusted peers.
///
/// `#[serde(deny_unknown_fields)]` parse-rejects unknown nested keys
/// — future fields land alongside their consumers per
/// `[[feedback-silently-broken-hooks]]`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatelessAccept {
    /// §synth-5-K — single MVP variant, see [`HmacMode`].
    pub mode: HmacMode,
    /// §synth-5-K — cookie validity window in milliseconds.
    /// After this, an echoing OpenSyn is silently rejected (runtime
    /// emits `session/cookie-rejected` with `reason=expired`).
    pub cookie_lifetime_ms: u32,
    /// §synth-5-K — HMAC key rotation interval in seconds.
    /// Previous key honored for one additional `cookie_lifetime_ms`
    /// window after rotation. Build-time invariant per §synth-5-K:
    /// `key_rotation_s × 1000 > 2 × cookie_lifetime_ms`
    /// (else `stateless-accept-key-rotation-shorter-than-lifetime`
    /// fires).
    pub key_rotation_s: u32,
    /// §synth-5-K — symbol name from the §synth-5-I baseline
    /// intrinsics whitelist OR a loaded `target_plugin` entry.
    /// Cross-doc allowlist validator
    /// (`deploy/stateless-accept-extern-not-whitelisted`) fires when
    /// the symbol is in neither set (C13 deferred-2).
    pub hmac_extern: String,
    /// §synth-5-K — CSPRNG symbol used to seed key
    /// material at FSM-instance startup. Plugin authors are
    /// responsible for the entropy source. Same allowlist check
    /// surface as `hmac_extern`.
    pub rng_extern: String,
    /// Spec §synth-5-K — per-peer tracking table parameters
    /// (peer-tracking shape is anti-flood / DoS-hardening state).
    /// Optional at parse time; absence silent-skips the invariant
    /// check (`deploy/session-arming-quota-vs-peer-table-invariant-
    /// violated`) per the absent-input silent-skip discipline.
    #[serde(default)]
    pub peer_table: Option<PeerTable>,
    /// Spec §synth-5-K — per-handshake time budget in
    /// seconds. Build invariant `session_arming_quota ×
    /// max_handshake_time_s ≤ peer_table.capacity` (an attacker
    /// churning the quota cannot evict a slow legitimate handshake).
    /// Sibling of `cookie_lifetime_ms` / `key_rotation_s` at the
    /// `stateless_accept` block level — matches the spec's other
    /// time-budget parameters at this nesting depth. Optional at
    /// parse time; absence silent-skips the invariant check.
    #[serde(default)]
    pub max_handshake_time_s: Option<u32>,
}

/// Per-link domain attributes (SCE Protocol-Synthesis RFC §synth-5-K).
///
/// When declared, `trust_class` is REQUIRED — §synth-5-M
/// makes `established_session` the explicit gating intent
/// for reassembly; defaulting would mask author confusion.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkDomainAttrs {
    /// `untrusted | session_arming | established_session` (required
    /// when `domain_attrs` declared, no default). §synth-5-K.
    pub trust_class: TrustClass,
    /// `true` when the link is exposed to a network the deployment
    /// does not control (public Internet, untrusted LAN). When
    /// `true`, `stateless_accept` becomes REQUIRED (anti-flood consumer).
    /// §synth-5-K. Defaults to `false`.
    #[serde(default)]
    pub untrusted_source: bool,
}

/// Per-link configuration entry (SCE Protocol-Synthesis RFC §synth-5-K).
///
/// Only `driver` and the link's endpoints (`bind`, or `listeners` for a
/// link whose document names its listeners) are required; every other
/// field is `Option` because spec mandates them
/// conditionally on sibling-field presence (e.g. `burst_pps` only
/// matters when `rx_dispatch: isr_to_pool` is in play). Conditional
/// requirements are enforced by `validate_link_*` consumers (parser-
/// time, run after `parse_str`).
///
/// The struct carries the 7 core link fields plus the anti-flood
/// family (`session_arming_quota`, `accept_rate_*`,
/// `accepting_inactivity_timeout_ms`) and the `stateless_accept`
/// sub-block, each landed together with its semantic enforcement per
/// `[[feedback-silently-broken-hooks]]`.
///
/// **Cross-doc resolution**: the `name` axis (HashMap key) is joined
/// against forge `<scxml sce:kind="link" name="X">` document names via
/// `validate_link_name_cross_doc`. Two diagnostics:
/// `deploy/link-not-declared-in-deploy` (forge name has no deploy
/// counterpart) + `deploy/link-not-declared-in-forge` (deploy name
/// has no forge counterpart).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkConfig {
    /// `bind:` (§synth-5-K) — endpoint address. Wire format is
    /// driver-specific (UDP: `host:port`, TCP: `host:port`, multicast:
    /// `224.x.x.x:port`); parser-side is opaque `String`. Parse-time
    /// validators don't normalize or split — driver-level parsing
    /// belongs to the link-driver runtime.
    ///
    /// The one endpoint of a link whose document names no listener. An
    /// entry writes this or [`Self::listeners`], exactly one of the two
    /// (`deploy/link-endpoint-not-exactly-one`).
    #[serde(default)]
    pub bind: Option<String>,
    /// `listeners:` (docs/adr/0111, D1 as amended 2026-12-08) — the
    /// endpoint the host accepts instances on for each listener the link's
    /// document names (`<sce:listener name="N"/>`), by that name. Each
    /// endpoint is written as `bind` writes one and is as opaque. The names
    /// are held to the link's document where the deployment is held to its
    /// documents ([`validate_link_listeners_cross_doc`]): a name the
    /// document declares with no endpoint is
    /// `deploy/link-listener-not-bound`, and an endpoint for a name it does
    /// not declare is `deploy/link-listener-not-declared`. Empty for an
    /// entry that writes `bind`.
    #[serde(default)]
    pub listeners: BTreeMap<String, String>,
    /// `driver:` (§synth-5-K) — link-driver kind name,
    /// kept as `String` (not Rust enum) so forge `<sce:link>` author-
    /// declared drivers extend organically without freezing the set.
    /// Closed-allowlist validator (`deploy/link-driver-unknown`) rejects
    /// values absent from the known-driver baseline (currently
    /// `{lwip_udp, lwip_tcp}`; extended as new forge link-kind docs
    /// ship) AND from any cross-doc forge link-kind registry entry.
    pub driver: String,
    /// `role:`
    /// — explicit cross-document listener-role declaration. Pairs with the
    /// SCXML-side `<sce:session-role kind="..."/>` top-level element
    /// on the machine's source SCXML.
    ///
    /// Consumed by the
    /// `resolve_listener_links` join + the three typed partial-claim
    /// diagnostics (`link/deploy-role-listener-without-scxml-accept-
    /// side-role`, `scxml/accept-side-role-without-listener-link`,
    /// `link/role-listener-with-non-session-arming-trust-class`).
    ///
    /// Default `None` is the explicit "this link does not claim a
    /// session-FSM role" case (legacy fixtures silent-pass per the
    /// staged-migration discipline); the role/trust-class matrix
    /// rejects `role: listener` on any non-`session_arming` link.
    #[serde(default)]
    pub role: Option<LinkRole>,
    /// `mtu_bytes:` (§synth-5-K) — link-layer MTU. REQUIRED
    /// for fragmenting links (per the `reassembly/max-fragments-
    /// insufficient-for-mtu` consumer, RFC §synth-5-M). Optional at
    /// parse time; when missing on a Fragment-FSM-bound link, the
    /// consumer raises `deploy/link-mtu-missing-on-fragmenting-link`.
    #[serde(default)]
    pub mtu_bytes: Option<u32>,
    /// `expected_p99_bytes:` (§synth-5-K) — declared application
    /// p99 payload size. Drives the stage-copy rate warning
    /// (`reassembly/expected-fragmentation-rate-high`, RFC §synth-5-M)
    /// and the stage-copy WCET check (`reassembly/stage-copy-
    /// wcet-exceeds-slot-budget`, RFC §synth-5-M). Optional; when
    /// absent, the build assumes `p99 = mtu_bytes` (no warning).
    #[serde(default)]
    pub expected_p99_bytes: Option<u32>,
    /// `burst_pps:` (§synth-5-K) — declared peak inbound
    /// packets-per-second. Drives the RX pool sizing check
    /// (`deploy/link-burst-absorption-insufficient`, RFC §synth-5-K).
    /// For multicast: derive from worst peer count × per-
    /// peer rate. REQUIRED when `rx_dispatch: isr_to_pool` per §synth-5-K
    /// (conditional `rx_dispatch` default).
    #[serde(default)]
    pub burst_pps: Option<u32>,
    /// `rx_dispatch:` (§synth-5-K) — `isr_to_pool` for IRQ-
    /// driven wire-rate absorption, `worker_tick` for cooperative-tick-
    /// driven RX. Conditional default: `IsrToPool` when `burst_pps`
    /// declared, `WorkerTick` otherwise. Default applied by the
    /// field-resolver layer (post-parse).
    #[serde(default)]
    pub rx_dispatch: Option<RxDispatch>,
    /// `domain_attrs:` (§synth-5-K) — trust-class + untrusted-
    /// source flag. Optional at parse time; presence opens reassembly cross-
    /// doc validator paths (`reassembly/{untrusted-link-binding,
    /// trust-class-missing-on-fragmenting-link}`).
    #[serde(default)]
    pub domain_attrs: Option<LinkDomainAttrs>,

    // ── Anti-flood + stateless_accept (RFC §synth-5-K).
    //    All five anti-flood fields plus the
    //    stateless_accept block are conditionally required when
    //    `domain_attrs.trust_class: session_arming` (the listener
    //    half of a handshake-bearing link). When the link is
    //    `untrusted` / `established_session`, declaring any of these
    //    fields fires `deploy/session-arming-fields-on-non-arming-link`
    //    — Accepting.* is never instantiated on those classes so the
    //    fields would be dead config. ──
    /// §synth-5-K — max concurrent half-open `Accepting.*`
    /// slots per link. MCU default 8, AP default 32 (not auto-applied
    /// — validator fires `session-arming-quota-missing` on absence
    /// when `trust_class: session_arming`). Build invariant per §synth-5-K:
    /// `session_arming_quota × max_handshake_time_s
    /// ≤ peer_table.capacity` (validator
    /// `deploy/session-arming-quota-vs-peer-table-invariant-violated`
    /// fires when violated; both sibling fields live on the
    /// `stateless_accept` sub-block, so the check is conditional on
    /// stateless_accept presence — absent-input silent-skip).
    #[serde(default)]
    pub session_arming_quota: Option<u32>,
    /// §synth-5-K — token-bucket refill rate per (link,
    /// src_addr). MCU default 4, AP default 16. Validator fires
    /// `accept-rate-config-missing` on absence when `trust_class:
    /// session_arming`.
    #[serde(default)]
    pub accept_rate_per_sec: Option<u32>,
    /// §synth-5-K — token-bucket capacity per (link,
    /// src_addr). Default `2 × accept_rate_per_sec` (not auto-
    /// applied — validator fires `accept-rate-config-missing` on
    /// absence when `trust_class: session_arming`).
    #[serde(default)]
    pub accept_rate_burst: Option<u32>,
    /// §synth-5-K — capacity of the per-source token-bucket
    /// table. Default `4 × session_arming_quota`. Spike from many
    /// src_addrs falls through to a single shared bucket (degraded
    /// mode) emitting runtime `session/accept-rate-table-saturated`.
    /// Not required at parse-time (downstream consumer fires
    /// runtime informational only).
    #[serde(default)]
    pub accept_rate_table_capacity: Option<u32>,
    /// §synth-5-K — bound on the worst-case
    /// `Accepting.AwaitingInitSyn` / `Accepting.SentInitAck` hold
    /// time. Optional; downstream FSM consumer enforces.
    #[serde(default)]
    pub accepting_inactivity_timeout_ms: Option<u32>,
    /// §synth-5-K — HMAC cookie stateless accept block.
    /// REQUIRED when `domain_attrs.untrusted_source: true`
    /// (validator fires `stateless-accept-required-on-untrusted-source`).
    /// Optional otherwise. Per §synth-5-K, the
    /// `hmac_extern` + `rng_extern` symbol allowlist check
    /// (`deploy/stateless-accept-extern-not-whitelisted`) consumes
    /// the loaded target_plugin set + the §synth-5-I baseline whitelist;
    /// the validator runs at the orchestrator level where both
    /// inputs converge (C13 deferred-2).
    #[serde(default)]
    pub stateless_accept: Option<StatelessAccept>,
}

impl LinkConfig {
    /// Conditional default resolution: `IsrToPool` when
    /// `burst_pps` is declared, `WorkerTick` otherwise. §synth-5-K
    /// verbatim. Returns the explicit author value when present.
    pub fn resolved_rx_dispatch(&self) -> RxDispatch {
        match (self.rx_dispatch, self.burst_pps.is_some()) {
            (Some(rxd), _) => rxd,
            (None, true) => RxDispatch::IsrToPool,
            (None, false) => RxDispatch::WorkerTick,
        }
    }
}

/// Per-machine scheduler descriptor (SCE Mesh §mesh-14, SCE Protocol-Synthesis RFC
/// §synth-5-K).
///
/// Three knobs are REQUIRED when `kind: cooperative`:
/// - `worker_stack_budget` ([`validate_scheduler_cooperative_stack_budget`])
///   — TLV-decode recursion bound (§synth-5-K `deploy/worker-stack-budget-missing`).
/// - `worker_slot_budget_us` ([`validate_worker_slot_budget_required_when_cooperative`])
///   — per-slot WCET ceiling, microseconds (§synth-5-K
///   `deploy/worker-slot-budget-missing`).
/// - `keepalive_jitter_budget_us` ([`validate_keepalive_jitter_required_when_cooperative`])
///   — keepalive emission jitter ceiling (§synth-5-K
///   `deploy/keepalive-jitter-budget-missing`).
///
/// `tick_period_us` is optional at parse time; when present alongside
/// `worker_slot_budget_us`, derives the cooperative scheduler's
/// per-tick slot capacity (`floor(tick_period_us / worker_slot_budget_us)`).
/// The derived count is the ceiling enforced by
/// [`validate_machine_scheduler_worker_capacity`]
/// (§synth-5-K `deploy/scheduler-incompatible-with-worker-count`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MachineSchedulerConfig {
    /// Scheduler kind. Required when the section is present.
    pub kind: SchedulerKind,
    /// Worker-stack budget in bytes. REQUIRED when `kind: cooperative`;
    /// optional otherwise (other kinds use thread-stack defaults from
    /// the host runtime, not a build-time bound).
    #[serde(default)]
    pub worker_stack_budget: Option<u32>,
    /// Cooperative scheduler tick period in microseconds (§synth-5-K).
    /// Together with `worker_slot_budget_us` derives the per-tick slot
    /// capacity used by [`validate_machine_scheduler_worker_capacity`].
    /// Optional at parse time; required for the worker-count vs slot-count
    /// check to fire (when absent, the check silent-skips per the
    /// absent-input precedent).
    #[serde(default)]
    pub tick_period_us: Option<u32>,
    /// Per-slot WCET ceiling in microseconds (§synth-5-K). REQUIRED
    /// when `kind: cooperative` per §synth-5-K
    /// `deploy/worker-slot-budget-missing`. Used by the codec / algorithm
    /// aggregate-WCET check (§synth-5-B + §synth-5-A) and by the cooperative slot-count
    /// derivation in [`validate_machine_scheduler_worker_capacity`].
    #[serde(default)]
    pub worker_slot_budget_us: Option<u32>,
    /// Keepalive emission jitter ceiling in microseconds (§synth-5-K).
    /// REQUIRED when `kind: cooperative` per §synth-5-K
    /// `deploy/keepalive-jitter-budget-missing`. Sum of worst-case slot
    /// budgets in one tick window MUST fit inside this bound; the
    /// downstream check lands with the §synth-5-B aggregate WCET consumer.
    #[serde(default)]
    pub keepalive_jitter_budget_us: Option<u32>,
    /// Static timer wheel depth — number of timer slots available
    /// (SCE Protocol-Synthesis RFC §synth-5-D "compile-time slot in a
    /// static timer wheel" + `timer/slot-overflow`).
    /// Optional at parse time; when present alongside
    /// `machines.<m>.timers`, the slot-overflow validator
    /// ([`validate_machine_timer_wheel_capacity`]) fires when
    /// `timers.len() > timer_wheel_depth`. Absent ⇒ silent-skip
    /// (absent-input silent-skip precedent — deploy-unaware paths
    /// don't have the wheel sizing information).
    #[serde(default)]
    pub timer_wheel_depth: Option<u32>,
    /// SCE Protocol-Synthesis RFC §synth-5-J-2 + §synth-5-L (item C3):
    /// fallback event-queue capacity for machines
    /// whose SCXML document omits the per-instance
    /// `<scxml sce:capacity="N">` attribute. Unit: events.
    ///
    /// Resolution rule: per-instance `SCXMLModel.event_queue_capacity`
    /// wins; this field supplies the deploy-default for the
    /// remainder. Both absent is permitted on std builds (they do
    /// not consume the capacity); the heapless no_std path makes
    /// the value load-bearing for `no_std` builds and adds a
    /// `default_event_queue_capacity-missing` diagnostic when the
    /// no_std codegen path has nothing to source the literal from.
    #[serde(default)]
    pub default_event_queue_capacity: Option<u32>,
    /// SCE Protocol-Synthesis RFC §synth-5-N — per-link
    /// work cap inside one cooperative scheduler tick. Unit:
    /// microseconds. Optional at parse time; required for both
    /// §synth-5-N codes that consume it
    /// (`link/concurrent-count-exceeds-scheduler-slots` derives the
    /// MCU slot ceiling via
    /// `floor(tick_period_us / per_link_budget_us)`;
    /// `link/per-link-budget-exceeds-tick-period` fires when
    /// `per_link_budget_us > tick_period_us`).
    /// Silent-skip when absent — single-doc
    /// compile paths + AP machines that use `tokio::spawn` per link
    /// don't consume the slot accounting.
    #[serde(default)]
    pub per_link_budget_us: Option<u32>,
    /// How a `kind: tokio` host configures the runtime it creates for this
    /// machine's sessions (SCE Protocol-Synthesis RFC §synth-5-Q, Session
    /// runtime). The host reads it as a generated const
    /// ([`SessionRuntimeProfile`]); it is the host runtime's configuration,
    /// not a statechart or pool figure, and `cooperative` / `rt` have no such
    /// runtime to configure (`deploy/scheduler-session-runtime-not-applicable`).
    /// The keys live in one block so that applicability is judged once, here,
    /// and a further host-runtime key joins the block rather than the
    /// scheduler's own list, which also carries the cooperative budgets.
    ///
    /// ```yaml
    /// scheduler:
    ///   kind: tokio
    ///   session_runtime:
    ///     drive: worker-pool
    ///     worker_threads: 2
    ///     rx_busy_poll_us: 10
    /// ```
    ///
    /// Absent ⇒ the deploy states no session runtime and nothing is emitted
    /// for it.
    #[serde(default)]
    pub session_runtime: Option<SessionRuntimeConfig>,
}

/// The `scheduler.session_runtime:` block of a `kind: tokio` machine (see
/// [`MachineSchedulerConfig::session_runtime`]).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionRuntimeConfig {
    /// Where the runtime runs. REQUIRED: a block that does not say would
    /// leave the generated const without a drive to carry.
    pub drive: SessionDrive,
    /// Worker threads of a `drive: worker-pool` runtime. REQUIRED, and at
    /// least 1, when `drive: worker-pool`; refused otherwise
    /// (`deploy/scheduler-worker-threads-invalid`). The count is stated, not
    /// defaulted, so the generated const never carries a figure the deploy
    /// did not write.
    #[serde(default)]
    pub worker_threads: Option<u32>,
    /// How long, in microseconds, a read that has to wait reads the socket
    /// directly (`read(2)`) before it sleeps on the reactor. A wait that ends
    /// inside the budget is answered without the sleep and wake-up, at the
    /// cost of that much CPU per wait. At least 1, and no more than
    /// `tick_period_us` when the machine declares one
    /// (`deploy/scheduler-rx-busy-poll-invalid`); to leave it off, omit it.
    /// Not `SO_BUSY_POLL`, which polls the network device inside the kernel.
    ///
    /// `cooperative` states its own per-link poll cap, `per_link_budget_us`:
    /// that bounds the work a link may do in a tick and is the scheduler
    /// itself, where this is an optional wait the runtime could do without.
    #[serde(default)]
    pub rx_busy_poll_us: Option<u32>,
}

/// How a `kind: tokio` host drives a machine's session runtime (see
/// [`SessionRuntimeConfig::drive`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SessionDrive {
    /// The session runtime runs on the one thread that drives the machine; it
    /// has no workers, so a task waits behind a blocking callback.
    OwnThread,
    /// The session runtime is a multi-threaded runtime with
    /// [`SessionRuntimeConfig::worker_threads`] workers.
    WorkerPool,
}

impl SessionDrive {
    /// The spelling the deploy writes.
    pub fn as_str(self) -> &'static str {
        match self {
            SessionDrive::OwnThread => "own-thread",
            SessionDrive::WorkerPool => "worker-pool",
        }
    }
}

/// A machine's session drive with its worker count resolved. Unlike
/// [`SessionDrive`] it cannot state a worker pool without a count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionDriveProfile {
    OwnThread,
    WorkerPool { worker_threads: u32 },
}

/// A machine's session runtime with every figure resolved, the value the
/// generated `SESSION_RUNTIME` const carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionRuntimeProfile {
    pub drive: SessionDriveProfile,
    /// Microseconds a waiting read reads the socket before it sleeps; 0 when
    /// the deploy states none, which is the runtime's own behaviour.
    pub rx_busy_poll_us: u32,
}

impl MachineSchedulerConfig {
    /// The resolved session runtime, or `None` when the deploy states none.
    /// [`validate_scheduler_session_runtime`] refuses a worker pool with no
    /// count at parse time, so a validated deploy never meets that case here.
    pub fn session_runtime_profile(&self) -> Option<SessionRuntimeProfile> {
        let block = self.session_runtime.as_ref()?;
        let drive = match (block.drive, block.worker_threads) {
            (SessionDrive::OwnThread, _) => SessionDriveProfile::OwnThread,
            (SessionDrive::WorkerPool, Some(worker_threads)) => {
                SessionDriveProfile::WorkerPool { worker_threads }
            }
            (SessionDrive::WorkerPool, None) => return None,
        };
        Some(SessionRuntimeProfile {
            drive,
            rx_busy_poll_us: block.rx_busy_poll_us.unwrap_or(0),
        })
    }
}

/// Per-machine scheduler kind axis (SCE Mesh §mesh-14, SCE Protocol-Synthesis RFC
/// §synth-5-K). `tokio` and `rt` host the scheduler in async / RTOS-task
/// contexts; `cooperative` is the SCE-built single-thread tick loop
/// used on bare-metal MCUs (the §synth-7 foundation target).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SchedulerKind {
    Tokio,
    Cooperative,
    Rt,
}

impl SchedulerKind {
    pub fn as_str(self) -> &'static str {
        match self {
            SchedulerKind::Tokio => "tokio",
            SchedulerKind::Cooperative => "cooperative",
            SchedulerKind::Rt => "rt",
        }
    }
}

/// Per-machine worker descriptor (SCE Protocol-Synthesis RFC §synth-5-D + §synth-5-K).
/// Authors list every worker doc bound to the machine; the map's length feeds
/// the cooperative slot-count check
/// ([`validate_machine_scheduler_worker_capacity`]).
///
/// The schema admits an empty struct today, as [`TimerDeployConfig`] does. It
/// used to carry a `placement` block (the cores of an inbox's producer and
/// consumer), read only to refuse `ordering="relaxed"` across cores. The
/// inbox is now a queue the worker imports (RFC §synth-5-P, Migration), whose
/// algorithm owns the ordering and whose own deploy entry
/// (`machines.<m>.queues.<q>.placement`) says where each side runs, so the
/// block has no reader and is refused as an unknown field.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct WorkerDeployConfig {}

/// Per-machine timer doc descriptor (SCE Protocol-Synthesis RFC §synth-5-D + §synth-5-K,
/// C1). Authors list every `sce:kind="timer"` doc bound to the
/// machine; the map's length feeds the static timer wheel slot count
/// check ([`validate_machine_timer_wheel_capacity`]). The schema
/// admits an empty struct today so the slot-overflow validator has
/// a count to compare against without forcing every author to declare
/// per-timer metadata yet.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct TimerDeployConfig {}

/// Per-machine descriptor of one `sce:kind="queue"` document (SCE
/// Protocol-Synthesis RFC §synth-5-P, Counter width).
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct QueueDeployConfig {
    /// The longest delay, in operations, the design relies on between a
    /// participant reading a ring entry and acting on it: the number of queue
    /// operations other participants may complete in that time. An SCQ ring over
    /// 32-bit entries is only correct while that delay stays under its wrap
    /// bound (2^30), which a busy queue reaches in minutes, so the deploy states
    /// the figure it designed for and the generator refuses a bound below it.
    /// Required for an SCQ row on a target whose `platform.atomic_rmw_width` is
    /// 32 (`queue/wrap-bound-unstated`); ignored on one with 64-bit atomics,
    /// whose bound is 2^62.
    ///
    /// Keyed by the name of a `sce:kind="broadcast-log"` document, it is the longest
    /// pause in publishes the design relies on: the most entries the publisher
    /// may begin between a reader's load of the head in one read and its last access
    /// of the next. A log whose stamp is narrower than 64 bits (a target whose
    /// widest atomic is below 64 bits) is correct only while that pause is within
    /// what the stamp covers, `2^31` less the log's `retention + 1` slots for the
    /// 32-bit stamp of the Rust runtime's narrow row, and the generator refuses a
    /// smaller bound (`broadcast-log/wrap-bound-below-deploy-minimum`) or no figure
    /// (`broadcast-log/wrap-bound-unstated`); ignored on a target with 64-bit
    /// atomics (ADR 0062 section 4, "Stamp width").
    #[serde(default)]
    pub min_wrap_ops: Option<u64>,
    /// Where each side of the queue runs: the cores, and whether in a thread or
    /// in an interrupt handler (SCE Protocol-Synthesis RFC §synth-5-P,
    /// Placement). It decides two refusals the document alone cannot: an
    /// ISR-side operation whose progress is below `lock-free`
    /// (`queue/progress-insufficient-for-isr`), and an ISR producer on a
    /// `segmented` queue, whose push may allocate (`queue/alloc-in-isr`).
    ///
    /// ```yaml
    /// queues:
    ///   rx_events:
    ///     placement:
    ///       producers:
    ///         - context: isr
    ///           cores: [0]
    ///       consumers:
    ///         - context: thread
    ///           cores: [0]
    /// ```
    ///
    /// Absent ⇒ the deploy states no placement and the placement checks are
    /// silent for this queue.
    #[serde(default)]
    pub placement: Option<QueuePlacement>,
}

/// SRAM region descriptor (SCE Mesh §mesh-14, SCE Protocol-Synthesis RFC §synth-5-K).
/// Region attributes ride as raw strings at parse time so the schema
/// admits forward-extension ("dma_coherent", "non_cacheable", "fast",
/// "nocache") without a closed enum here; the §synth-5-E placement validator
/// is the consumer that interprets them.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SramRegionConfig {
    /// Base address. Accepts integer or `0x`-prefixed hex via YAML
    /// native parsing.
    pub base: u64,
    /// Region size in bytes. The YAML scalar form (`64K`, `512K`) is
    /// not interpreted here — authors write decimal or hex; size-suffix
    /// parsing lives in the §synth-5-E consumer when introduced.
    pub size: u64,
    /// Region attributes (e.g. `["dma_coherent", "cacheable"]`).
    #[serde(default)]
    pub attr: Vec<String>,
}

/// Per-machine memory layout (SCE Mesh §mesh-14, SCE Protocol-Synthesis RFC §synth-5-K).
/// SRAM region map and DMA-channel inventory feed the §synth-5-E placement /
/// cache-policy validators (the buffer-pool placement checks in
/// `lib.rs` consume `sram_regions` and the pool `cache_policy`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MemoryConfig {
    /// SRAM region map keyed by region name.
    #[serde(default)]
    pub sram_regions: HashMap<String, SramRegionConfig>,
    /// DMA channel inventory (target-specific identifiers).
    #[serde(default)]
    pub dma_channels: Vec<String>,
}

/// Device-level configuration (one entry per device/ECU in the topology).
///
/// `transports` is where device-shared session config lives. Fields outside
/// `transports` and `machines` are reserved for build-system metadata
/// (`platform`, `target`). `deny_unknown_fields` prevents silent typos like
/// `platfrom:` from being ignored.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct DeviceConfig {
    /// Target platform (e.g. "linux-x86_64", "qnx-aarch64").
    pub platform: Option<String>,
    /// Build target triple. The generator reads the atomics the Rust runtime has on it
    /// (`target_atomics`), so a queue row the triple cannot build is refused at generation.
    pub target: Option<String>,
    /// Device-shared transport configuration — one entry per transport type
    /// that has session-level state (e.g. zenoh_keyexpr). Omit the block entirely
    /// when no device-shared transports are used.
    #[serde(default)]
    pub transports: TransportConfigs,
    /// State machines deployed on this device.
    pub machines: HashMap<String, MachineConfig>,
    /// The server programs of this device, each by its name: what serves its
    /// keyed pools, whose composition root `orchestrate --server` writes
    /// (docs/adr/0238, D1).
    #[serde(default)]
    pub servers: BTreeMap<String, crate::mesh::server_program::ServerProgramConfig>,
}

/// Device-level transport config block.
///
/// Each field is an entry for a transport that has device-shared state. A
/// transport that has no shared state (local, shm) does not appear here —
/// its entire config is per-binding. SOME/IP and Zenoh appear here because
/// they carry device-shared identity (vsomeip application name, zenoh
/// session; the block is keyed by the transport name `zenoh_keyexpr`) and reference external OEM config files (SCE_MESH.md §mesh-13).
/// `deny_unknown_fields` catches typos in transport names (e.g. `zneoh:`)
/// at parse time.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransportConfigs {
    /// Zenoh session config — applied to the single `zenoh::Session` shared
    /// by all zenoh_keyexpr bindings on this device. The deploy.yaml key is
    /// the transport name, `transports.zenoh_keyexpr:`.
    pub zenoh_keyexpr: Option<ZenohTransportConfig>,
    /// SOME/IP device-shared config — references the OEM-supplied
    /// vsomeip.json (single source of truth for service/method IDs) and
    /// binds the generated runtime to a vsomeip application identity.
    pub someip: Option<SomeipTransportConfig>,
    /// custom_tcp device-shared listen endpoint (SCE_MESH.md §mesh-16.8.3).
    /// One TCP server per device on `127.0.0.1:<port>`; each binding's
    /// per-target `connect:` reaches another device's server. Omit for
    /// devices that only initiate connections.
    pub custom_tcp: Option<CustomTcpTransportConfig>,
    /// DDS device-shared participant config. One DomainParticipant per
    /// device joins the declared domain; every dds binding on the device
    /// publishes and subscribes through it. Omit to join domain 0.
    pub dds: Option<DdsTransportConfig>,
}

/// Zenoh device-shared session configuration.
///
/// Corresponds to the fields of `zenoh::Config` that are session-level
/// (vs per-publisher/per-subscriber). Applied by the generated
/// `TransportRouter::init()` via `Config::insert_json5`. `deny_unknown_fields`
/// prevents silent typos like `conncet:` or `lsten:`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ZenohTransportConfig {
    /// Session mode: peer | client | router.
    pub mode: Option<ZenohMode>,
    /// Endpoint list the session will actively connect to.
    pub connect: Option<Vec<String>>,
    /// Endpoint list the session will listen on for incoming connections.
    pub listen: Option<Vec<String>>,
    /// Path (relative to deploy.yaml) to an external zenoh.json5 session
    /// config. `mode`/`connect`/`listen` above, when present, merge over
    /// this file at runtime. SCE_MESH.md §mesh-13 / §mesh-14.
    pub config: Option<PathBuf>,
}

/// custom_tcp device-shared endpoint and socket layer (SCE_MESH.md
/// §mesh-16.8.3).
///
/// IPv4 loopback only; the harness reference transport is local-only
/// by design. `listen:` is omitted when the device only acts as a TCP
/// client. `deny_unknown_fields` rejects typos like `lsten:` at parse
/// time so a missing server is surfaced as a deploy.yaml error rather
/// than as silent connection refusal at runtime.
///
/// The socket-layer fields below all default to the values that were
/// literals in `CustomTcpTransport.h` before they became configurable.
/// custom_tcp is SCE's own implementation, so unlike zenoh
/// (`zenoh.json5`), SOME/IP (`vsomeip.json`) and dds (`cyclonedds.xml`)
/// there is no vendor config file a deployment can reach past the
/// schema with — an option not present here is an option that does not
/// exist for the deployer.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CustomTcpTransportConfig {
    /// Server bind address in `host:port` form (e.g. `"127.0.0.1:9000"`).
    /// Codegen passes this verbatim to the generated server's
    /// `bind()` call. Hostnames other than `127.0.0.1` are accepted by
    /// the schema but the reference transport is documented as
    /// loopback-only; non-loopback hosts are an authoring concern, not
    /// a build-time validation.
    pub listen: Option<String>,
    /// `listen()` backlog — completed connections the kernel queues
    /// before refusing. Absent ⇒ [`DEFAULT_CUSTOM_TCP_BACKLOG`], which
    /// is fine for a fixture and low for a service that a fleet of
    /// peers reconnects to after a restart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backlog: Option<i32>,
    /// `SO_REUSEADDR` on the listen socket. Absent ⇒ `true`, which lets
    /// bind() succeed while a previous incarnation's port sits in
    /// TIME_WAIT. Set `false` to make that case a visible bind failure
    /// instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reuse_addr: Option<bool>,
    /// `TCP_NODELAY` on every accepted and dialed connection. Absent ⇒
    /// `true` (Nagle disabled): each framed envelope leaves
    /// immediately, trading bandwidth for latency. `false` lets the
    /// kernel coalesce small frames, which a high-rate link carrying
    /// many tiny envelopes may prefer. A deployment judgement, which is
    /// why it is a field rather than a constant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nodelay: Option<bool>,
    /// How many times a client retries a refused connect before giving
    /// up. Absent ⇒ [`DEFAULT_CUSTOM_TCP_CONNECT_MAX_ATTEMPTS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connect_max_attempts: Option<i32>,
    /// Delay between dial attempts. Absent ⇒
    /// [`DEFAULT_CUSTOM_TCP_CONNECT_RETRY_INTERVAL_MS`]. With the
    /// attempt default this is the historical ~1 s total wait.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connect_retry_interval_ms: Option<i32>,
    /// `SO_KEEPALIVE` on every connection. Absent ⇒ `false`, which is
    /// what every deployment had before this field existed.
    ///
    /// Without it a peer that crashes or is partitioned leaves a half-open
    /// socket that never reports anything; a graceful shutdown is detected
    /// either way. Enabling it is therefore what makes §mesh-16.7 row 8
    /// `PEER_PARTITIONED` fire on a partition rather than only on a clean
    /// exit — custom_tcp's answer to the liveliness mechanisms zenoh,
    /// SOME/IP and DDS use for the same row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keepalive: Option<bool>,
    /// `TCP_KEEPIDLE` — seconds of silence before the first probe.
    /// Absent ⇒ [`DEFAULT_CUSTOM_TCP_KEEPALIVE_IDLE_S`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keepalive_idle_s: Option<i32>,
    /// `TCP_KEEPINTVL` — seconds between probes. Absent ⇒
    /// [`DEFAULT_CUSTOM_TCP_KEEPALIVE_INTERVAL_S`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keepalive_interval_s: Option<i32>,
    /// `TCP_KEEPCNT` — unanswered probes before the kernel declares the
    /// connection dead. Absent ⇒ [`DEFAULT_CUSTOM_TCP_KEEPALIVE_COUNT`].
    ///
    /// The three together are one number: detection latency is roughly
    /// `idle + interval * count` seconds, so a deployment tunes them as a
    /// budget rather than individually.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keepalive_count: Option<i32>,
    /// `SO_RCVBUF` in bytes. Absent ⇒ the kernel default, which is what
    /// every deployment got before this field existed. Named after
    /// Cyclone DDS's `SocketReceiveBufferSize`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recv_buffer_bytes: Option<i32>,
    /// `SO_SNDBUF` in bytes. Absent ⇒ the kernel default. Named after
    /// Cyclone DDS's `SocketSendBufferSize`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_buffer_bytes: Option<i32>,
}

/// `listen()` backlog applied when `transports.custom_tcp.backlog` is
/// absent — the literal `CustomTcpTransport.h` carried before the field
/// existed. Single source: the C++ `SocketOptions` member default is
/// pinned against this by `socket_option_defaults_match_history`.
pub const DEFAULT_CUSTOM_TCP_BACKLOG: i32 = 16;

/// `TCP_KEEPIDLE` applied when `keepalive_idle_s` is absent.
pub const DEFAULT_CUSTOM_TCP_KEEPALIVE_IDLE_S: i32 = 60;

/// `TCP_KEEPINTVL` applied when `keepalive_interval_s` is absent.
pub const DEFAULT_CUSTOM_TCP_KEEPALIVE_INTERVAL_S: i32 = 10;

/// `TCP_KEEPCNT` applied when `keepalive_count` is absent. With the two
/// above, a partition surfaces in roughly 120 s.
pub const DEFAULT_CUSTOM_TCP_KEEPALIVE_COUNT: i32 = 6;

/// Dial attempts applied when `connect_max_attempts` is absent.
pub const DEFAULT_CUSTOM_TCP_CONNECT_MAX_ATTEMPTS: i32 = 20;

/// Delay between dial attempts applied when `connect_retry_interval_ms`
/// is absent. With the attempt default this is the historical ~1 s.
pub const DEFAULT_CUSTOM_TCP_CONNECT_RETRY_INTERVAL_MS: i32 = 50;

impl CustomTcpTransportConfig {
    /// Validate the socket-layer fields. Returns the rejection reason
    /// without the device name — the caller wraps it into
    /// [`DeployError::InvalidCustomTcpSocket`].
    ///
    /// Every check rejects a value that would silently disable the thing
    /// it configures: a zero backlog refuses every connection, zero
    /// attempts never dials, a zero retry interval busy-spins, and a
    /// zero buffer size is not "the kernel default" (that is expressed
    /// by omitting the field) but a request the kernel would clamp.
    /// Negative values are rejected for all of them.
    ///
    /// No upper bounds: a backlog ceiling would be a guess at the peer
    /// fleet size, and a socket-buffer ceiling a guess at the link's
    /// bandwidth-delay product. The kernel clamps what it cannot honour.
    fn validation_error(&self) -> Option<String> {
        let positive = [
            ("backlog", self.backlog),
            ("connect_max_attempts", self.connect_max_attempts),
            ("connect_retry_interval_ms", self.connect_retry_interval_ms),
            ("recv_buffer_bytes", self.recv_buffer_bytes),
            ("send_buffer_bytes", self.send_buffer_bytes),
            ("keepalive_idle_s", self.keepalive_idle_s),
            ("keepalive_interval_s", self.keepalive_interval_s),
            ("keepalive_count", self.keepalive_count),
        ];
        for (name, value) in positive {
            if let Some(v) = value {
                if v < 1 {
                    return Some(format!(
                        "{name} ({v}) must be at least 1 — omit the field to take the \
                         default rather than declaring a value that disables it"
                    ));
                }
            }
        }
        None
    }
}

/// DDS device-shared participant configuration.
///
/// A DDS domain is the isolation unit: participants in different domains
/// never discover each other, and there is no cross-domain bridging. That
/// makes `domain_id` the field a deployment always has to control — it is
/// what keeps two deployments (or two concurrent test fixtures) on the
/// same host from joining each other's discovery.
///
/// Everything else Cyclone DDS exposes — discovery peers, transport
/// selection, buffer sizes, thread scheduling, tracing — is tuning that
/// belongs in its own XML config rather than mirrored into the mesh
/// schema. `config:` names that file, the same way
/// `transports.zenoh_keyexpr.config:` names a `zenoh.json5` and
/// `transports.someip.config:` a `vsomeip.json`. Naming it here rather
/// than leaving it to the `CYCLONEDDS_URI` environment variable is what
/// makes a deployment reproducible from deploy.yaml alone.
///
/// `deny_unknown_fields` rejects typos like `domian_id:` at parse time
/// rather than letting them fall through to the default domain, where the
/// symptom would be two deployments silently discovering each other.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DdsTransportConfig {
    /// DDS domain id. Omitted means domain 0, the DDS default. The DDS
    /// specification caps the usable range well below `u32::MAX`, but the
    /// exact bound is a function of the participant's port-mapping
    /// parameters, so the schema accepts any `u32` and lets the DDS
    /// implementation reject an unusable value at participant creation —
    /// a build-time bound here would encode one vendor's mapping.
    pub domain_id: Option<u32>,
    /// Vendor configuration for the device's participant, passed through
    /// to CycloneDDS-CXX's `DomainParticipant(id, qos, listener, mask,
    /// config)` constructor. Cyclone reads it as a **file name**, or —
    /// when the value starts with `<` — as the XML text itself, so both
    /// an out-of-line `cyclonedds.xml` and a short inline fragment are
    /// expressible.
    ///
    /// The value is emitted verbatim, matching
    /// [`ZenohTransportConfig::config`]: a relative path resolves against
    /// the generated program's working directory, not against
    /// deploy.yaml. Absent means the participant keeps Cyclone's own
    /// resolution order (`CYCLONEDDS_URI`, then built-in defaults), so
    /// adding the field changes nothing for a deployment that does not
    /// use it.
    ///
    /// `domain_id` takes precedence over any domain id inside the file —
    /// that is Cyclone's rule, not SCE's, and it is why the two fields
    /// are not mutually exclusive.
    #[serde(default)]
    pub config: Option<PathBuf>,
    /// Deployment-declared QoS that sits **alongside** the §mesh-8.2
    /// derived policies rather than replacing any of them. See
    /// [`DdsQosConfig`] for why the derived set is not represented here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub qos: Option<DdsQosConfig>,
}

/// The `transports.dds.qos:` overlay (SCE_MESH.md §mesh-8.2).
///
/// SCE derives eleven DDS policy settings from what each leg *means*:
/// RELIABLE + KEEP_ALL on request/reply, RELIABLE + KEEP_LAST(1) +
/// TRANSIENT_LOCAL on notifications, IGNORE_LOCAL on every reader. None
/// of them appears in this struct and none is overridable — inverting the
/// durability pair hands a late-joining server a backlog of stale
/// requests or denies a late subscriber the current value, and dropping
/// IGNORE_LOCAL makes a device read its own writes. A deployment able to
/// edit those could break the pattern semantics with no build-time or
/// runtime signal, which is exactly the failure §mesh-8.2 refuses.
///
/// What is here is the orthogonal set: policies SCE sets nowhere, so a
/// declaration adds behaviour instead of contradicting a derivation.
/// `deny_unknown_fields` therefore does real work — an author reaching
/// for `reliability:` or `durability:` is refused, and
/// [`validate_dds_qos`] turns that refusal into a diagnostic that names
/// the reason rather than the generic unknown-key message.
///
/// DEADLINE and LIVELINESS are deliberately absent: both are observable
/// only through a status listener this transport does not install, so
/// offering them would advertise a knob whose effect nothing reports —
/// the same false advertising the derived set exists to avoid.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DdsQosConfig {
    /// LIFESPAN on the notification writer. Bounds the age of the value
    /// TRANSIENT_LOCAL would otherwise hand a late joiner unconditionally.
    /// Notification leg only — a request is VOLATILE, so it retains no
    /// sample to expire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notify_lifespan_ms: Option<u64>,
    /// LATENCY_BUDGET on every writer and reader. A batching hint; the
    /// DDS default of zero asks for immediate delivery. Declared on both
    /// sides because the policy is RxO — a reader requesting less than
    /// the writer offers does not match.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latency_budget_ms: Option<u64>,
    /// TRANSPORT_PRIORITY on every writer. Cyclone maps it to DSCP, so it
    /// is how a deployment tells the network which of its meshes matters
    /// under congestion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transport_priority: Option<i32>,
    /// DEADLINE on the notification writer and reader: the maximum gap
    /// the deployment expects between published values.
    ///
    /// It is an RxO policy, so both ends are built from this one
    /// declaration — a per-side knob would let a deployment express a
    /// pair that silently fails to match. A missed period raises
    /// `error.communication` / `NOTIFICATION_DEADLINE_MISSED`
    /// (§mesh-16.7 row 16), which is what keeps the policy from being a
    /// setting whose violation nobody hears.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline_ms: Option<u64>,
    /// LIVELINESS lease (AUTOMATIC kind) on the notification writer and
    /// reader. A peer that dies or partitions stops asserting and its
    /// readers observe the loss within the lease, raising §mesh-16.7
    /// row 8 `PEER_PARTITIONED` — the same row Zenoh's token DELETE and
    /// SOME/IP's `available=false` produce. DDS was the transport
    /// missing from that row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub liveliness_lease_ms: Option<u64>,
    /// PARTITION on the device's publisher and subscriber. A second
    /// isolation dimension alongside `domain_id` that costs no extra
    /// participant. A mismatch is loud by construction: endpoints whose
    /// partition sets do not intersect never match, so nothing
    /// communicates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partition: Option<String>,
}

impl DdsQosConfig {
    /// Validate the overlay. Returns the rejection reason without the
    /// device name — the caller wraps it into
    /// [`DeployError::InvalidDdsQos`].
    ///
    /// Zero is rejected on the duration fields because it is the DDS
    /// default, i.e. "not declared"; writing it explicitly reads as a
    /// setting while doing nothing, and omitting the field is how an
    /// author takes the default. An empty `partition:` is rejected for
    /// the same reason — the empty string IS the default partition.
    fn validation_error(&self) -> Option<String> {
        for (name, value) in [
            ("notify_lifespan_ms", self.notify_lifespan_ms),
            ("latency_budget_ms", self.latency_budget_ms),
            ("deadline_ms", self.deadline_ms),
            ("liveliness_lease_ms", self.liveliness_lease_ms),
        ] {
            if value == Some(0) {
                return Some(format!(
                    "{name} must be greater than zero — zero is the DDS default, so \
                     declaring it changes nothing; omit the field instead"
                ));
            }
        }
        if self.partition.as_deref() == Some("") {
            return Some(
                "partition must not be empty — the empty string is the default \
                 partition, so declaring it changes nothing; omit the field instead"
                    .to_string(),
            );
        }
        None
    }
}

impl CustomTcpTransportConfig {
    /// True iff this device hosts a TCP listen socket. Single source
    /// for two converging gates: lib.rs's "pure-receiver still needs
    /// transport.h" early-return override and codegen.rs's "emit
    /// server field even with no client targets" template-context
    /// adjustment. Both call sites must agree, so the predicate lives
    /// here rather than being duplicated at each gate.
    pub fn hosts_server(&self) -> bool {
        self.listen.is_some()
    }
}

/// SOME/IP device-shared configuration (SCE_MESH.md §mesh-13).
///
/// `config:` points to the OEM-supplied `vsomeip.json`; `application_name`
/// matches one of `applications[*].name` inside it. `deny_unknown_fields`
/// catches typos like `applicaton_name:` at parse time.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SomeipTransportConfig {
    /// Path (relative to deploy.yaml) to the external vsomeip.json.
    pub config: Option<PathBuf>,
    /// Matches `applications[*].name` in vsomeip.json.
    pub application_name: Option<String>,
}

/// Ordering guarantee declared on a per-binding basis (SCE_MESH.md §mesh-10.6).
///
/// - `None` (default): the receiver sees envelopes in arrival order. This is
///   correct for transports that natively preserve per-sender FIFO (local,
///   shm, custom_tcp, SOME/IP over TCP) AND for authors who do not depend on
///   order across a UDP-backed route.
/// - `Required`: the route guarantees per-sender FIFO, either via the
///   transport's native order or via the runtime `OrderingBuffer` emitted
///   by the codegen. Topology rejects this value on transports whose
///   `ordering_representable` is `false` (CAN).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderingRequirement {
    #[default]
    None,
    Required,
}

impl OrderingRequirement {
    /// `true` when no runtime ordering action is requested. Used by the
    /// codegen and by `skip_serializing_if` so the default serializes out
    /// cleanly.
    pub fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }
}

/// How the Mesh core delivers a binding's envelopes, beyond what the
/// transport and the per-source rules give (docs/adr/0085, section 3.2).
///
/// `causal` is the only value: a binding without the key keeps the
/// per-source rules, the dedup window and the sequence buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryMode {
    /// The binding is a causal broadcast group: every change is delivered
    /// once, and only after every change in its causal context.
    Causal,
}

/// The most members a causal group's view holds: the bound of the
/// envelope's `causal_vector` (key 20, `stdlib/mesh/envelope.scxml`), whose
/// entries are one per replica of the view.
pub const MAX_CAUSAL_VIEW: usize = 64;

/// A causal binding's group (docs/adr/0085, sections 3.2 and 3.3): its name
/// and its initial view, epoch 0. Each entry of `view` names one instance
/// the deploy declares, as `<device>/<machine>`.
///
/// The key is `group:`, not `members:`, which keeps its one meaning (the
/// members of a DDS or Zenoh pool).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CausalGroupConfig {
    /// The group's name: every binding that names it declares one view.
    pub name: String,
    /// The initial view (epoch 0), in the order the deploy writes it.
    pub view: Vec<String>,
}

/// Default `gap_timeout_ms` applied when a machine omits the `ordering:`
/// section (SCE_MESH.md §mesh-10.6.1). 100 ms covers the Zenoh session-refresh
/// window and the SOME/IP retransmit envelope at 1 kHz sender rates. This
/// constant is the single source of truth — the C++ runtime no longer
/// hard-codes a fallback; every emitted router carries an explicit value.
pub const DEFAULT_GAP_TIMEOUT_MS: u64 = 100;

/// Default `tick_period_ms` applied when a machine omits the `ordering:`
/// section (SCE_MESH.md §mesh-10.6.1). One half of [`DEFAULT_GAP_TIMEOUT_MS`]
/// (Nyquist) so worst-case gap recovery latency is bounded by
/// `gap_timeout + tick_period`.
pub const DEFAULT_TICK_PERIOD_MS: u64 = 50;

/// Default `window_size` applied when a machine omits the `dedup:`
/// section — SCE_MESH.md §mesh-10.5 states the size as "configurable;
/// default 256 entries", and this constant is the single source of that
/// default. The C++ runtime carries no fallback: every emitted router
/// instantiates `DedupRouterT<N>` with an explicit N.
pub const DEFAULT_DEDUP_WINDOW_SIZE: usize = 256;

/// Per-machine duplicate-suppression window (SCE_MESH.md §mesh-10.5).
///
/// The window is per (receiver, sender) pair: a receiver holds one
/// window per envelope source, each remembering the last `window_size`
/// envelope ids from that sender. An envelope whose id is still in the
/// window is dropped; one that has aged out is admitted again, which is
/// why the size is a deployment property rather than a constant — it has
/// to span the transport's retransmit horizon at the sender's rate.
///
/// Cost of raising it, both linear in `window_size`: 16 bytes of memory
/// per entry per sender, and one comparison per entry on every inbound
/// envelope (the runtime scans the ring). At the default 256 that is
/// 4 KiB and 256 comparisons per sender.
///
/// Reaches codegen as the `DedupRouterT<N>` template argument, so the
/// value is fixed at build time; there is no runtime resize.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DedupConfig {
    /// Number of recently-seen envelope ids retained per sender.
    pub window_size: usize,
}

impl DedupConfig {
    /// Window applied when a machine omits the `dedup:` section.
    pub const fn default_const() -> Self {
        Self {
            window_size: DEFAULT_DEDUP_WINDOW_SIZE,
        }
    }

    /// Validate the declared size. Returns the rejection reason without
    /// the machine name — the caller wraps it into
    /// [`DeployError::InvalidDedupWindow`].
    ///
    /// Zero is rejected because it is not a small window but *no* window:
    /// every duplicate the §mesh-10.5 layer exists to suppress would be
    /// admitted, while the deployment still reads as having duplicate
    /// suppression configured. There is deliberately no ceiling below the
    /// representable one — the cost of a large window is linear and
    /// stated, and any smaller ceiling would be a guess at someone's
    /// sender rate. The representable one is `u32::MAX`: the rule every
    /// host core runs (`stdlib/mesh/dedup_admit.scxml`) takes the window as
    /// a `uint32`, so a larger value is one no core could be handed.
    fn validation_error(&self) -> Option<String> {
        if self.window_size == 0 {
            return Some(
                "window_size must be greater than zero — a zero-length window admits \
                 every duplicate, which is not a narrow filter but no filter. Omit the \
                 `dedup:` section to take the default of 256 entries."
                    .to_string(),
            );
        }
        if u32::try_from(self.window_size).is_err() {
            return Some(format!(
                "window_size ({}) exceeds {} — the §mesh-10.5 rule every Mesh core \
                 runs takes the window as a uint32",
                self.window_size,
                u32::MAX,
            ));
        }
        None
    }
}

/// Per-machine ordering buffer timings (SCE_MESH.md §mesh-10.6.1).
///
/// Both fields are required when the `ordering:` section is present —
/// no field-level default. Authors who want one knob accept both
/// [`DEFAULT_GAP_TIMEOUT_MS`] / [`DEFAULT_TICK_PERIOD_MS`] by omitting
/// the section entirely; partial overrides are rejected at parse time
/// to keep the deploy.yaml ↔ runtime mapping unambiguous.
///
/// The `ordering:` section configures HOW the per-machine ordering
/// buffer behaves (timing constants); it is independent of any
/// per-binding `ordering: required` declaration which controls
/// WHETHER the buffer activates for a given route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OrderingTimings {
    /// Worst-case wait before fast-forwarding past a missing sequence
    /// number. SCE_MESH.md §mesh-10.6.4 — the receiver buffer drains contiguous
    /// envelopes and emits `ORDERING_GAP` on timeout.
    pub gap_timeout_ms: u64,
    /// Cadence at which the generated router drives `OrderingBuffer::tick`
    /// (SCE_MESH.md §mesh-10.6.4). Must be strictly less than
    /// [`Self::gap_timeout_ms`] so a single missed sequence is detected
    /// within `gap_timeout + tick_period`.
    pub tick_period_ms: u64,
}

impl OrderingTimings {
    /// Default timings applied when a machine omits the `ordering:` section.
    pub const fn default_const() -> Self {
        Self {
            gap_timeout_ms: DEFAULT_GAP_TIMEOUT_MS,
            tick_period_ms: DEFAULT_TICK_PERIOD_MS,
        }
    }

    /// Validate constraints common to every machine that declares an
    /// `ordering:` section. Returns the rejection reason without the
    /// machine name — the caller wraps this into
    /// [`DeployError::InvalidOrderingTimings`].
    fn validation_error(&self) -> Option<String> {
        if self.gap_timeout_ms == 0 {
            return Some("gap_timeout_ms must be greater than zero".to_string());
        }
        if self.tick_period_ms == 0 {
            return Some("tick_period_ms must be greater than zero".to_string());
        }
        if self.tick_period_ms >= self.gap_timeout_ms {
            return Some(format!(
                "tick_period_ms ({}) must be strictly less than gap_timeout_ms ({}) \
                 so a missed sequence is detected within `gap_timeout + tick_period`",
                self.tick_period_ms, self.gap_timeout_ms,
            ));
        }
        // `tick_period_ms < gap_timeout_ms` holds by now, so bounding the
        // timeout bounds both.
        if self.gap_timeout_ms > MAX_MESH_MILLIS {
            return Some(format!(
                "gap_timeout_ms ({}) exceeds {MAX_MESH_MILLIS} — every Mesh core \
                 counts milliseconds in a signed 64-bit integer",
                self.gap_timeout_ms,
            ));
        }
        None
    }
}

impl Default for OrderingTimings {
    fn default() -> Self {
        Self::default_const()
    }
}

/// Minimum `lease_ms` accepted in a `liveliness:` section.
///
/// SCE Mesh §mesh-16.7 row 8 (`PEER_PARTITIONED`) couples peer-failure
/// detection latency to Zenoh's own keepalive cadence. Values below
/// this floor race the router's own internal heartbeat and generate
/// spurious DELETE/PUT churn, so parse-time rejection is preferred
/// over runtime misbehaviour. Matches the Nyquist-style floor the
/// plan memo locked.
pub const MIN_LIVELINESS_LEASE_MS: u64 = 100;

/// Minimum `response_deadline_ms` accepted in a `server:` section.
///
/// SCE Mesh §mesh-9.5 server response deadline: values below this
/// floor are almost certainly typos — even a trivial engine macrostep
/// usually takes longer than 10 ms, so a sub-floor value would expire
/// every inbound request before the engine can respond. Parse-time
/// rejection surfaces the mistake at the offending deploy.yaml line
/// rather than a silent runtime cleanup cascade.
pub const MIN_SERVER_RESPONSE_DEADLINE_MS: u64 = 10;

/// Per-machine Zenoh liveliness configuration (SCE Mesh §mesh-16.7 row 8).
///
/// Opt-in: absent section ⇒ no liveliness token declared, no
/// subscriber installed, zero generated code — matches the
/// [`OrderingTimings`] convention so authors pay only for what they
/// declare. Section present ⇒ the field is required and validated
/// (`lease_ms >= MIN_LIVELINESS_LEASE_MS`) at parse time so a bad
/// value cannot reach the generated router.
///
/// **Transport compat**: the declaring machine must also carry at
/// least one Zenoh binding or server; [`validate_liveliness`] enforces
/// this at parse time. The codegen template emits liveliness
/// primitives only when `"zenoh_keyexpr" in transport_types`, so a SomeIP-only
/// (or binding-less) machine declaring `liveliness:` without that gate
/// would compile but never raise the `error.communication` signal its
/// required handler awaits (`feedback_silently_broken_hooks`). SomeIP
/// per-partition liveness is tracked as a separate §mesh-16.9 E2/F
/// sub-landing — see SCE_MESH.md §mesh-16.4 for the deferral rationale.
///
/// `lease_ms` is the keepalive cadence negotiated with the Zenoh
/// router — the application-side bound on DELETE-sample latency
/// when a peer drops. SCXML authors who need peer-failure detection
/// to raise `error.communication` (reason `PEER_PARTITIONED`)
/// within a bounded window declare this section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LivelinessConfig {
    /// Keepalive cadence in milliseconds. Must be `>= MIN_LIVELINESS_LEASE_MS`.
    /// Worst-case PEER_PARTITIONED latency is `lease_ms` plus a small
    /// Zenoh-internal jitter (typically <50 ms on loopback).
    pub lease_ms: u64,
}

impl LivelinessConfig {
    /// Validate the constraint. Returns the rejection reason without
    /// the machine name — the caller wraps this into
    /// [`DeployError::InvalidLiveliness`].
    fn validation_error(&self) -> Option<String> {
        if self.lease_ms < MIN_LIVELINESS_LEASE_MS {
            return Some(format!(
                "lease_ms ({}) must be >= {} ms — values below this floor race \
                 Zenoh's own keepalive and generate spurious DELETE/PUT churn",
                self.lease_ms, MIN_LIVELINESS_LEASE_MS,
            ));
        }
        None
    }
}

/// Minimum `max_pending_per_target` accepted in an `outbound_buffer:`
/// section.
///
/// SCE Mesh §mesh-10.10 (`OutboundBuffer`): a buffer with capacity zero is
/// semantically equivalent to the pre-§mesh-10.10 "silently drop if not
/// ready" behaviour — it cannot hold anything. Rejecting zero at parse
/// time surfaces the mistake at the offending deploy.yaml line rather
/// than generating a router that compiles but cannot honour the §mesh-10.7
/// contract. Values of one or above are accepted regardless of
/// perceived "too small" judgement: a single-slot buffer is a
/// legitimate test-harness shape (one in-flight envelope during
/// readiness gating).
pub const MIN_OUTBOUND_BUFFER_MAX_PENDING: u32 = 1;

/// Per-machine outbound readiness-gated buffer (SCE Mesh §mesh-10.10).
///
/// Opt-in: absent section ⇒ no buffer emitted; every outbound send
/// goes straight to the transport and any pre-readiness send is
/// silently lost per the pre-§mesh-10.10 behaviour. Section present ⇒ the
/// generated router declares an `OutboundBuffer` per opt-in target
/// (SOME/IP targets and Zenoh PUT-pattern targets), wires the
/// transport's readiness callback, and drains buffered envelopes on
/// the 0→1 ready transition.
///
/// Two bounds, on independent axes: `max_pending_per_target` caps how
/// many envelopes may wait, `max_age_ms` caps how long one may wait and
/// still be worth sending. A slow peer fills the queue; an absent peer
/// that returns leaves a queue describing a world that has moved on, and
/// only the age bound answers the second case. The remaining grammar
/// extension (`overflow: drop_oldest`) is a policy choice on the
/// capacity axis and stays deferred.
///
/// Validation rejects zero on both fields at parse time — each would
/// discard everything while still reading as "buffering configured".
/// See [`MIN_OUTBOUND_BUFFER_MAX_PENDING`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OutboundBufferConfig {
    /// Maximum number of envelopes buffered per opt-in target before
    /// overflow raises `error.communication` with reason
    /// `BACKPRESSURE_DROP` (§mesh-16.7 row 9) and drops the newest. Must
    /// be `>= MIN_OUTBOUND_BUFFER_MAX_PENDING`.
    pub max_pending_per_target: u32,
    /// Maximum time an envelope may wait for peer readiness before the
    /// drain discards it instead of dispatching, raising
    /// `error.communication` with reason `OUTBOUND_STALE_DROP`
    /// (§mesh-16.7 row 15). Absent ⇒ no age bound: a returning peer
    /// receives everything held, which is the pre-existing behaviour.
    ///
    /// Checked at drain rather than on a timer — an envelope's
    /// staleness only becomes a decision at the moment it would be
    /// sent, so a timer would spend a thread reaching the same answer.
    ///
    /// Deliberately unbounded above: a staleness horizon is a property
    /// of what the events mean (a brake command is stale in
    /// milliseconds, a configuration push is not stale in an hour), so
    /// any ceiling here would be a guess at that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_age_ms: Option<u64>,
}

impl OutboundBufferConfig {
    /// Validate the constraint. Returns the rejection reason without
    /// the machine name — the caller wraps this into
    /// [`DeployError::InvalidOutboundBuffer`].
    fn validation_error(&self) -> Option<String> {
        if self.max_pending_per_target < MIN_OUTBOUND_BUFFER_MAX_PENDING {
            return Some(format!(
                "max_pending_per_target ({}) must be >= {} — a zero-capacity \
                 buffer cannot hold any envelope, which is indistinguishable \
                 from the pre-§10.10 silent-drop behaviour; omit the section \
                 entirely to opt out of buffering instead",
                self.max_pending_per_target, MIN_OUTBOUND_BUFFER_MAX_PENDING,
            ));
        }
        if self.max_age_ms == Some(0) {
            return Some(
                "max_age_ms must be greater than zero — a zero age bound discards \
                 every buffered envelope at drain, which is indistinguishable from \
                 not buffering at all; omit the field to hold envelopes without an \
                 age bound, or omit the whole section to opt out of buffering"
                    .to_string(),
            );
        }
        if let Some(age) = self.max_age_ms.filter(|age| *age > MAX_MESH_MILLIS) {
            return Some(format!(
                "max_age_ms ({age}) exceeds {MAX_MESH_MILLIS} — every Mesh core \
                 counts milliseconds in a signed 64-bit integer, so a longer bound \
                 has no value any core could compare an age against; omit the \
                 field to hold envelopes without an age bound"
            ));
        }
        None
    }
}

/// The longest duration, in milliseconds, a deploy.yaml timing field may
/// name. Every Mesh core counts time as signed 64-bit milliseconds — the
/// C++ router's `std::chrono::milliseconds`, and the `i64` / `Long` clock
/// the generated `sce:std/mesh` rules take on every host core — so a
/// larger value is one no core can represent. The fields stay unbounded
/// below this on purpose (see [`OutboundBufferConfig::max_age_ms`]).
pub const MAX_MESH_MILLIS: u64 = i64::MAX as u64;

/// The most bytes the key of a keyed pool's session may hold
/// (SCE_MESH.md section 14.4, "Keyed session pool"): the bound a `string[N]`
/// key field may state at most, and the bound of a key a pool reads from a
/// client's name. A key is what a session store indexes a saved session by,
/// so it is held to a size every store's index can carry.
pub const MAX_SESSION_KEY_BYTES: u32 = 256;

/// A machine's `sessions:` section: the machine is served by a host core as a
/// pool of sessions, one per key, each kept in the host's session store while
/// it is out of memory (SCE_MESH.md section 14.4, "Keyed session pool";
/// docs/adr/0107, decision D3).
///
/// ```yaml
/// sessions:
///   key_from: data.room      # or `client`, or `none` for one session
///   idle_ms: 60000
///   max_live: 100000         # optional: sessions held in memory at most
///   max_inbox: 64            # optional: inputs waiting in one session's inbox
///   commit_delay_us: 0       # optional: how long a commit waits for more writes
///   position_from: data.after  # optional: where what it is asked carries a journal's position
///   tables: rows             # optional: its maps and sets kept by their rows in the store
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionsConfig {
    /// Where the key of an envelope is read: `data.<field>`, a top-level
    /// field of its data, which every request the machine serves carries, and
    /// every entry it follows and every event sent it by its name over the
    /// store;
    /// `client`, the name of the peer whose link it arrived on; or `none`,
    /// read from nowhere: the pool keeps one session, whose key is the empty
    /// key, and every input it takes is that session's (docs/adr/0114, D4).
    pub key_from: String,
    /// How long a session that has had no event and holds nothing pending
    /// stays in memory before it is saved and dropped, in milliseconds.
    pub idle_ms: u64,
    /// The most sessions the pool holds in memory (docs/adr/0109, D1): at it,
    /// the longest idle session that holds nothing pending is saved and
    /// dropped to make room, and when none can be, an input for a key not in
    /// memory is shed. At least 1.
    #[serde(default = "default_sessions_max_live")]
    pub max_live: u32,
    /// The most inputs that wait in one session's inbox (docs/adr/0109, D1):
    /// an envelope past it is shed. At least 1.
    #[serde(default = "default_sessions_max_inbox")]
    pub max_inbox: u32,
    /// How long, in microseconds, the pool's committer waits before it takes what was handed to
    /// it into one commit, so that writes arriving meanwhile join it (docs/adr/0109, D15;
    /// PostgreSQL's `commit_delay`). `0`, the default, waits for nothing: a commit takes what
    /// arrived while the one before it was written. At most [`MAX_COMMIT_DELAY_US`].
    #[serde(default)]
    pub commit_delay_us: u64,
    /// Where a request carries a position of the journals the pool follows (docs/adr/0116, D5):
    /// `data.<field>`, a top-level field of its data, a `uint64` or an `optional<uint64>` in
    /// each request that declares it, which an earlier answer told. The pool holds a request that
    /// carries a position in its session's inbox until its reader has taken in every entry at or
    /// below it, so that a decision is not made on what the session read before it (Pang et al.
    /// 2019, the zookie). An event a machine bound to it over the store sends it is read for the
    /// field and held in the same way (docs/adr/0116, "Amendment of 2026-12-25"). Absent for a
    /// pool that holds nothing it is asked; only on a machine that follows journals (`follows:`).
    #[serde(default)]
    pub position_from: Option<String>,
    /// How the store keeps the tables of a session, the `map` and `set` variables of the machine
    /// (docs/adr/0249, D1): `rows`, each by its rows, so that a write carries the rows its runs
    /// moved and not the whole tables. No table is named: the deployment may not have written the
    /// document. Absent, a session is kept whole. Only on a `sce-static` document that declares
    /// one, and only in a pool of a host core, whose store keeps rows.
    #[serde(default)]
    pub tables: Option<SessionTables>,
}

/// How a store keeps the tables of a session ([`SessionsConfig::tables`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionTables {
    /// `rows`: each table by its rows, beside the checkpoint that holds the rest of the session.
    Rows,
}

/// The longest `sessions.commit_delay_us` may be (docs/adr/0109, D15): a tenth of a second,
/// PostgreSQL's own bound on `commit_delay`. A wait longer than that holds every reply of the
/// pool for longer than a commit takes on any medium the store runs on.
pub const MAX_COMMIT_DELAY_US: u64 = 100_000;

/// `sessions.max_live` when the section sets none (docs/adr/0109, D1).
pub const DEFAULT_SESSIONS_MAX_LIVE: u32 = 100_000;

/// `sessions.max_inbox` when the section sets none (docs/adr/0109, D1).
pub const DEFAULT_SESSIONS_MAX_INBOX: u32 = 64;

fn default_sessions_max_live() -> u32 {
    DEFAULT_SESSIONS_MAX_LIVE
}

fn default_sessions_max_inbox() -> u32 {
    DEFAULT_SESSIONS_MAX_INBOX
}

/// Where [`SessionsConfig::key_from`] reads a session's key. Written for a
/// template as `{"source": "field", "field": <name>}`, `{"source": "client"}`
/// or `{"source": "one"}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "source", content = "field", rename_all = "snake_case")]
pub enum SessionKeySource {
    /// `data.<field>`: the top-level field of the envelope's data.
    Field(String),
    /// `client`: the name of the peer whose link the envelope arrived on.
    Client,
    /// `none`: no key is read. The pool keeps one session, whose key is the
    /// empty key, and every input it takes is that session's: an entry of each
    /// journal and observed stream it follows, and a request a client sends
    /// alike (docs/adr/0114, D4). A key read from an envelope is never empty,
    /// so the empty key is one no other source gives.
    One,
}

/// The field `text` names when it is `data.` followed by a field name: a letter or `_`, then
/// letters, digits or `_`.
fn data_field(text: &str) -> Option<String> {
    let field = text.strip_prefix("data.")?;
    let mut chars = field.chars();
    let leads = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    (leads && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')).then(|| field.to_string())
}

impl SessionsConfig {
    /// What `key_from` names, or why it names nothing: it is none of `client`,
    /// `none` and `data.` followed by a field name (a letter or `_`, then
    /// letters, digits or `_`). The reason is the one
    /// [`DeployError::InvalidSessions`] carries.
    pub fn key_source(&self) -> Result<SessionKeySource, String> {
        match self.key_from.as_str() {
            "client" => return Ok(SessionKeySource::Client),
            "none" => return Ok(SessionKeySource::One),
            _ => {}
        }
        if let Some(field) = data_field(&self.key_from) {
            return Ok(SessionKeySource::Field(field));
        }
        Err(format!(
            "`key_from` is '{}', which is none of `client`, `none` (one session) and \
             `data.<field>` naming one top-level field of a request's data (a letter or `_`, \
             then letters, digits or `_`)",
            self.key_from
        ))
    }

    /// The field `position_from` names (docs/adr/0116, D5), `None` when the section names none,
    /// or why it names nothing: it is not `data.` followed by a field name. The reason is the one
    /// [`DeployError::InvalidSessions`] carries.
    pub fn position_field(&self) -> Result<Option<String>, String> {
        let Some(position_from) = &self.position_from else {
            return Ok(None);
        };
        data_field(position_from).map(Some).ok_or_else(|| {
            format!(
                "`position_from` is '{position_from}', which is not `data.<field>` naming one \
                 top-level field of a request's data (a letter or `_`, then letters, digits or `_`)"
            )
        })
    }

    /// Why the section cannot be served, read off the section alone; the
    /// caller wraps it into [`DeployError::InvalidSessions`].
    fn validation_error(&self) -> Option<String> {
        let key = match self.key_source() {
            Ok(key) => key,
            Err(reason) => return Some(reason),
        };
        let position = match self.position_field() {
            Ok(position) => position,
            Err(reason) => return Some(reason),
        };
        if let Some(position) = position
            .as_ref()
            .filter(|position| matches!(&key, SessionKeySource::Field(key) if key == *position))
        {
            return Some(format!(
                "`position_from` names the field '{position}', which `key_from` names too: a \
                 request's key names its session and its position how far that session must have \
                 read, two values"
            ));
        }
        if self.idle_ms > MAX_MESH_MILLIS {
            return Some(format!(
                "`idle_ms` ({}) exceeds {MAX_MESH_MILLIS}, which no Mesh core can count to",
                self.idle_ms
            ));
        }
        if self.max_live == 0 {
            return Some(
                "`max_live` is 0: a pool that may hold no session in memory serves none"
                    .to_string(),
            );
        }
        if self.max_inbox == 0 {
            return Some(
                "`max_inbox` is 0: a session whose inbox holds nothing takes no input".to_string(),
            );
        }
        if self.commit_delay_us > MAX_COMMIT_DELAY_US {
            return Some(format!(
                "`commit_delay_us` ({}) exceeds {MAX_COMMIT_DELAY_US}: a commit that waits longer \
                 holds every reply of the pool past any medium's own commit",
                self.commit_delay_us
            ));
        }
        None
    }
}

/// Minimum `max_retries` accepted in a per-binding `retry:` section.
///
/// SCE Mesh §mesh-16.7 row 3 retry layer: `max_retries: 0` is semantically
/// equivalent to omitting the section — the retry wrapper would fast-fail
/// every dispatcher failure and SEND_FAILED would fire per Stage 1/2
/// behaviour. Rejecting zero at parse time surfaces the mistake at the
/// offending deploy.yaml line rather than emitting a no-op retry wrapper
/// that adds cost without benefit. Values of one or above are accepted
/// regardless of perceived "too small" judgement: `max_retries: 1`
/// (single retry) is a legitimate "give it exactly one more chance"
/// shape that some authors prefer over either extreme.
pub const MIN_RETRY_MAX_RETRIES: u32 = 1;

/// Per-binding retry policy (SCE Mesh §mesh-16.7 row 3 DELIVERY_EXHAUSTED).
///
/// Opt-in: absent section ⇒ no retry layer emitted; the OutboundBuffer's
/// dispatcher closure goes straight to the transport and any
/// `SendResult::failure()` raises SEND_FAILED per Stage 1/2 (terminal).
/// Section present ⇒ the generated router wraps the dispatcher in a
/// `RetryingDispatcher` configured with these values; transient
/// (`retryable=true`) failures are retried with exponential backoff up
/// to `max_retries` additional attempts, then DELIVERY_EXHAUSTED fires
/// with `attempts = max_retries + 1`. Terminal (`retryable=false`)
/// failures fast-fail with `attempts = 1`.
///
/// All timing fields are in milliseconds against
/// `std::chrono::steady_clock` (monotonic, immune to wall-clock jumps).
/// The runtime never re-reads the values after init() — they are
/// codegen-baked into the RetryingDispatcher ctor at deploy.yaml parse
/// time.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RetryPolicyConfig {
    /// Maximum number of ADDITIONAL attempts after the first failure.
    /// Total dispatch attempts before exhaustion = `max_retries + 1`.
    /// Must be `>= MIN_RETRY_MAX_RETRIES` (zero is rejected — omit the
    /// section to disable retries instead).
    pub max_retries: u32,

    /// Initial backoff before the first retry, in milliseconds.
    /// Subsequent backoffs apply `backoff_multiplier` (capped at
    /// `max_backoff_ms`). Default: 100ms.
    #[serde(default = "default_initial_backoff_ms")]
    pub initial_backoff_ms: u64,

    /// Multiplier applied to the previous backoff to compute the next
    /// (exponential growth). `1.0` ⇒ fixed-delay retries; `2.0` ⇒
    /// classic exponential backoff (each retry waits twice as long as
    /// the previous one). Must be `>= 1.0` — values below 1.0 would
    /// shrink backoff toward zero, defeating the purpose of retry
    /// pacing. Default: 2.0.
    #[serde(default = "default_backoff_multiplier")]
    pub backoff_multiplier: f64,

    /// Upper bound on a single backoff interval, in milliseconds.
    /// Caps the exponential growth so a long-running retry train
    /// doesn't escalate to minute-scale delays. Must be
    /// `>= initial_backoff_ms`. Default: 5000ms.
    #[serde(default = "default_max_backoff_ms")]
    pub max_backoff_ms: u64,

    /// ±N% randomized jitter applied to each computed backoff interval
    /// (thundering-herd mitigation). `0` ⇒ deterministic backoff;
    /// `100` ⇒ each interval randomly chosen in `[0, 2*computed]`.
    /// Must be `<= 100`. Default: 10.
    #[serde(default = "default_backoff_jitter_pct")]
    pub backoff_jitter_pct: u32,
}

/// Per-binding authorization policy (SCE Mesh §mesh-16.7 row 10 UNAUTHORIZED).
///
/// Opt-in: absent section ⇒ no auth layer emitted; transport-level
/// rejection (Zenoh `ZException` on `Session::open`, SOME/IP
/// `register_availability_handler(false)`) routes through the existing
/// row 1 TRANSPORT_UNAVAILABLE / row 8 PEER_PARTITIONED classifications.
/// Section present ⇒ the generated router observes the transport's
/// rejection signal and classifies a known-auth-fail subset (Zenoh
/// `ZException::what()` containing certificate/tls/auth tokens; SOME/IP
/// SD denial code) as UNAUTHORIZED row 10 instead of the generic
/// row 1 / row 8.
///
/// Per-target granularity (Q1 = (b)): mirrors `RetryPolicyConfig`'s
/// per-binding shape so each outbound target can pin a distinct peer
/// fingerprint without dragging the whole binary into one trust
/// boundary.
///
/// One-shot semantics (Q5 = one-shot per (binary-startup, target)):
/// after UNAUTHORIZED fires for a target, the OutboundBuffer's
/// `ready_` stays false; outbound envelopes accumulate up to
/// `max_pending_per_target` and drop with BACKPRESSURE_DROP (row 9).
/// The author's `error.communication` transition is the cleanup
/// boundary; operator must restart the binary to re-trust.
///
/// Per-transport applicability (auth = mTLS-style peer pinning, wired
/// per transport binding):
/// * `zenoh_keyexpr` — `peer_fingerprint` pins the peer cert; failed handshake
///   classifies on `ZException::what()` text.
/// * `someip` — `sd_denied_classifies_as_unauthorized: true` opts in
///   to classifying SOMEIP SD denial as UNAUTHORIZED instead of
///   PEER_PARTITIONED.
/// * `custom_tcp` / `shm` — rejected at parse time: no auth wiring is
///   defined for these transports. The validator surfaces a clear error message
///   pointing authors at zenoh_keyexpr / someip.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AuthPolicyConfig {
    /// Opt-in flag. Absent / `false` ⇒ no auth layer emitted (defaults
    /// apply). `true` ⇒ transport-specific auth wiring kicks in; the
    /// other fields below become honoured per-transport.
    #[serde(default)]
    pub required: bool,

    /// SHA-256 peer-certificate fingerprint (`"sha256:<hex>"`). For
    /// `zenoh_keyexpr` bindings: pinned against the peer's TLS handshake cert
    /// chain. Required when `required: true` AND `transport == "zenoh_keyexpr"`.
    /// Format validation at parse time: literal `"sha256:"` prefix
    /// followed by 64 lowercase hex characters (the SHA-256 digest
    /// length). Other transports must omit this field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peer_fingerprint: Option<String>,

    /// For `someip` bindings only: when `register_availability_handler`
    /// reports `is_available=false`, classify as row 10 UNAUTHORIZED
    /// (vs the row 8 PEER_PARTITIONED default). The SOMEIP wire
    /// protocol does not surface a distinct auth-vs-network failure
    /// signal — this flag is the author's contract with the SD
    /// responder ("an availability=false event after I requested
    /// service IS an auth denial in my deployment"). Required when
    /// `required: true` AND `transport == "someip"`; ignored for other
    /// transports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sd_denied_classifies_as_unauthorized: Option<bool>,
}

impl AuthPolicyConfig {
    /// Validate the constraints (independent of transport — the caller
    /// supplies the transport-specific applicability check separately).
    /// Returns the rejection reason without the machine / target name;
    /// the caller wraps this into [`DeployError::InvalidAuthPolicy`].
    fn validation_error(&self, transport: &str) -> Option<String> {
        if !self.required {
            // `required: false` (or omitted) ⇒ all other fields are
            // ignored; presence of `peer_fingerprint` /
            // `sd_denied_classifies_as_unauthorized` alongside
            // `required: false` is a likely authoring mistake (the
            // values would be silently ignored at codegen time).
            if self.peer_fingerprint.is_some()
                || self.sd_denied_classifies_as_unauthorized.is_some()
            {
                return Some(
                    "`auth: { required: false }` cannot carry `peer_fingerprint` or \
                     `sd_denied_classifies_as_unauthorized` — those fields are only \
                     honoured when `required: true`. Either set `required: true` or \
                     drop the ignored fields"
                        .to_string(),
                );
            }
            return None;
        }
        match transport {
            "zenoh_keyexpr" => {
                let fp = match &self.peer_fingerprint {
                    Some(s) => s,
                    None => {
                        return Some(
                            "zenoh_keyexpr `auth: { required: true }` requires `peer_fingerprint: \"sha256:<64-hex>\"` — \
                             without a pinned cert digest there is nothing to authorize against. \
                             Either pin the peer fingerprint or set `required: false`"
                                .to_string(),
                        );
                    }
                };
                if let Some(reason) = validate_sha256_fingerprint(fp) {
                    return Some(reason);
                }
                if self.sd_denied_classifies_as_unauthorized.is_some() {
                    return Some(
                        "zenoh_keyexpr `auth:` block must not declare \
                         `sd_denied_classifies_as_unauthorized` — that field is \
                         SOMEIP-specific"
                            .to_string(),
                    );
                }
                None
            }
            "someip" => {
                let opt_in = self.sd_denied_classifies_as_unauthorized.unwrap_or(false);
                if !opt_in {
                    return Some(
                        "someip `auth: { required: true }` requires \
                         `sd_denied_classifies_as_unauthorized: true` — without \
                         opting in to SD-denial classification, the SOMEIP availability \
                         handler cannot distinguish row 8 PEER_PARTITIONED from row 10 \
                         UNAUTHORIZED. Either set the flag or set `required: false`"
                            .to_string(),
                    );
                }
                if self.peer_fingerprint.is_some() {
                    return Some(
                        "someip `auth:` block must not declare `peer_fingerprint` — \
                         that field is zenoh_keyexpr-specific (TLS handshake cert pinning). \
                         SOMEIP authorization is delegated to the SD responder; this \
                         binding observes the SD denial code, not a cert chain"
                            .to_string(),
                    );
                }
                None
            }
            other => Some(format!(
                "transport '{}' does not support §16.7 row 10 UNAUTHORIZED in this release — \
                 only `zenoh_keyexpr` (mTLS cert pinning) and `someip` (SD denial classification) \
                 are wired. Either move the binding to a supported transport or set \
                 `required: false`",
                other,
            )),
        }
    }
}

/// Validate that a string matches the `sha256:<64-hex>` literal shape.
/// Returns the rejection reason on failure, `None` on success.
fn validate_sha256_fingerprint(fp: &str) -> Option<String> {
    const PREFIX: &str = "sha256:";
    let hex_part = match fp.strip_prefix(PREFIX) {
        Some(s) => s,
        None => {
            return Some(format!(
                "peer_fingerprint ({:?}) must start with the literal prefix `sha256:` — \
                 SCE Mesh §16.7 row 10 pins SHA-256 digests only in this release",
                fp,
            ));
        }
    };
    if hex_part.len() != 64 {
        return Some(format!(
            "peer_fingerprint hex portion ({:?}) must be exactly 64 lowercase hex characters \
             (SHA-256 digest length); observed length {}",
            hex_part,
            hex_part.len(),
        ));
    }
    if !hex_part
        .bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Some(format!(
            "peer_fingerprint hex portion ({:?}) must contain only lowercase hex characters \
             (`[0-9a-f]`) — uppercase hex and non-hex bytes are rejected for byte-for-byte \
             canonical-form pinning",
            hex_part,
        ));
    }
    None
}

fn default_initial_backoff_ms() -> u64 {
    100
}

fn default_backoff_multiplier() -> f64 {
    2.0
}

fn default_max_backoff_ms() -> u64 {
    5000
}

fn default_backoff_jitter_pct() -> u32 {
    10
}

impl RetryPolicyConfig {
    /// Validate the constraints. Returns the rejection reason without
    /// the machine / target name — the caller wraps this into
    /// [`DeployError::InvalidRetryPolicy`].
    fn validation_error(&self) -> Option<String> {
        if self.max_retries < MIN_RETRY_MAX_RETRIES {
            return Some(format!(
                "max_retries ({}) must be >= {} — a zero-retry policy is \
                 semantically equivalent to omitting the section (the \
                 dispatcher would fast-fail every failure and SEND_FAILED \
                 would fire per Stage 1/2 behaviour); omit the section \
                 entirely to opt out of retries instead",
                self.max_retries, MIN_RETRY_MAX_RETRIES,
            ));
        }
        if self.initial_backoff_ms == 0 {
            return Some(
                "initial_backoff_ms must be > 0 — a zero-delay retry would \
                 hammer the failing transport at the engine-tick cadence, \
                 defeating the purpose of pacing"
                    .to_string(),
            );
        }
        // NaN-safe: partial_cmp returns None on NaN; only
        // Greater/Equal pass the >= 1.0 check. The explicit Ordering
        // match makes the NaN handling visible at the call site
        // instead of hiding it behind `!(x >= 1.0)` inverted-compare.
        use std::cmp::Ordering;
        let backoff_ok = matches!(
            self.backoff_multiplier.partial_cmp(&1.0),
            Some(Ordering::Greater | Ordering::Equal)
        );
        if !backoff_ok {
            return Some(format!(
                "backoff_multiplier ({}) must be >= 1.0 — sub-unit \
                 multipliers shrink backoff toward zero across retries, \
                 defeating exponential pacing",
                self.backoff_multiplier,
            ));
        }
        if self.max_backoff_ms < self.initial_backoff_ms {
            return Some(format!(
                "max_backoff_ms ({}) must be >= initial_backoff_ms ({}) — \
                 the cap cannot be smaller than the first interval",
                self.max_backoff_ms, self.initial_backoff_ms,
            ));
        }
        // `initial_backoff_ms <= max_backoff_ms` holds by now, so bounding
        // the cap bounds both.
        if self.max_backoff_ms > MAX_MESH_MILLIS {
            return Some(format!(
                "max_backoff_ms ({}) exceeds {MAX_MESH_MILLIS} — every Mesh core \
                 counts milliseconds in a signed 64-bit integer, so a longer \
                 interval has no value any core could wait for",
                self.max_backoff_ms,
            ));
        }
        if self.backoff_jitter_pct > 100 {
            return Some(format!(
                "backoff_jitter_pct ({}) must be <= 100 — values above \
                 100 would invert the jitter range (negative backoffs)",
                self.backoff_jitter_pct,
            ));
        }
        None
    }
}

/// Zenoh session mode.
///
/// Typed at parse time so an invalid value (typo, wrong case) fails the
/// build rather than being silently forwarded to the runtime. `serde`
/// rejects any value outside the three variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ZenohMode {
    // §mesh-15.4: the deployment topology is exactly these three roles, so the
    // set is closed here rather than passed through as a string — a vehicle
    // network mixes peers with a router+client gateway, and a typo that
    // silently degraded a gateway to a peer would partition the mesh.
    /// Peer-to-peer: each node publishes and forwards.
    Peer,
    /// Client: connects to a router/peer, does not forward.
    Client,
    /// Router: relays messages between peers/clients.
    Router,
}

impl std::fmt::Display for ZenohMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Peer => write!(f, "peer"),
            Self::Client => write!(f, "client"),
            Self::Router => write!(f, "router"),
        }
    }
}

/// What a deployment says of one place of a machine, a variable or the payload of an
/// event (docs/adr/0086, section 16.1, item 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaceConfig {
    /// The storage that holds what the place holds.
    pub storage: PlaceStorage,
}

/// The storage a deployment chooses for one place (docs/adr/0086, sections 16.1 and
/// 16.12): over the bound of the place's type, which neither changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlaceStorage {
    /// The machine itself, with room for the bound.
    Fixed,
    /// The heap, allocated as the place is filled, up to the bound.
    Grown,
}

/// Machine-level configuration (one state machine instance).
///
/// `deny_unknown_fields` catches typos like `soruce:` at parse time.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MachineConfig {
    /// SCXML source path, relative to the deploy.yaml file.
    /// Required for event coverage validation: every receiver referenced
    /// by a `<send target="#X"/>` must declare its source so the analyzer
    /// can read its `<transition event="...">` set.
    ///
    /// Trust boundary: deploy.yaml is part of the build configuration and
    /// is trusted. Absolute paths are rejected as a portability signal,
    /// not a security gate. `..` is permitted for legitimate cross-directory
    /// layouts (e.g., `../shared/motor.scxml`).
    ///
    /// Exactly one of `source` and [`Self::invoked_by`] is written
    /// ([`validate_child_entries`]): a machine the host starts names its
    /// document, and a child session names the `<invoke>` that starts it,
    /// whose document is the child's. Read it through
    /// [`Self::source_path`].
    #[serde(default)]
    pub source: Option<String>,
    /// The `<invoke>` that starts this machine as a child session of another
    /// machine of the deployment (SCE_MESH.md, "Child Sessions in Mesh";
    /// docs/adr/0043): the parent, and the literal id of its `<invoke>`.
    /// The entry's key is the child's name on the network, as for any
    /// machine. Absent for a machine the host starts.
    #[serde(default)]
    pub invoked_by: Option<InvokedBy>,
    /// Target ID → transport binding. Keys are SCXML `<send target="...">`
    /// values (e.g. "#motor"), typed as `TargetId` so the domain model stays
    /// stringly-free past the deploy.yaml boundary.
    #[serde(default)]
    pub bindings: HashMap<TargetId, BindingConfig>,
    /// Machine-lifetime subscriptions (SCE_MESH.md §mesh-13). Subscribe on
    /// engine init, unsubscribe on engine shutdown. Each entry names an
    /// event to subscribe to and the source target that hosts the
    /// publisher.
    ///
    /// ```yaml
    /// subscriptions:
    ///   - event: event.notification.vehicle_speed
    ///     source: "#chassis"
    /// ```
    #[serde(default)]
    pub subscriptions: Vec<SubscriptionConfig>,
    /// Server-side transport registration (SCE_MESH.md §mesh-13 Session E).
    ///
    /// Declares that this machine acts as a transport-native server: it
    /// receives inbound RPC requests through the transport layer and
    /// sends responses back via the transport's reply mechanism (SOME/IP
    /// `create_response` + `app.send`, Zenoh `Query::reply`).
    ///
    /// Server detection is dual-source:
    ///   - SCXML model inference tells WHAT the machine serves (transitions
    ///     on `service.request.X` paired with sends of `service.response.X`)
    ///   - This section tells HOW: transport type, service identity, per-event
    ///     method IDs (SOME/IP) or key expression (Zenoh)
    ///
    /// ```yaml
    /// server:
    ///   transport: someip
    ///   service: motor_control
    ///   events:
    ///     "service.request.compute_force":
    ///       method: compute_force
    /// ```
    #[serde(default)]
    pub server: Option<ServerConfig>,
    /// Per-machine ordering buffer timings (SCE_MESH.md §mesh-10.6.1). Absent
    /// section ⇒ [`OrderingTimings::default_const`] (100 ms /
    /// 50 ms). Section present ⇒ both fields are required and validated
    /// (positive, Nyquist) at parse time. The values are emitted directly
    /// into the generated router; no fallback exists below the deploy
    /// layer.
    #[serde(default)]
    pub ordering: Option<OrderingTimings>,
    /// Per-machine duplicate-suppression window (SCE_MESH.md §mesh-10.5).
    /// Absent section ⇒ [`DedupConfig::default_const`] (256 entries).
    /// Section present ⇒ `window_size` is required and validated
    /// (non-zero) at parse time. The value is emitted as the
    /// `DedupRouterT<N>` template argument; no fallback exists below the
    /// deploy layer.
    #[serde(default)]
    pub dedup: Option<DedupConfig>,
    /// Per-machine Zenoh liveliness configuration (SCE Mesh §mesh-16.7 row 8).
    /// Absent section ⇒ no liveliness token declared and no subscriber
    /// installed; the generated router emits zero liveliness code.
    /// Section present ⇒ `lease_ms` is required and validated at parse
    /// time. Opt-in by design — see [`LivelinessConfig`].
    #[serde(default)]
    pub liveliness: Option<LivelinessConfig>,
    /// Per-machine outbound buffer for readiness-gated send paths
    /// (SCE Mesh §mesh-10.10). Absent section ⇒ no buffer emitted; outbound
    /// sends go straight to the transport and any pre-readiness send
    /// is silently lost (SOME/IP before `offer_service`, Zenoh PUT
    /// before any subscriber declares). Section present ⇒ opt-in
    /// targets route through `OutboundBuffer::admit`, the transport's
    /// native readiness primitive feeds `markReady` / `markNotReady`,
    /// and overflow raises `error.communication` with reason
    /// `BACKPRESSURE_DROP` (§mesh-16.7 row 9). See [`OutboundBufferConfig`].
    #[serde(default)]
    pub outbound_buffer: Option<OutboundBufferConfig>,
    /// The machine served as a pool of sessions, one per key, by a host core
    /// (SCE_MESH.md section 14.4, "Keyed session pool"). Absent ⇒ the machine
    /// is one session, as every machine is. Present ⇒ checked against the
    /// deployment at parse time by [`validate_sessions`], and against the
    /// machine's document when it is generated by
    /// [`crate::mesh::topology::resolve_keyed_pool`].
    #[serde(default)]
    pub sessions: Option<SessionsConfig>,
    /// Whether the machine runs as an open set of instances
    /// (docs/adr/0113, D1): any number of copies of it run, each an instance,
    /// and a sender of the machine is the pair (machine, instance). Written
    /// once, on the machine that is many, so the two sides of a binding cannot
    /// disagree. Checked against the deployment at parse time by
    /// [`validate_instances`].
    ///
    /// Private, so that every reader asks [`Self::is_open`].
    #[serde(default)]
    instances: Option<Instances>,
    /// The terms a server holds the instances of this open machine to
    /// (docs/adr/0113, D4 and D6): `members: { lease_ms, provisional_ms,
    /// max_instances }`, each written by the deployment, none defaulted.
    /// Required beside `instances: open` and refused on any other machine, by
    /// [`validate_instances`].
    #[serde(default)]
    pub members: Option<MembersConfig>,
    /// The machine's sessions keep a journal of the facts they say
    /// (docs/adr/0114, D1): a document of the pool makes an entry with
    /// `<send type="sce:journal">`, and the write that keeps a session's
    /// checkpoint appends the entries its macrosteps made to the session's
    /// stream, so an entry exists exactly when the state that made it does.
    /// Only a keyed pool (`sessions:`) keeps one, since a stream is a session
    /// (D2). Checked against the deployment at parse time by
    /// [`validate_journal`], and against the machine's document where it is
    /// generated.
    #[serde(default)]
    pub journal: bool,
    /// The journals the machine's sessions follow (docs/adr/0114, D4): each a
    /// machine of the deployment that keeps one (`journal: true`), or an
    /// observed stream of [`DeployConfig::streams`]. The pool delivers each
    /// entry, in order, as an external event of the entry's name to the
    /// session `sessions.key_from` names for it, the pool's one session when
    /// it is `none`, and the session keeps the
    /// position it has taken in of each journal in its checkpoint. Checked by
    /// [`validate_journal`].
    #[serde(default)]
    pub follows: Vec<String>,
    /// The values of the machine's document that clients may subscribe to
    /// (docs/adr/0152, D1), each with its audience, as
    /// [`crate::mesh::subscribable`] reads them; `None` where the key is not
    /// written. Checked against the deployment at parse time by
    /// [`crate::mesh::subscribable::validate`].
    #[serde(default)]
    pub subscribable: Option<Vec<crate::mesh::subscribable::SubscribableConfig>>,
    /// The views of the machine's document whose pages its host answers requests
    /// for (docs/adr/0194, D7), as [`crate::mesh::readable`] reads them; `None`
    /// where the key is not written. Checked against the deployment at parse time
    /// by [`crate::mesh::readable::validate`].
    #[serde(default)]
    pub readable: Option<Vec<crate::mesh::readable::ReadableConfig>>,
    /// The values the machine's deployment supplies (docs/adr/0109, D12), by
    /// the id of the `<data sce:from="deployment">` that declares each in the
    /// machine's document. Checked against the document's declarations when
    /// the machine is generated with this deployment
    /// ([`crate::mesh::deploy_config::check_machine_config`]): a value the
    /// document declares and this leaves out, a key it does not declare, and a
    /// value that is no value of its type by the type's payload schema are
    /// each refused. The build writes what it accepted as the JSON the
    /// machine's generated reader reads at start.
    ///
    /// ```yaml
    /// machines:
    ///   calendar:
    ///     source: calendar.scxml
    ///     config:
    ///       limits: { max_rows: 200, label: "main" }
    ///       hosts: [ "a.example", "b.example" ]
    /// ```
    ///
    /// At most one of `config` and [`Self::config_file`] is written
    /// ([`validate_machine_config_sources`]).
    #[serde(default)]
    pub config: Option<BTreeMap<String, serde_yaml_ng::Value>>,
    /// The file the host reads the machine's configuration from when it starts
    /// the machine (docs/adr/0109, D12): one JSON object of the values the
    /// document declares, by id, read through the machine's generated reader
    /// with the lift's refusals, so a file that does not read refuses the
    /// machine's start and tells the host why. The path is the operator's, as
    /// the host resolves it; the build checks that the document declares a
    /// value for it to supply, and cannot see the file's content.
    #[serde(default)]
    pub config_file: Option<String>,
    /// Where a C++ machine keeps the value of single variables of its document
    /// (docs/adr/0086, sections 16.1 and 16.12), by the `id` of the `<data>` that
    /// declares each. Checked against the document when the deployment is applied to
    /// it ([`crate::mesh::deploy_storage::grown_places`]), and refused by name by a
    /// backend that reads none.
    ///
    /// ```yaml
    /// machines:
    ///   calendar:
    ///     source: calendar.scxml
    ///     variables:
    ///       rows: { storage: grown }
    ///     events:
    ///       rows_read: { storage: grown }
    /// ```
    #[serde(default)]
    pub variables: BTreeMap<String, PlaceConfig>,
    /// Where a C++ machine keeps the payload of single events, by the event's name:
    /// what [`Self::variables`] is for a variable.
    #[serde(default)]
    pub events: BTreeMap<String, PlaceConfig>,
    /// The machine is checkpointed by its host core (SCE_MESH.md section 10.11; docs/adr/0109,
    /// D10). Checked against the other end of every durable binding by [`validate_receipt`], and
    /// against the machine's document, which must have a saved state, where it is generated.
    #[serde(default)]
    pub persistence: Option<Persistence>,
    /// How the machine's durable bindings send (SCE_MESH.md section 10.11): `None` for the
    /// defaults ([`ReceiptConfig::DEFAULT`]). Checked by [`validate_receipt`].
    #[serde(default)]
    pub receipt: Option<ReceiptConfig>,
    /// Author-pinned §mesh-9.6 SOMEIP scxml-invoke service ID (RFC F.X-1
    /// hybrid allocator). Optional — when present, the hybrid allocator
    /// reserves this ID for the machine and skips it during counter
    /// auto-assignment. Absent ⇒ counter auto-assigns from the lowest
    /// unreserved slot in lex order.
    ///
    /// **Range constraint**: must lie inside the §mesh-9.6 invoke sub-range
    /// `[0x8100, 0x817F]` — the upper half of the SCE-reserved 256-slot
    /// space is reserved for §mesh-16.4 region-liveness (RFC F.X-3).
    /// [`crate::mesh::transport::someip::assign_invoke_service_ids`]
    /// rejects out-of-range pins with
    /// [`DeployError::SomeipScxmlInvokeServiceIdPinOutOfRange`].
    ///
    /// **YAML grammar**: accepts either an integer literal (`33029` or
    /// YAML 1.1 hex `0x8105`) or a quoted hex string (`"0x8105"`). The
    /// string form is preferred for readability; both round-trip to the
    /// same `u16`.
    ///
    /// Use case: pin the IDs of long-lived participants whose Wireshark
    /// captures or cross-team contracts depend on a stable service ID.
    /// New auto-assigned participants will not shift pinned ones.
    #[serde(default, deserialize_with = "deserialize_someip_service_id")]
    pub someip_service_id: Option<u16>,

    /// Optional author-pin for the §mesh-16.7 row 8 SOME/IP machine-level
    /// liveness service ID, validated against the F.X-4 sub-range
    /// `[0x8280, 0x82FF]`. Symmetric with [`MachineConfig::someip_service_id`]
    /// at the per-machine block (the participant key for machine-liveness
    /// is `<machine>`, not `<machine>__P__<partition>`).
    ///
    /// `None` → the F.X-4 hybrid allocator
    /// ([`crate::mesh::transport::someip::assign_machine_liveness_service_ids`])
    /// auto-assigns the lowest unreserved slot in lex order.
    /// `Some(id)` → the allocator validates the pin is inside the sub-range
    /// and disjoint from any other machine's pin; out-of-range / collision
    /// raise the matching `DeployError::SomeipMachineLivenessServiceIdPin*`
    /// at parse time.
    ///
    /// **YAML grammar**: same as `someip_service_id` — integer literal or
    /// quoted hex string (preferred). Per RFC F.X-4 D3.
    #[serde(
        default,
        deserialize_with = "deserialize_someip_machine_liveness_service_id"
    )]
    pub someip_machine_liveness_service_id: Option<u16>,

    /// Per-machine platform descriptor (SCE Mesh §mesh-14, SCE Protocol-Synthesis RFC
    /// §synth-5-K). Absent ⇒ no platform classification declared on this
    /// machine; downstream codegen-matrix consumers fall back to their
    /// own defaults. Present ⇒ class/os pair is admissible per
    /// [`PlatformClass::admits_os`], enforced at parse time by
    /// [`validate_platform_class_os_consistency`].
    #[serde(default)]
    pub platform: Option<PlatformConfig>,

    /// Per-machine scheduler descriptor (SCE Mesh §mesh-14, SCE Protocol-Synthesis RFC
    /// §synth-5-K). Absent ⇒ machine inherits the partition / device runtime
    /// defaults. Present ⇒ `kind` is required, and `kind: cooperative`
    /// requires `worker_stack_budget` ([`validate_scheduler_cooperative_stack_budget`]).
    #[serde(default)]
    pub scheduler: Option<MachineSchedulerConfig>,

    /// The queries this machine serves (SCE Protocol-Synthesis RFC
    /// §synth-5-R, Queryables a machine serves; ADR 0041): the key of each
    /// and the shape of its reply, from which the generated matching, the
    /// reply writers and the reply size bounds come. Absent or empty ⇒ nothing
    /// is emitted and every existing output is unchanged. Read by
    /// [`crate::mesh::queryable::resolve_queryables`], which
    /// [`validate_queryables`] runs at parse time.
    #[serde(default)]
    pub queryables: Vec<crate::mesh::queryable::QueryableConfig>,

    /// Per-machine memory layout (SCE Mesh §mesh-14, SCE Protocol-Synthesis RFC §synth-5-K).
    /// Absent ⇒ no SRAM/DMA layout declared; the §synth-5-E placement
    /// validator skips this machine. Present ⇒ region attributes ride as
    /// raw strings; structural interpretation lives in the §synth-5-E
    /// placement / cache-policy validators.
    #[serde(default)]
    pub memory: Option<MemoryConfig>,

    /// Per-machine worker doc registry (SCE Protocol-Synthesis RFC §synth-5-D + §synth-5-K).
    /// Keyed by worker name (matches `<scxml sce:kind="worker"
    /// name="...">`). The map's length feeds the cooperative slot-count
    /// check ([`validate_machine_scheduler_worker_capacity`]); an entry
    /// carries nothing else today (the inbox is a queue the worker
    /// imports, and the queue's own entry places its sides).
    ///
    /// Absent ⇒ machine declares no workers; the slot-count check
    /// silent-skips. Present ⇒ slot-count check fires when
    /// `workers.len() > derived_slot_count`
    /// (§synth-5-K `deploy/scheduler-incompatible-with-worker-count`).
    #[serde(default)]
    pub workers: HashMap<String, WorkerDeployConfig>,

    /// Per-machine Timer doc registry (SCE Protocol-Synthesis RFC §synth-5-D, C1).
    /// Keyed by timer name (matches `<scxml sce:kind="timer"
    /// name="...">`). The map's length feeds the static timer wheel
    /// slot-overflow check
    /// ([`validate_machine_timer_wheel_capacity`]).
    ///
    /// Absent ⇒ machine declares no timers; the slot-overflow
    /// validator silent-skips. Present ⇒ slot-overflow fires when
    /// `timers.len() > scheduler.timer_wheel_depth` (§synth-5-D
    /// `timer/slot-overflow`).
    #[serde(default)]
    pub timers: HashMap<String, TimerDeployConfig>,

    /// Per-machine facts about the `sce:kind="queue"` documents bound to it
    /// (SCE Protocol-Synthesis RFC §synth-5-P). Keyed by queue name (matches
    /// `<scxml sce:kind="queue" name="...">`). Absent ⇒ the machine states
    /// nothing about its queues, which is all an SCQ row needs on a target with
    /// 64-bit atomics.
    ///
    /// ```yaml
    /// machines:
    ///   mcu_node:
    ///     platform:
    ///       atomic_rmw_width: 32
    ///     queues:
    ///       rx_events:
    ///         min_wrap_ops: 100000000
    /// ```
    #[serde(default)]
    pub queues: HashMap<String, QueueDeployConfig>,

    /// Per-machine dynamic-state capacity ceilings (SCE Protocol-Synthesis RFC
    /// §synth-5-L). Keyed by limit name —
    /// the dotted suffix of a `<sce:capacity source="deploy"
    /// key="machines.<machine>.limits.<limit>">` reference on a
    /// bounded-collection doc. Value is the compile-time slot count
    /// the codegen lowers into a per-language constant (Rust
    /// `heapless::Vec<T, N>` / Cpp `std::array<T, N>` / etc per spec
    /// §synth-5-J-5).
    ///
    /// Absent ⇒ machine declares no limits;
    /// the capacity resolution of [`crate::compile_forge_with_deploy`] silent-
    /// skips for any BC doc whose `<sce:capacity>` keys this machine.
    /// Present ⇒ each BC doc with a `deploy` capacity source resolves
    /// its limit name against this map; missing entries fire
    /// `collection/capacity-unresolved` with `Fix::ReplaceOneOf`
    /// carrying the sorted list of declared limit names so authors
    /// see legal alternatives.
    ///
    /// ```yaml
    /// machines:
    ///   mcu_node:
    ///     source: mcu_node.scxml
    ///     limits:
    ///       local_subscriptions: 32
    ///       in_flight_reassembly: 8
    /// ```
    #[serde(default)]
    pub limits: HashMap<String, u32>,

    /// Per-machine link configuration registry (SCE Protocol-Synthesis RFC §synth-5-K).
    /// Keyed by link name (joined against forge
    /// `<scxml sce:kind="link" name="X">` document names via the
    /// cross-doc validator pair `deploy/{link-not-declared-in-deploy,
    /// link-not-declared-in-forge}`).
    ///
    /// Absent ⇒ machine declares no link instances; cross-doc validator
    /// silent-skips (no forge-side link references to resolve). Present
    /// ⇒ each entry's `bind` + `driver` + optional fields are validated
    /// at parse time + cross-doc resolved at orchestrator pass-2.
    ///
    /// [`LinkConfig`] carries the core link fields (`bind`,
    /// `driver`, `mtu_bytes`, `expected_p99_bytes`, `burst_pps`,
    /// `rx_dispatch`, `domain_attrs`) plus the anti-flood fields
    /// (`session_arming_quota`, `accept_rate_*`,
    /// `accepting_inactivity_timeout_ms`, `stateless_accept` block);
    /// any other key parse-rejects via
    /// `#[serde(deny_unknown_fields)]` on [`LinkConfig`].
    #[serde(default)]
    pub links: HashMap<String, LinkConfig>,

    /// Machine-wide pool-defaults block (SCE Protocol-Synthesis RFC §synth-5-K).
    /// Today carries only
    /// `stage_copy_policy` — the one pool default the RFC gives a
    /// defined effect; further fields land additively. Absent ⇒
    /// `stage_copy_policy = Warn` (existing
    /// `reassembly/expected-fragmentation-rate-high` warning
    /// semantic preserved).
    #[serde(default)]
    pub pool_defaults: Option<PoolDefaults>,
}

impl MachineConfig {
    /// Resolved stage-copy policy. Absence of `pool_defaults` entirely
    /// keeps the default behavior (Warn). When `pool_defaults` is
    /// declared, its `stage_copy_policy` String field maps to the
    /// typed enum via [`StageCopyPolicy::from_wire_str`]; unknown values
    /// are unreachable here because [`validate_pool_defaults`]
    /// parse-rejects them. The `unwrap_or(Warn)` on the from_str
    /// result is defense-in-depth — a missed validator wiring would
    /// fall back to the spec-default behavior rather than panic.
    pub fn resolved_stage_copy_policy(&self) -> StageCopyPolicy {
        self.pool_defaults
            .as_ref()
            .and_then(|pd| StageCopyPolicy::from_wire_str(&pd.stage_copy_policy))
            .unwrap_or(StageCopyPolicy::Warn)
    }

    /// The document a machine the host starts runs, as `source:` names it;
    /// `None` for a child session ([`Self::invoked_by`]), whose document is
    /// the one its parent's `<invoke>` names and is read from the parent.
    pub fn source_path(&self) -> Option<&str> {
        self.source.as_deref()
    }

    /// The path of the document [`Self::source_path`] names, of a deployment
    /// whose deploy.yaml is in `deploy_dir`: beside it, or a statechart of the
    /// standard library (`source: sce:std/...`), which is the library's wherever
    /// it is named from (docs/adr/0238, step 8). Every reader of a machine's
    /// document finds it here, so two of them never open two.
    pub fn document(&self, deploy_dir: &Path) -> Option<PathBuf> {
        self.source_path()
            .map(|source| crate::forge::stdlib::resolve(deploy_dir, source))
    }

    /// Whether the machine runs as an open set of instances
    /// (`instances: open`, docs/adr/0113, D1), each a sender of its own.
    pub fn is_open(&self) -> bool {
        matches!(self.instances, Some(Instances::Open))
    }

    /// Whether the machine's sessions keep or follow a journal
    /// (`journal: true` or `follows:`, docs/adr/0114, D1 and D4).
    pub fn has_journal(&self) -> bool {
        self.journal || !self.follows.is_empty()
    }
}

/// The `members:` of an open machine (docs/adr/0113, D4 and D6): how long a
/// server keeps an instance a member past its last exchange, and how many it
/// keeps at once; and, for one whose instances may subscribe to a value, how
/// many subscriptions each holds (docs/adr/0152, D8). No field has a default;
/// each is the deployment's, as a lease's length is.
///
/// ```yaml
/// members:
///   lease_ms: 2592000000      # a member a session kept a message of
///   provisional_ms: 60000     # a member no session kept yet, and an offer
///   max_instances: 100000     # the members that stand at once
///   max_subscriptions: 16     # the subscriptions one member holds at once
///   person:                   # the person an instance acts for (docs/adr/0116)
///     login_ms: 300000        # an offer that waits for its proof
///     proof: required         # or accepted: an instance may act for nobody
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MembersConfig {
    /// How long a member a session kept a message of stays one past its last
    /// exchange, in milliseconds. At least 1.
    pub lease_ms: u64,
    /// How long a member no session kept a message of stays one past its last
    /// exchange, and how long an offer stands, in milliseconds. At least 1, and
    /// at most `lease_ms`.
    pub provisional_ms: u64,
    /// The most members that stand at once: past it a new one is shed and none
    /// that stands is put out. At least 1.
    pub max_instances: u32,
    /// The most subscriptions one member holds at once (docs/adr/0152, D8):
    /// past it a new one is refused and none that stands is put out. At least
    /// 1; written exactly when an audience of a `subscribable:` admits the
    /// machine ([`crate::mesh::subscribable::validate`]), and with no default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_subscriptions: Option<u32>,
    /// How a generated server binds an instance to the person it acts for
    /// (docs/adr/0116, the amendment of 2026-12-27); written exactly when such
    /// a server is proved a person on its binding of the machine
    /// ([`crate::mesh::server_program::validate`]), and with no default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<PersonConfig>,
}

/// `members.person` of an open machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PersonConfig {
    /// How long an offer waits for its proof, in milliseconds: as long as a
    /// person takes to sign in. At least 1.
    pub login_ms: u64,
    /// Whether an instance may join for nobody.
    pub proof: PersonProof,
}

/// `members.person.proof`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PersonProof {
    /// Every instance joins with a proof of a person.
    Required,
    /// An instance joins with a proof or for nobody.
    Accepted,
}

/// A machine's `instances:` (docs/adr/0113, D1). Absent, the machine is one,
/// as every machine is; `open` is the only value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Instances {
    /// `instances: open`.
    Open,
}

/// An observed stream of the deployment's `streams:` (docs/adr/0114, D6):
/// another system's facts, which an adapter of the application writes to the
/// journal, each once for the id the other system gave it.
///
/// ```yaml
/// streams:
///   directory:
///     schemas: [schemas/member_joined.scxml, schemas/member_left.scxml]
///   items:
///     schemas: [schemas/item_changed.scxml, schemas/item_removed.scxml]
///     pull: tracker_watch
///   accounts:
///     schemas: [schemas/account_changed.scxml, schemas/account_removed.scxml]
///     inbound: provisioning
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreamConfig {
    /// The event schemas the stream's entries are records of, each the path
    /// of a `sce:kind="event-schema"` document relative to deploy.yaml, as a
    /// machine's `source:` is. An entry is delivered to a follower as the
    /// event its schema names. At least one, each once.
    pub schemas: Vec<String>,
    /// `pull:` (docs/adr/0243, D2): the one machine of the deployment whose
    /// sessions may pull into the stream, a keyed pool, whose calls of an
    /// operation that pulls name the stream (`sce:observes`). `None` for a
    /// stream no machine pulls into.
    #[serde(default)]
    pub pull: Option<String>,
    /// `inbound:` (docs/adr/0238, step 8): the one machine of the deployment
    /// whose sessions say the stream's entries, a keyed pool, by `<send
    /// type="sce:journal" sce:origin sce:version>`: the other direction of
    /// `pull:`, in which the other system calls and the machine answers. Its
    /// document names no stream; this does. Never beside `pull:`. `None` for a
    /// stream no machine says.
    #[serde(default)]
    pub inbound: Option<String>,
}

/// `invoked_by:` of a machine entry: the site that starts the machine as a
/// child session (SCE_MESH.md, "Child Sessions in Mesh"; docs/adr/0043).
///
/// One site is one machine. A document invoked from two sites is two
/// machines, and a hybrid `<invoke>` is one machine whatever candidate its
/// value names. `machine` may itself be a child, which is how a grandchild is
/// named.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InvokedBy {
    /// The parent: a machine of the same device, by its deploy name.
    pub machine: String,
    /// The literal `id` of the parent's `<invoke>`.
    pub invoke: String,
}

/// A machine's `persistence:` (SCE_MESH.md section 10.11, amended by docs/adr/0109 D10): the
/// host core checkpoints it, its `invoked_by` children with it. Absent, the machine is not
/// checkpointed, unless it is a keyed pool (`sessions:`), whose sessions are kept as their
/// checkpoints by construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Persistence {
    /// `persistence: checkpoint`.
    Checkpoint,
}

/// A binding's `receipt:` (SCE_MESH.md section 10.11): which of the two receipt guarantees it
/// gets. Read beside `ordering:` and `delivery:`, the keys the Mesh core realises itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReceiptMode {
    /// The transport's receipt, up to the receiving process: the default.
    #[default]
    Transport,
    /// Nothing the receiver was sent is lost across a crash and a restore of either side: the
    /// receiver acknowledges only what a durable checkpoint holds, and the sender keeps what it
    /// sent until then. On the `https` binding the acknowledgement is the binding's own, and the
    /// server keeps each client's outbox in its store (docs/adr/0109, D10).
    Durable,
}

/// A machine's `receipt: { window, retry_ms }` block (SCE_MESH.md section 10.11): how its
/// durable bindings send. Both fields are required when the block is present, and each is at
/// least 1; the block needs a durable binding on the machine to read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReceiptConfig {
    /// The envelopes a durable binding holds unacknowledged per target.
    pub window: u32,
    /// How long a held envelope waits for its acknowledgement before it is sent again.
    pub retry_ms: u32,
}

impl ReceiptConfig {
    /// The block's values when a machine declares none: 256 and 1000.
    pub const DEFAULT: ReceiptConfig = ReceiptConfig {
        window: 256,
        retry_ms: 1_000,
    };
}

/// Custom deserializer for [`MachineConfig::someip_service_id`].
///
/// Accepts both YAML integer literals (`33029`, or YAML 1.1 hex `0x8105`
/// which parses as `Int(33029)`) and quoted hex strings (`"0x8105"`).
/// The latter form is preferred for readability — strings are unambiguous
/// across YAML versions whereas the `0x` prefix is YAML 1.1-only.
fn deserialize_someip_service_id<'de, D>(deserializer: D) -> Result<Option<u16>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum HexOrInt {
        Int(u16),
        Hex(String),
    }

    let opt = Option::<HexOrInt>::deserialize(deserializer)?;
    match opt {
        None => Ok(None),
        Some(HexOrInt::Int(n)) => Ok(Some(n)),
        Some(HexOrInt::Hex(s)) => {
            // Accept either `0x8105` or `0X8105`; reject anything else
            // so author typos like `8105` (decimal-looking but intended
            // as hex) surface at parse time.
            let trimmed = if let Some(rest) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"))
            {
                rest
            } else {
                return Err(serde::de::Error::custom(format!(
                    "someip_service_id: hex string '{s}' must start with `0x` \
                     (e.g. `\"0x8105\"`); raw decimal integers are also accepted \
                     (e.g. `33029`) but bare hex strings without the prefix are \
                     rejected to avoid `0x8105` vs `8105` confusion"
                )));
            };
            u16::from_str_radix(trimmed, 16).map(Some).map_err(|e| {
                serde::de::Error::custom(format!(
                    "someip_service_id: cannot parse hex literal '{s}' as u16: {e} \
                     (expected `0x8100`-style hex inside [0x0000, 0xFFFF])"
                ))
            })
        }
    }
}

/// Custom deserializer for [`MachineConfig::someip_machine_liveness_service_id`].
/// Parallel to [`deserialize_someip_service_id`] for §mesh-16.7 row 8 SOME/IP
/// machine-level liveness pins (RFC F.X-4 D3).
fn deserialize_someip_machine_liveness_service_id<'de, D>(
    deserializer: D,
) -> Result<Option<u16>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum HexOrInt {
        Int(u16),
        Hex(String),
    }

    let opt = Option::<HexOrInt>::deserialize(deserializer)?;
    match opt {
        None => Ok(None),
        Some(HexOrInt::Int(n)) => Ok(Some(n)),
        Some(HexOrInt::Hex(s)) => {
            let trimmed = if let Some(rest) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"))
            {
                rest
            } else {
                return Err(serde::de::Error::custom(format!(
                    "someip_machine_liveness_service_id: hex string '{s}' must start with `0x` \
                     (e.g. `\"0x8280\"`); raw decimal integers are also accepted but bare hex \
                     strings without the prefix are rejected to avoid confusion"
                )));
            };
            u16::from_str_radix(trimmed, 16).map(Some).map_err(|e| {
                serde::de::Error::custom(format!(
                    "someip_machine_liveness_service_id: cannot parse hex literal '{s}' as u16: \
                     {e} (expected `0x8280`-style hex inside [0x0000, 0xFFFF])"
                ))
            })
        }
    }
}

impl MachineConfig {
    /// Resolve the machine's ordering timings, filling defaults when the
    /// `ordering:` section is absent. Single source for downstream
    /// consumers (codegen, lib.rs) so the absent-section default lives
    /// in exactly one place.
    pub fn resolved_ordering_timings(&self) -> OrderingTimings {
        self.ordering.unwrap_or_else(OrderingTimings::default_const)
    }

    /// Resolve the machine's dedup window, filling the default when the
    /// `dedup:` section is absent. Same single-source role as
    /// [`Self::resolved_ordering_timings`].
    pub fn resolved_dedup(&self) -> DedupConfig {
        self.dedup.unwrap_or_else(DedupConfig::default_const)
    }
}

/// Server-side transport binding (SCE_MESH.md §mesh-13 Session E).
///
/// Mirrors [`BindingConfig`] shape but scoped to the server role: the
/// machine IS the target, not a client sending to one. Transport-specific
/// fields follow the same resolution pipeline as client bindings (SOME/IP
/// service names resolve against vsomeip.json, etc.).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServerConfig {
    /// Transport type: "someip", "zenoh_keyexpr".
    pub transport: String,
    /// SOME/IP service name — resolved against vsomeip.json
    /// `services[*].name`, producing `service_id` + `instance_id`.
    #[serde(default)]
    pub service: Option<String>,
    /// Per-event binding table, keyed by SCXML event name. Same schema as
    /// [`BindingConfig::events`] — reuses [`EventBinding`] so the
    /// existing name-based resolution pipeline handles server events
    /// identically to client events.
    #[serde(default)]
    pub events: BTreeMap<String, EventBinding>,
    /// Zenoh key expression for queryable registration.
    #[serde(default)]
    pub key: Option<String>,
    /// DDS request-leg topic this server reads. The reply and
    /// notification topics are derived from it, so a server answers on
    /// the leg paired with the topic it serves and there is no field in
    /// which to express an unpaired one.
    #[serde(default)]
    pub topic: Option<String>,
    /// SCE Mesh §mesh-14.4 — server-side multi-instance pool.
    ///
    /// Accepted on transports whose registry entry sets
    /// [`crate::mesh::transport::TransportDescriptor::supports_multi_instance_server`]
    /// to `true` (SOME/IP today). For accepted transports the generated
    /// TransportRouter offers one instance per listed ID at `init()`
    /// and registers per-instance message handlers so inbound requests
    /// carry a peer-identifying `instance_id` at dispatch time. For
    /// non-supporting transports, declaring this field is a build-time
    /// hard error ([`DeployError::ServerPoolNotSupported`]); the
    /// silently-broken alternative — the field sinking into `extra`
    /// and vanishing — is impossible.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instances: Option<Vec<u16>>,

    /// Per-server response deadline (SCE Mesh §mesh-9.5): how long
    /// this machine's engine may hold an inbound request before the
    /// generated router releases the stored request handle.
    ///
    /// Transport-neutral by name because the thing it bounds is
    /// transport-neutral — every server arm parks *something* between
    /// receiving a request and emitting the paired response
    /// (`pending_server_requests_` for vsomeip,
    /// `pending_server_queries_` for zenoh_keyexpr,`pending_server_links_` for
    /// custom_tcp, `pending_server_correlations_` for dds), and each of
    /// those leaks when the engine leaves the handling state without
    /// sending. What differs per transport is the **notice** the
    /// requesting peer gets on expiry, recorded in
    /// [`crate::mesh::transport::TransportDescriptor::server_deadline_notice`]:
    ///
    /// - SOME/IP, custom_tcp, DDS
    ///   ([`ServerDeadlineNotice::ActiveError`]): the router answers
    ///   with an envelope carrying `RpcStatus::DeadlineExceeded`, so the
    ///   client can tell a server that gave up from one that vanished.
    ///   The carrier differs — a `MT_ERROR` / `E_TIMEOUT` SOME/IP
    ///   response, a frame on the request's own TCP stream, a sample on
    ///   the paired DDS reply topic — but what the author sees does not.
    /// - Zenoh ([`ServerDeadlineNotice::DropSilently`]): the stored
    ///   `zenoh::Query` is destructed; the client observes the drop via
    ///   the on_drop path (`RpcStatus::Unavailable`).
    ///
    /// Absent ⇒ no deadline armed, and the pending map keeps any entry
    /// whose engine never emits the paired response until process exit.
    /// Present ⇒ validated at parse time against
    /// [`MIN_SERVER_RESPONSE_DEADLINE_MS`] and against the transport's
    /// `server_deadline_notice` — a transport that cannot arm the
    /// deadline rejects the knob rather than ignoring it.
    #[serde(default)]
    pub response_deadline_ms: Option<u64>,
    /// Transport-native passthrough (e.g. `protocol: tcp`).
    #[serde(flatten)]
    pub extra: HashMap<String, serde_yaml_ng::Value>,
}

impl ServerConfig {
    /// Validate the `response_deadline_ms` field. Returns the rejection
    /// reason without the machine name — the caller wraps this into
    /// [`DeployError::InvalidServerResponseDeadline`].
    ///
    /// Two rejection paths:
    ///   1. Value below [`MIN_SERVER_RESPONSE_DEADLINE_MS`] — would
    ///      race engine macrostep latency and expire every request
    ///      before a response is possible.
    ///   2. A transport whose registry entry declares
    ///      [`ServerDeadlineNotice::Unsupported`] — no generated arm
    ///      arms a deadline there, so accepting the knob would ship a
    ///      silent no-op. The diagnostic names the transports that do
    ///      realise it rather than only saying "not here".
    fn response_deadline_validation_error(&self) -> Option<String> {
        // §mesh-9.5.1 "Validation": both rejections are parse-time and
        // both emit `mesh/deploy-invalid-server-response-deadline`. The
        // floor is a property of macrostep latency so it applies to
        // every transport; the notice check is per-transport and reads
        // the registry rather than a hardcoded name.
        let ms = self.response_deadline_ms?;
        if ms < MIN_SERVER_RESPONSE_DEADLINE_MS {
            return Some(format!(
                "response_deadline_ms ({}) must be >= {} ms — values below this \
                 floor race typical engine macrostep latency and would expire \
                 every inbound request before the engine can respond",
                ms, MIN_SERVER_RESPONSE_DEADLINE_MS,
            ));
        }
        // An unknown transport name is not this validator's error to
        // report — `validate_transport_names` owns that diagnostic, and
        // duplicating it here would make the deadline knob the messenger
        // for an unrelated typo.
        let notice = crate::mesh::transport::lookup(&self.transport)
            .map(|d| d.server_deadline_notice)
            .unwrap_or(ServerDeadlineNotice::Unsupported);
        if notice == ServerDeadlineNotice::Unsupported {
            // The alternatives are read out of the registry, not restated
            // here: a prose list would go stale the moment another arm
            // lands, and a diagnostic that names the wrong set is worse
            // than one that names none.
            let realised = crate::mesh::transport::server_deadline_transports()
                .into_iter()
                .map(|(name, notice)| format!("{name} — {}", notice.requester_outcome()))
                .collect::<Vec<_>>()
                .join(", ");
            return Some(format!(
                "response_deadline_ms is not realised on `transport: {}` — its \
                 server arm arms no deadline, so the knob would be a silent \
                 no-op. Transports that do realise it: {}. Remove the knob, or \
                 move the server to one of those transports",
                self.transport, realised,
            ));
        }
        None
    }
}

/// A single machine-lifetime subscription declaration (SCE_MESH.md §mesh-13).
///
/// Codegen emits subscribe on engine init and unsubscribe on engine
/// shutdown. The SCXML document is not touched — these subscriptions
/// exist only in deploy.yaml.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubscriptionConfig {
    /// Event name to subscribe to (e.g. `event.notification.vehicle_speed`).
    ///
    /// This is the SCXML event name the router raises when a notification
    /// arrives, so the author picks it and no prefix is imposed: the
    /// subscribe leg's semantics come from the entry's position in
    /// `subscriptions:`, not from the name. On SOME/IP the name selects
    /// the binding's eventgroup declaration (`events.<name>.event_group`,
    /// or the binding-level `event_group:` sugar); a name with no such
    /// declaration is rejected at topology resolution time.
    pub event: String,
    /// Source target that publishes the event (e.g. `"#chassis"`). Must
    /// have a matching entry in the machine's `bindings:` map so the
    /// transport layer knows which channel to subscribe on.
    pub source: String,
}

/// Per-event SOME/IP binding (SCE_MESH.md §mesh-14).
///
/// A binding declares one `EventBinding` per SCXML event routed to the
/// target, letting different events map to different methods or event
/// groups on the same target (e.g. `service.request.compute_force` vs
/// `service.request.release_force` both going to `#motor`). Each field
/// resolves against vsomeip.json at build time:
///
///   `method`      → `services[*].methods[*].name`      → `method_id`
///   `event_group` → `services[*].eventgroups[*].name`  → `event_group_id`
///                                                      + contained `event_id`
///   `getter`      → `services[*].methods[*].name`      → `getter_id`
///   `setter`      → `services[*].methods[*].name`      → `setter_id`
///
/// All fields are optional; which one is required depends on the event's
/// communication pattern (RPC → method, Notification → event_group, Field
/// access → getter/setter). Validation is done in topology, not here.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct EventBinding {
    /// Method name to resolve against vsomeip.json.
    #[serde(default)]
    pub method: Option<String>,
    /// Event group name to resolve against vsomeip.json.
    #[serde(default)]
    pub event_group: Option<String>,
    /// Field getter method name.
    #[serde(default)]
    pub getter: Option<String>,
    /// Field setter method name.
    #[serde(default)]
    pub setter: Option<String>,
}

impl EventBinding {
    pub fn is_empty(&self) -> bool {
        self.method.is_none()
            && self.event_group.is_none()
            && self.getter.is_none()
            && self.setter.is_none()
    }
}

/// Transport binding for a single `<send>` target.
///
/// Name-based fields (`service:`, `method:`, `event_group:`, `getter:`,
/// `setter:`, `events:`) reference entities in the external OEM config
/// (vsomeip.json); sce-build resolves them into numeric IDs at build
/// time (SCE_MESH.md §mesh-13, §mesh-14).
///
/// The per-event `events:` block is the canonical path — it lets different
/// SCXML events on the same target map to different methods or event groups.
/// The flat `method:` / `event_group:` / `getter:` / `setter:` fields at
/// binding level are sugar for "this one mapping applies to every event
/// on this target", useful for one-event-per-target deployments. `events:`
/// and the flat fields are mutually exclusive: declaring both is rejected
/// at resolution time so a reader cannot be confused about precedence.
///
/// `extra` uses `serde(flatten)` for per-target transport-native keys not
/// covered by the explicit fields (e.g. zenoh_keyexpr `key:`, someip `protocol:`,
/// shm arena/ring settings). The SOME/IP numeric-ID key names
/// (`service_id:`, `method_id:`, …) land in `extra` at parse time but are
/// reserved and rejected by the external-resolution stage
/// (`ExternalConfigError::ReservedSomeipIdKeys`) — numeric IDs come from
/// `transports.someip.config:` (vsomeip.json), referenced by name.
/// Device-shared session keys live on `DeviceConfig::transports`, not here.
#[derive(Debug, Clone, Deserialize)]
pub struct BindingConfig {
    /// Transport type: "local", "shm", "someip", "dds", "zenoh_keyexpr", etc.
    pub transport: String,

    /// SOME/IP service name — resolved against vsomeip.json
    /// `services[*].name`, producing `service_id` + `instance_id`. Applies
    /// at binding level because `service_id` / `instance_id` are per-target,
    /// not per-event.
    #[serde(default)]
    pub service: Option<String>,

    /// Sugar: single-method binding. Equivalent to an `events:` block where
    /// every SCXML event on this target uses the same method. Mutually
    /// exclusive with `events:`.
    #[serde(default)]
    pub method: Option<String>,

    /// Sugar: single event-group binding. Mutually exclusive with `events:`.
    #[serde(default)]
    pub event_group: Option<String>,

    /// Sugar: single getter. Mutually exclusive with `events:`.
    #[serde(default)]
    pub getter: Option<String>,

    /// Sugar: single setter. Mutually exclusive with `events:`.
    #[serde(default)]
    pub setter: Option<String>,

    /// Per-event binding table, keyed by SCXML event name (e.g.
    /// `"service.request.compute_force"`). `BTreeMap` gives deterministic
    /// codegen order. Empty iff the user relies on the flat sugar fields.
    #[serde(default)]
    pub events: BTreeMap<String, EventBinding>,

    /// Binding-level fallback for `<invoke type="sce:mesh-rpc">`
    /// deadline (SCE_MESH.md §mesh-9.5 precedence). Applied when a per-invoke
    /// `<param name="_mesh_deadline_ms">` is absent. A per-invoke value
    /// always overrides; if both are present with different values
    /// `sce-build` emits an informational notice (per-invoke override is
    /// expected usage). Absent here AND on the `<param>` ⇒ no deadline
    /// (the request can wait indefinitely for a reply). Refused on a binding
    /// that holds no request ([`Self::one_way`];
    /// `mesh/deploy-deadline-on-one-way-binding`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline_ms: Option<u64>,

    /// Per-binding ordering declaration (SCE_MESH.md §mesh-10.6). Default
    /// `None` keeps the legacy "engine sees arrival order" behavior;
    /// `Required` activates the runtime `OrderingBuffer` for transports
    /// whose `supplies_ordering` is `false`, and is a topology error for
    /// transports whose `ordering_representable` is `false` (CAN).
    #[serde(default)]
    pub ordering: OrderingRequirement,

    /// docs/adr/0085, section 3.2 — `delivery: causal` makes the binding a
    /// causal broadcast group. Absent keeps the per-source rules.
    /// `ordering:` beside it is refused (`mesh/deploy-delivery-conflict`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery: Option<DeliveryMode>,

    /// docs/adr/0085, section 3.3 — the group a causal binding belongs to and
    /// its initial view. Required with `delivery: causal`, refused without.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<CausalGroupConfig>,

    /// SCE Mesh §mesh-14.4 — bounded instance pool for a SOME/IP binding that
    /// carries a placeholder. vsomeip's
    /// `request_service(SERVICE, ANY_INSTANCE)` does not actually
    /// subscribe to every instance (treated as specific 0xFFFF), so
    /// codegen must emit one `request_service(SERVICE, i)` per declared
    /// instance at init(). Runtime placeholder values outside this list
    /// raise `error.invoke.<id>` with `RpcStatus::Unavailable`. Required
    /// alongside [`Self::instance_from`]; omitted for bindings without
    /// placeholders.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instances: Option<Vec<u16>>,

    /// SCE Mesh §mesh-14.4 — bounded member set for a pool binding whose
    /// members are *string segments* of the binding's own address
    /// (`PoolMemberCarrier::StringSegment`), i.e. the values the
    /// binding's `{name}` placeholder may take. This is the
    /// string-carrier counterpart of [`Self::instances`]: same axis
    /// (enumerate the members of a bounded pool), different member type.
    ///
    /// Required on DDS placeholder bindings, where each member's
    /// endpoints are built at `init()` so DDS discovery settles before
    /// the first sample — a writer created at invoke time has not
    /// matched yet and a VOLATILE writer drops that sample with no
    /// error. Rejected on transports whose carrier is not
    /// `StringSegment` (nothing reads it) and on open pools such as
    /// Zenoh, where native routing resolves any runtime value and a
    /// declared set would be enumerated by no one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub members: Option<Vec<String>>,

    /// SCE Mesh §mesh-14.4 — names the `<param>` whose runtime value feeds
    /// `message->set_instance(...)` on a SOME/IP pool binding. Unified
    /// with the Zenoh `{name}` KeyExpr mechanism: both describe "the
    /// binding references an author-named `<param>`". SOME/IP uses an
    /// explicit field (rather than a `{name}` embed) because the
    /// `instance_id` is a typed `uint16_t`, not a string. Required
    /// alongside [`Self::instances`] for SOME/IP pool bindings; rejected
    /// at parse time on non-SOME/IP transports (no set_instance() API)
    /// and when the binding also embeds a `{name}` placeholder (the two
    /// mechanisms are mutually exclusive per binding).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_from: Option<String>,

    /// SCE Mesh §mesh-14.6 — the set of targets whose RpcReply may be
    /// correlated against a request sent to THIS binding's target.
    ///
    /// Absent ⇒ the responder set is the binding's own target: a reply
    /// arriving from anywhere else does not retire the correlation
    /// entry. That default is what §mesh-14.6 calls the same-target
    /// constraint, and it is the safe shape — a correlation entry is a
    /// one-shot resource, so any peer permitted to spend it can retire
    /// another peer's pending request.
    ///
    /// Present ⇒ a broker / proxy / fan-in topology: the request goes to
    /// `#alpha`, but `#broker` is also allowed to answer it. Each member
    /// must name a machine that exists in the topology, the list may not
    /// be empty, and the binding's own target is always implicitly a
    /// member (declaring it explicitly is allowed and idempotent).
    ///
    /// Rejected at parse time on transports whose
    /// [`TransportDescriptor::supports_cross_target_reply`] is `false`
    /// — on Zenoh the reply closure is bound to one target's KeyExpr at
    /// the protocol layer, so a wider set could never be realised.
    ///
    /// [`TransportDescriptor::supports_cross_target_reply`]: crate::mesh::transport::TransportDescriptor::supports_cross_target_reply
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_from: Option<Vec<String>>,

    /// SCE Protocol-Synthesis RFC §synth-5-E — name reference into the forge
    /// pool registry naming the buffer-pool kind artifact whose slots
    /// the link's RX-side `Sample::take()` copies into. Resolved
    /// against [`crate::forge::pool_registry::ForgePoolRegistry`] (built by
    /// walking every parsed `.forge` file in the build) and validated
    /// at parse time:
    ///
    /// * absent ⇒ `LinkConfig::stage_copy_hook = PanicOnTakeHook`
    ///   (sce-link-runtime default; subscriber callbacks that never
    ///   call `take()` are unaffected, callbacks that do call `take()`
    ///   panic with a clear message);
    /// * present + name unknown ⇒
    ///   `mesh/deploy-stage-pool-not-declared`;
    /// * present + name resolves to a non-buffer-pool kind ⇒
    ///   `mesh/deploy-stage-pool-wrong-kind`;
    /// * present on a transport that has no buffer-pool RX staging
    ///   surface ⇒ `mesh/deploy-stage-pool-transport-mismatch`.
    ///
    /// Single source of truth: the pool *template* (slot count, slot
    /// size, section, alignment, DMA channel, cache policy) lives in
    /// the `.forge` file. deploy.yaml only adds the
    /// per-binding name reference; duplicating the template fields
    /// here would split authoring across two files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage_pool: Option<String>,

    /// SCE Mesh §mesh-16.7 row 3 — per-binding retry policy. Opt-in: absent
    /// ⇒ no retry layer, SEND_FAILED fires per Stage 1/2 on the first
    /// dispatcher decline. Present ⇒ the generated router wraps the
    /// OutboundBuffer's dispatcher in a `RetryingDispatcher` configured
    /// with the parsed values; transient dispatcher failures are
    /// retried with exponential backoff up to `max_retries`, then
    /// DELIVERY_EXHAUSTED fires at exhaustion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry: Option<RetryPolicyConfig>,

    /// SCE Mesh §mesh-16.7 row 10 — per-binding authorization policy.
    /// Opt-in: absent / `required: false` ⇒ transport-level rejection
    /// signals stay classified as row 1 TRANSPORT_UNAVAILABLE or
    /// row 8 PEER_PARTITIONED. Present + `required: true` ⇒ the
    /// generated router observes the transport's reject signal and
    /// classifies known-auth-fail patterns (Zenoh ZException::what()
    /// containing certificate/tls/auth tokens; SOMEIP SD denial code)
    /// as row 10 UNAUTHORIZED. Per-transport feature gates apply —
    /// custom_tcp / shm bindings cannot opt in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auth: Option<AuthPolicyConfig>,

    /// The binding's receipt guarantee (SCE_MESH.md section 10.11; docs/adr/0109, D10), as the
    /// deployment writes it: `transport` or `durable`, and `None` where it writes no `receipt:`,
    /// which [`Self::receipt`] reads as `transport`. Kept apart from the default so that a key a
    /// binding does not read is refused where it is written (`transport: store`, docs/adr/0182,
    /// D1). Checked by [`validate_receipt`].
    #[serde(default)]
    pub receipt: Option<ReceiptMode>,

    /// Per-target transport-native settings passed through to templates
    /// (zenoh_keyexpr `key:`, someip `protocol:`, shm `shm_arena_bytes:`, etc.).
    /// Reserved SOME/IP ID key names are collected here at parse time but
    /// rejected by the external-resolution stage — see
    /// `ExternalConfigError::ReservedSomeipIdKeys`.
    #[serde(flatten)]
    pub extra: HashMap<String, serde_yaml_ng::Value>,
}

/// Every typed field name on [`BindingConfig`], i.e. the keys serde
/// consumes before the flattened `extra` map sees them.
///
/// Needed as data (not just as struct fields) because the unknown-key
/// diagnostic has to answer "what *was* legal here", and the most likely
/// cause of an unknown key is a typo of a typed field — `deadline_msec:`
/// rather than `deadline_ms:` — which lands in `extra` exactly like a
/// bogus transport key does. `binding_typed_fields_match_the_struct`
/// pins this list against the struct definition.
const BINDING_TYPED_FIELDS: &[&str] = &[
    "transport",
    "service",
    "method",
    "event_group",
    "getter",
    "setter",
    "events",
    "deadline_ms",
    "ordering",
    "delivery",
    "group",
    "instances",
    "members",
    "instance_from",
    "reply_from",
    "stage_pool",
    "retry",
    "auth",
    "receipt",
];

/// [`BINDING_TYPED_FIELDS`]'s counterpart for [`ServerConfig`].
const SERVER_TYPED_FIELDS: &[&str] = &[
    "transport",
    "service",
    "events",
    "key",
    "topic",
    "instances",
    "response_deadline_ms",
];

impl BindingConfig {
    /// The binding's receipt guarantee: the one it writes, or `transport`, the default.
    pub fn receipt(&self) -> ReceiptMode {
        self.receipt.unwrap_or_default()
    }

    /// What makes the binding carry one-way sends and no request held for its reply
    /// (docs/adr/0182, D5), or `None` when it carries one. The one judgement of it: a request
    /// over such a binding is refused where its machine is resolved
    /// (`mesh::topology::refuse_requests_over_one_way_bindings`), and a deadline on it, which
    /// would bound no request, where the deployment is read ([`validate_one_way_deadlines`]).
    ///
    /// Over `transport: store` a request's correlation would live in a router's memory and end at
    /// a restore, a second, weaker promise beside the store's that nothing sent is lost. A
    /// `delivery: causal` binding is the route of a group (docs/adr/0085, section 3.2): every
    /// member is delivered what is sent on it, so no one of them is the responder, and a route
    /// carries the changes its layer tagged, which no core's request is. A binding that declares
    /// both is refused, so a binding has one answer. The client of `transport: http_api`
    /// (docs/adr/0238, step 8) asks the machine and takes no request of it.
    pub fn one_way(&self) -> Option<OneWayBinding> {
        if self.transport == "store" {
            Some(OneWayBinding::Store)
        } else if self.transport == crate::mesh::http_api::TRANSPORT {
            Some(OneWayBinding::HttpApi)
        } else if self.delivery == Some(DeliveryMode::Causal) {
            Some(OneWayBinding::CausalGroup)
        } else {
            None
        }
    }

    /// True iff any of the flat per-binding method/event_group/getter/setter
    /// fields is set (i.e. the single-event sugar path is in use).
    pub fn has_flat_event_fields(&self) -> bool {
        self.method.is_some()
            || self.event_group.is_some()
            || self.getter.is_some()
            || self.setter.is_some()
    }
}

/// Schema versions this compiler understands.
pub const SUPPORTED_VERSIONS: &[&str] = &["1.0"];

/// Parse a deploy.yaml file from disk.
pub fn parse_deploy(path: &Path) -> Result<DeployConfig, DeployError> {
    let content = std::fs::read_to_string(path).map_err(|e| DeployError::ReadFile {
        path: path.display().to_string(),
        source: e,
    })?;
    let mut cfg = parse_deploy_str(&content)?;
    cfg.source = Some(path.display().to_string());
    Ok(cfg)
}

/// serde's refusal of a deployment's YAML as a record (docs/adr/0106, #76):
/// the place serde read it at, as the record's `location` will carry it, and
/// serde's words without that place.
///
/// `serde_yaml_ng` offers its words only through `Display`, which ends the
/// sentence of a refusal it places with ` at line L column C` (a refusal of the
/// YAML syntax puts the same clause after the problem, before its context).
/// Both numbers are the ones [`serde_yaml_ng::Error::location`] answers, so the
/// clause removed is the one built from them, never a pattern guessed at; a
/// refusal at the text's very start, which serde does not place in its words,
/// keeps them as they are.
fn yaml_refusal(refused: &serde_yaml_ng::Error, message: String) -> DeployError {
    let to_u32 = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let at = refused
        .location()
        .map(|location| crate::mesh::deploy_marks::Mark {
            line: to_u32(location.line()),
            col: to_u32(location.column()),
        });
    let message = match at {
        Some(mark) => message.replacen(
            &format!(" at line {} column {}", mark.line, mark.col),
            "",
            1,
        ),
        None => message,
    };
    DeployError::Yaml { message, at }
}

/// Parse deploy.yaml from a string (filesystem-free, testable).
pub fn parse_deploy_str(content: &str) -> Result<DeployConfig, DeployError> {
    let mut cfg: DeployConfig = serde_yaml_ng::from_str(content).map_err(|e| {
        let msg = e.to_string();
        // Promote the sentinel-tagged custom error emitted by
        // `PartitionMap::deserialize` into a structured diagnostic.
        // serde_yaml_ng wraps our `custom(...)` message with a YAML
        // location prefix, so the sentinel survives as a substring.
        if let Some(start) = msg.find(PARTITION_DUP_SENTINEL) {
            let after = &msg[start + PARTITION_DUP_SENTINEL.len()..];
            // Extract the key verbatim: YAML keys are arbitrary strings
            // but our sentinel was emitted at the tail of the message,
            // so read until the first whitespace, quote, or message
            // punctuation inserted by serde_yaml's wrapping layer.
            let name: String = after
                .chars()
                .take_while(|c| !c.is_whitespace() && *c != '"' && *c != ',')
                .collect();
            return DeployError::PartitionDuplicateName { name };
        }
        yaml_refusal(&e, msg)
    })?;
    cfg.text = Some(std::sync::Arc::from(content));

    if let Some(v) = &cfg.version {
        if !SUPPORTED_VERSIONS.contains(&v.as_str()) {
            return Err(DeployError::UnsupportedVersion {
                found: v.clone(),
                supported: SUPPORTED_VERSIONS.to_vec(),
            });
        }
    }

    validate_languages(&cfg)?;
    validate_machine_name_uniqueness(&cfg)?;
    validate_child_entries(&cfg)?;
    validate_ordering_timings(&cfg)?;
    validate_liveliness(&cfg)?;
    validate_server_response_deadline(&cfg)?;
    validate_server_pool_rejection(&cfg)?;
    validate_pool_capability(&cfg)?;
    validate_reply_from(&cfg)?;
    validate_stage_pool_transport(&cfg)?;
    validate_outbound_buffer(&cfg)?;
    validate_sessions(&cfg)?;
    validate_instances(&cfg)?;
    validate_store_bindings(&cfg)?;
    crate::mesh::http_api::validate_bindings(&cfg)?;
    validate_journal(&cfg)?;
    crate::mesh::subscribable::validate(&cfg)?;
    crate::mesh::readable::validate(&cfg)?;
    crate::mesh::server_program::validate(&cfg)?;
    validate_machine_config_sources(&cfg)?;
    validate_receipt(&cfg)?;
    validate_retry_policy(&cfg)?;
    validate_auth_policy(&cfg)?;
    validate_discovery_not_supported(&cfg)?;
    validate_synth_invoke_infix(&cfg)?;
    validate_partitions_schema(&cfg)?;
    validate_someip_scxml_invoke_service_ids(&cfg)?;
    validate_someip_liveness_service_ids(&cfg)?;
    validate_someip_machine_liveness_service_ids(&cfg)?;
    validate_platform_class_os_consistency(&cfg)?;
    validate_scheduler_cooperative_stack_budget(&cfg)?;
    validate_worker_slot_budget_required_when_cooperative(&cfg)?;
    validate_keepalive_jitter_required_when_cooperative(&cfg)?;
    validate_scheduler_session_runtime(&cfg)?;
    validate_queryables(&cfg)?;
    validate_machine_scheduler_worker_capacity(&cfg)?;
    validate_machine_scheduler_link_concurrency(&cfg)?;
    validate_machine_timer_wheel_capacity(&cfg)?;
    validate_links(&cfg)?;
    validate_pool_defaults(&cfg)?;
    validate_binding_field_names(&cfg)?;
    validate_dedup_window(&cfg)?;
    validate_delivery(&cfg)?;
    validate_one_way_deadlines(&cfg)?;
    validate_custom_tcp_socket(&cfg)?;
    validate_dds_qos(&cfg)?;

    Ok(cfg)
}

/// docs/adr/0158, D5: what the deployment alone says of its languages. Each is a
/// language identifier in its canonical form and named once, and the default is
/// one of them.
fn validate_languages(cfg: &DeployConfig) -> Result<(), DeployError> {
    use crate::forge::language_tag;
    let Some(languages) = &cfg.languages else {
        return Ok(());
    };
    let refused = |key, language: Option<&String>, detail: String| {
        Err(DeployError::InvalidLanguages {
            key,
            language: language.cloned(),
            detail,
        })
    };
    if languages.supported.is_empty() {
        return refused("supported", None, "`supported` names no language".into());
    }
    for (place, language) in languages.supported.iter().enumerate() {
        match language_tag::canonical(language) {
            Some(canonical) if canonical == *language => {}
            Some(canonical) => {
                return refused(
                    "supported",
                    Some(language),
                    format!("'{language}' is not in its canonical form, which is '{canonical}'"),
                )
            }
            None => {
                return refused(
                    "supported",
                    Some(language),
                    format!("'{language}' is no language identifier"),
                )
            }
        }
        let name = language_tag::on_chain(language);
        let twin = languages.supported[..place]
            .iter()
            .find(|other| language_tag::on_chain(other) == name);
        if let Some(twin) = twin {
            return refused(
                "supported",
                Some(language),
                format!("'{language}' and '{twin}' are one language, named twice"),
            );
        }
    }
    if !languages.supported.contains(&languages.default) {
        return refused(
            "default",
            Some(&languages.default),
            format!(
                "the default '{}' is none of the supported languages, {}",
                languages.default,
                languages.supported.join(", ")
            ),
        );
    }
    Ok(())
}

/// docs/adr/0109, D12: what the deployment alone says of a machine's
/// configuration, read before any document is: its values come from one
/// source, `config:` or `config_file:`, and a file is named by a path that is
/// not empty. Whether the values are the document's is judged against the
/// document when the machine is generated
/// ([`crate::mesh::deploy_config::check_machine_config`]).
fn validate_machine_config_sources(cfg: &DeployConfig) -> Result<(), DeployError> {
    use crate::mesh::error::ConfigSource;
    let mut machines: Vec<(&String, &MachineConfig)> = cfg
        .topology
        .values()
        .flat_map(|device| device.machines.iter())
        .collect();
    // In name order, so the first refusal of several is the same every run.
    machines.sort_by(|a, b| a.0.cmp(b.0));
    for (machine_name, machine) in machines {
        let refuse = |reason: String| DeployError::ConfigInvalid {
            machine: machine_name.clone(),
            place: ConfigSource::File,
            pointer: String::new(),
            reason,
        };
        if machine.config.is_some() && machine.config_file.is_some() {
            return Err(refuse(crate::mesh::deploy_config::two_sources_reason()));
        }
        if machine
            .config_file
            .as_deref()
            .is_some_and(|path| path.trim().is_empty())
        {
            return Err(refuse(
                "names no file: the path the host reads the configuration from is empty"
                    .to_string(),
            ));
        }
    }
    Ok(())
}

/// Reject per-binding keys that neither the typed schema nor the bound
/// transport reads (`mesh/deploy-unknown-binding-field`).
///
/// The device-level `transports:` structs all carry
/// `deny_unknown_fields`, so a typo there is refused at parse time.
/// [`BindingConfig`] cannot: its flattened `extra` map is the mechanism
/// that carries transport-native keys (zenoh_keyexpr `key:`, dds `topic:`,
/// someip `protocol:`), and serde offers no way to say "flatten, but
/// only these names". So the closed set is assembled here instead —
/// typed fields from [`BINDING_TYPED_FIELDS`], transport-native keys
/// from the registry — and anything outside it is refused with the legal
/// set attached.
///
/// Runs at parse time rather than at the topology stage where
/// `required_binding_fields` is checked, because topology only walks the
/// bindings the SCXML actually sends to: a typo on an as-yet-unused
/// binding would pass unnoticed until the day someone routes traffic
/// through it.
///
/// Reserved SOME/IP numeric-ID keys are skipped: they are refused a
/// stage later by `external::reject_reserved_id_keys`, whose diagnostic
/// names the name-based alternative and is strictly more useful than
/// "unknown key" would be.
fn validate_binding_field_names(cfg: &DeployConfig) -> Result<(), DeployError> {
    for (device_name, device) in cfg.topology.iter() {
        for (machine_name, machine) in device.machines.iter() {
            for (target, binding) in machine.bindings.iter() {
                check_extra_keys(
                    &format!(
                        "topology.{device_name}.machines.{machine_name}.bindings.{}",
                        target.as_str()
                    ),
                    &binding.transport,
                    BINDING_TYPED_FIELDS,
                    binding.extra.keys(),
                )?;
            }
            if let Some(server) = machine.server.as_ref() {
                check_extra_keys(
                    &format!("topology.{device_name}.machines.{machine_name}.server"),
                    &server.transport,
                    SERVER_TYPED_FIELDS,
                    server.extra.keys(),
                )?;
            }
        }
    }
    Ok(())
}

/// One binding's worth of [`validate_binding_field_names`]. `typed` is
/// the schema's own field list; the transport contributes the rest.
fn check_extra_keys<'a>(
    location: &str,
    transport: &str,
    typed: &[&str],
    extra_keys: impl Iterator<Item = &'a String>,
) -> Result<(), DeployError> {
    let native: Vec<&'static str> = match crate::mesh::transport::lookup(transport) {
        Some(desc) => desc.known_binding_fields().collect(),
        // An unknown transport name is its own diagnostic
        // (`mesh/codegen-unsupported-transport`); reporting every key on
        // such a binding as unknown would bury it.
        None => return Ok(()),
    };

    // Deterministic order: BTreeMap over the HashMap keys so the first
    // offender on a multi-typo binding is stable across runs.
    let offenders: BTreeMap<&str, ()> = extra_keys
        .map(|k| (k.as_str(), ()))
        .filter(|(k, _)| !native.contains(k))
        .filter(|(k, _)| !crate::mesh::external::RESERVED_SOMEIP_ID_KEYS.contains(k))
        .collect();
    let Some((&field, _)) = offenders.iter().next() else {
        return Ok(());
    };

    // The legal set an author may write here is both halves: typed
    // schema fields and the transport's native keys. Ordered by
    // closeness to what they actually wrote, so `candidates[0]` is the
    // repair a consumer should try first.
    let mut ranked: Vec<(usize, &str)> = typed
        .iter()
        .copied()
        .chain(native.iter().copied())
        .map(|k| (edit_distance(field, k), k))
        .collect();
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(b.1)));

    // The legal set rides the error closest-first; the "did you mean"
    // decision is a display concern and lives with the `Display` impl
    // (`error::closest_legal_key_clause`).
    Err(DeployError::UnknownBindingField {
        location: location.to_string(),
        transport: transport.to_string(),
        field: field.to_string(),
        candidates: ranked.into_iter().map(|(_, k)| k.to_string()).collect(),
    })
}

// Levenshtein distance — `crate::near_miss::edit_distance`.
//
// The forge extern registry ranks its 101 candidates by shared prefix
// instead, which is the right trade at that size. Here the candidate
// set is at most two dozen short keys, so the exact distance is
// affordable — and it is the difference between naming and missing the
// suggestion for the transposition and insertion typos this guard
// exists to catch (`topci`, `kye`), where the shared prefix is 1 or 2.
use crate::near_miss::edit_distance;

/// SCE Protocol-Synthesis RFC §synth-5-K parse-time typo guard
/// (`deploy/stage-copy-policy-unknown`). Walks every machine's
/// `pool_defaults.stage_copy_policy` String field and rejects values
/// outside the closed set [`StageCopyPolicy::ALL`] = {warn, error,
/// forbid}. Mirrors [`validate_links`]'s `LinkDriverUnknown` pattern
/// — String at schema time, closed-allowlist validator post-parse.
fn validate_pool_defaults(cfg: &DeployConfig) -> Result<(), DeployError> {
    for device in cfg.topology.values() {
        for (machine_name, machine) in device.machines.iter() {
            let Some(pool_defaults) = machine.pool_defaults.as_ref() else {
                continue;
            };
            if StageCopyPolicy::from_wire_str(&pool_defaults.stage_copy_policy).is_none() {
                let candidates: Vec<String> = StageCopyPolicy::ALL
                    .iter()
                    .map(|s| (*s).to_string())
                    .collect();
                return Err(DeployError::StageCopyPolicyUnknown {
                    machine: machine_name.clone(),
                    value: pool_defaults.stage_copy_policy.clone(),
                    candidates,
                });
            }
        }
    }
    Ok(())
}

/// `machines.<n>.links.<name>` parse-time validators (§synth-5-K).
///
/// Before them, `deploy/link-endpoint-not-exactly-one` (docs/adr/0111): an
/// entry writes `bind` or `listeners`, and not both. It runs first, where
/// an entry with no `bind` was refused while every entry wrote one: before
/// any other rule reads the entry.
///
/// Five intra-link checks (RFC §synth-5-K):
///   1. `deploy/link-driver-unknown` — driver in known baseline or
///      forge cross-doc registry. Cross-doc lookup runs in the
///      orchestrator pass; this parse-time pass only checks the
///      built-in `{lwip_udp, lwip_tcp}` baseline + emits a candidate
///      list pre-populated from the baseline (orchestrator pass
///      extends it).
///   2. `deploy/link-mtu-below-driver-floor` — if `mtu_bytes` declared
///      AND driver is in known baseline, check against floor.
///   3. `deploy/link-expected-p99-exceeds-mtu` — if both fields
///      declared, check `expected_p99_bytes <= mtu_bytes`.
///   4. `deploy/link-burst-pps-missing-on-isr-dispatch` — if the
///      resolved `rx_dispatch == IsrToPool` AND `burst_pps.is_none()`,
///      fire.
///   5. `deploy/link-mtu-missing-on-fragmenting-link` — if
///      `domain_attrs.trust_class == EstablishedSession` (the only
///      class permitted to carry Fragment traffic per RFC §synth-5-M)
///      AND `mtu_bytes.is_none()`, fire.
///
/// The cross-doc validators `deploy/link-not-declared-in-deploy` +
/// `deploy/link-not-declared-in-forge` need the forge
/// cross-doc registry; they live in [`validate_links_cross_doc`] and
/// run from the orchestrator pass, not from `parse_str`.
///
/// `deploy/link-burst-absorption-insufficient` + `deploy/link-rx-
/// dispatch-worker-tick-on-high-burst` live in
/// [`validate_links_burst_invariants`] — both
/// require RX pool slot_count cross-doc resolution, so they run from
/// the orchestrator pass as well.
/// Known-driver baseline carrying protocol class + min-MTU floor.
///
/// Single source of truth for the driver allowlist. Each core driver
/// implements exactly one protocol class (per RFC §synth-5-C +
/// §synth-8 Q8); co-locating the class with the driver name
/// keeps `KNOWN_DRIVERS` the authoritative source — no parallel map
/// to drift against.
///
/// IP-stack drivers carry an IP-encapsulation floor:
///   - `lwip_udp = 28` (IPv4 minimum header)
///   - `lwip_tcp = 40` (IPv4 + TCP minimum)
///   - `websocket_tcp = 40` (runs over IPv4 + TCP — same
///     encapsulation floor as `lwip_tcp`; the per-frame
///     WebSocket header is application-protocol framing
///     carried by the §synth-5-B framer codec, not by the driver
///     MTU floor. Spec §synth-8 Q8 names the driver;
///     spec §synth-5-C row 4 names the class).
///
/// Non-IP drivers carry floor `0` to mark "skip floor check"
/// explicitly — the §synth-5-B framer codec carries the frame-size
/// invariant at the protocol-decoder layer instead:
///   - `serial_uart = 0` (UART has no IP-stack overhead;
///     SCE Protocol-Synthesis RFC §synth-5-C + spec C11 atomic)
///
/// Unknown drivers fall through to forge cross-doc registry
/// lookup in the orchestrator pass; the parse-time validator
/// silent-skips the floor check for them.
const KNOWN_DRIVERS: &[(&str, LinkClass, u32)] = &[
    ("lwip_tcp", LinkClass::Tcp, 40),
    ("lwip_udp", LinkClass::Udp, 28),
    ("serial_uart", LinkClass::Serial, 0),
    ("websocket_tcp", LinkClass::Websocket, 40),
];

fn known_driver_floor(driver: &str) -> Option<u32> {
    KNOWN_DRIVERS
        .iter()
        .find_map(|(name, _class, floor)| if *name == driver { Some(*floor) } else { None })
}

/// Returns the protocol class implemented by `driver`, or `None` if
/// the driver is not in the SCE-side allowlist. Target-plugin
/// drivers (declared via `extern_symbols.target_plugin`) are
/// silent-skipped — their class-check rides §synth-5-I plugin contract.
fn known_driver_class(driver: &str) -> Option<LinkClass> {
    KNOWN_DRIVERS
        .iter()
        .find_map(|(name, class, _floor)| if *name == driver { Some(*class) } else { None })
}

fn validate_links(cfg: &DeployConfig) -> Result<(), DeployError> {
    for device in cfg.topology.values() {
        for (machine_name, machine) in device.machines.iter() {
            for (link_name, link) in machine.links.iter() {
                // An entry is bound at one endpoint or at one for each
                // listener: one of `bind` and `listeners`, never both and
                // never neither. An empty `listeners` binds nothing, so it
                // is the key not written.
                let written = match (link.bind.is_some(), link.listeners.is_empty()) {
                    (true, true) | (false, false) => None,
                    (false, true) => Some(LinkEndpointsWritten::Neither),
                    (true, false) => Some(LinkEndpointsWritten::Both),
                };
                if let Some(written) = written {
                    return Err(DeployError::LinkEndpointNotExactlyOne {
                        machine: machine_name.clone(),
                        link_name: link_name.clone(),
                        written,
                    });
                }

                // 1. driver-unknown — parse-time fires only when the
                //    driver name is absent from the baseline. The
                //    cross-doc orchestrator pass extends the candidate
                //    set with forge `<sce:link>` doc names + may emit
                //    the same code at that layer; here we only catch
                //    the no-forge-link case.
                if known_driver_floor(&link.driver).is_none() {
                    // Stable candidate baseline (sorted). Orchestrator
                    // pass adds forge link-doc names if available.
                    let mut candidates: Vec<String> = KNOWN_DRIVERS
                        .iter()
                        .map(|(n, _class, _floor)| (*n).to_string())
                        .collect();
                    candidates.sort();
                    return Err(DeployError::LinkDriverUnknown {
                        machine: machine_name.clone(),
                        link_name: link_name.clone(),
                        driver: link.driver.clone(),
                        candidates,
                    });
                }

                // 2. mtu-below-driver-floor — only fires when driver IS
                //    in baseline AND mtu_bytes is declared (Optional).
                if let Some(mtu) = link.mtu_bytes {
                    if let Some(floor) = known_driver_floor(&link.driver) {
                        if mtu < floor {
                            return Err(DeployError::LinkMtuBelowDriverFloor {
                                machine: machine_name.clone(),
                                link_name: link_name.clone(),
                                driver: link.driver.clone(),
                                declared_mtu: mtu,
                                driver_floor: floor,
                            });
                        }
                    }
                }

                // 3. expected-p99-exceeds-mtu — both fields declared.
                if let (Some(p99), Some(mtu)) = (link.expected_p99_bytes, link.mtu_bytes) {
                    if p99 > mtu {
                        return Err(DeployError::LinkExpectedP99ExceedsMtu {
                            machine: machine_name.clone(),
                            link_name: link_name.clone(),
                            expected_p99_bytes: p99,
                            mtu_bytes: mtu,
                        });
                    }
                }

                // 4. burst-pps-missing-on-isr-dispatch — resolved
                //    rx_dispatch via [`LinkConfig::resolved_rx_dispatch`].
                //    The conditional default makes
                //    `burst_pps` declared → `IsrToPool` already; the
                //    failure mode is `rx_dispatch: isr_to_pool` set
                //    explicitly without `burst_pps`, OR future user-
                //    error of declaring isr without rate. With the
                //    conditional default this fires only when the
                //    author explicitly sets `rx_dispatch: isr_to_pool`.
                if matches!(link.resolved_rx_dispatch(), RxDispatch::IsrToPool)
                    && link.burst_pps.is_none()
                {
                    return Err(DeployError::LinkBurstPpsMissingOnIsrDispatch {
                        machine: machine_name.clone(),
                        link_name: link_name.clone(),
                    });
                }

                // 5. mtu-missing-on-fragmenting-link —
                //    under-approximation per
                //    [`DiagnosticCode::MeshDeployLinkMtuMissingOnFragmentingLink`]
                //    doc comment.
                if let Some(domain) = link.domain_attrs.as_ref() {
                    if matches!(domain.trust_class, TrustClass::EstablishedSession)
                        && link.mtu_bytes.is_none()
                    {
                        return Err(DeployError::LinkMtuMissingOnFragmentingLink {
                            machine: machine_name.clone(),
                            link_name: link_name.clone(),
                        });
                    }
                }

                // ── Anti-flood + stateless_accept ──
                //
                // The five checks below mirror the spec-section walk
                // order of `RFC §synth-5-K`:
                //  - 6. Dead-config rejection —
                //    anti-flood / stateless_accept on a non-arming
                //    link. Surfaced FIRST in deterministic walk order
                //    because the diagnostic names a class of error
                //    that supersedes the missing-field codes: if the
                //    trust_class is wrong, "*-missing" advice would
                //    mislead the author.
                //  - 7. session_arming_quota-missing.
                //  - 8. accept_rate config missing.
                //  - 9. stateless_accept required on untrusted_source.
                //  - 10. stateless_accept key-rotation vs lifetime
                //    invariant.
                let trust_class = link.domain_attrs.as_ref().map(|d| d.trust_class);
                let untrusted_source = link
                    .domain_attrs
                    .as_ref()
                    .is_some_and(|d| d.untrusted_source);

                // 6. session-arming-fields-on-non-arming-link.
                // The fields are "dead config" when trust_class is NOT
                // session_arming, OR when domain_attrs is absent
                // entirely (no Accepting.* can ever instantiate
                // without a trust class declaration).
                let is_session_arming = matches!(trust_class, Some(TrustClass::SessionArming));
                if !is_session_arming {
                    let mut offending: Vec<&str> = Vec::new();
                    if link.session_arming_quota.is_some() {
                        offending.push("session_arming_quota");
                    }
                    if link.accept_rate_per_sec.is_some() {
                        offending.push("accept_rate_per_sec");
                    }
                    if link.accept_rate_burst.is_some() {
                        offending.push("accept_rate_burst");
                    }
                    if link.accept_rate_table_capacity.is_some() {
                        offending.push("accept_rate_table_capacity");
                    }
                    if link.accepting_inactivity_timeout_ms.is_some() {
                        offending.push("accepting_inactivity_timeout_ms");
                    }
                    if link.stateless_accept.is_some() {
                        offending.push("stateless_accept");
                    }
                    if !offending.is_empty() {
                        let offending_fields = offending.join(", ");
                        // `actual` carries the offending trust_class
                        // value (or "<absent>" when domain_attrs is
                        // entirely missing) so the wire payload names
                        // the axis the author got wrong.
                        let trust_class_str = trust_class
                            .map_or_else(|| "<absent>".to_string(), |tc| tc.as_str().to_string());
                        return Err(DeployError::SessionArmingFieldsOnNonArmingLink {
                            machine: machine_name.clone(),
                            link_name: link_name.clone(),
                            trust_class: trust_class_str,
                            offending_fields,
                        });
                    }
                }

                // 7. session-arming-quota-missing — fires when
                // `trust_class: session_arming` AND no quota.
                if is_session_arming && link.session_arming_quota.is_none() {
                    return Err(DeployError::SessionArmingQuotaMissing {
                        machine: machine_name.clone(),
                        link_name: link_name.clone(),
                    });
                }

                // 8. accept-rate-config-missing — fires when
                // `trust_class: session_arming` AND any of the two
                // load-bearing fields are missing (§synth-5-K
                // names `accept_rate_per_sec` OR `accept_rate_burst`).
                if is_session_arming {
                    let mut missing: Vec<&str> = Vec::new();
                    if link.accept_rate_per_sec.is_none() {
                        missing.push("accept_rate_per_sec");
                    }
                    if link.accept_rate_burst.is_none() {
                        missing.push("accept_rate_burst");
                    }
                    if !missing.is_empty() {
                        return Err(DeployError::AcceptRateConfigMissing {
                            machine: machine_name.clone(),
                            link_name: link_name.clone(),
                            missing_fields: missing.join(", "),
                        });
                    }
                }

                // 9. stateless-accept-required-on-untrusted-source.
                if untrusted_source && link.stateless_accept.is_none() {
                    return Err(DeployError::StatelessAcceptRequiredOnUntrustedSource {
                        machine: machine_name.clone(),
                        link_name: link_name.clone(),
                    });
                }

                // 10. stateless-accept-key-rotation-shorter-than-lifetime.
                // §synth-5-K invariant verbatim:
                //   `key_rotation_s × 1000 > 2 × cookie_lifetime_ms`
                if let Some(sa) = link.stateless_accept.as_ref() {
                    let rotation_ms = sa.key_rotation_s as u64 * 1000;
                    let lifetime_doubled = sa.cookie_lifetime_ms as u64 * 2;
                    if rotation_ms <= lifetime_doubled {
                        return Err(DeployError::StatelessAcceptKeyRotationShorterThanLifetime {
                            machine: machine_name.clone(),
                            link_name: link_name.clone(),
                            key_rotation_s: sa.key_rotation_s,
                            cookie_lifetime_ms: sa.cookie_lifetime_ms,
                            rotation_ms,
                            lifetime_doubled,
                        });
                    }
                }

                // 11. session-arming-quota-vs-peer-table-invariant-violated.
                // §synth-5-K invariant verbatim:
                //   `session_arming_quota × max_handshake_time_s ≤
                //    peer_table.capacity`
                // (else a slow legitimate handshake can be evicted under
                // attack — the attacker churns the quota faster than the
                // per-peer table absorbs).
                //
                // Silent-skip when any of the three inputs is absent
                // (stateless_accept block omitted, peer_table sub-block
                // omitted, max_handshake_time_s sibling omitted, or
                // session_arming_quota omitted at link level) — per
                // the absent-input silent-skip discipline. session_arming_quota
                // missing on a session_arming link is already caught by
                // check #7 above, so the silent-skip here doesn't mask
                // that case.
                if let Some(sa) = link.stateless_accept.as_ref() {
                    if let (
                        Some(peer_table),
                        Some(max_handshake_time_s),
                        Some(session_arming_quota),
                    ) = (
                        sa.peer_table.as_ref(),
                        sa.max_handshake_time_s,
                        link.session_arming_quota,
                    ) {
                        let product = session_arming_quota as u64 * max_handshake_time_s as u64;
                        if product > peer_table.capacity as u64 {
                            return Err(
                                DeployError::SessionArmingQuotaVsPeerTableInvariantViolated {
                                    machine: machine_name.clone(),
                                    link_name: link_name.clone(),
                                    session_arming_quota,
                                    max_handshake_time_s,
                                    peer_table_capacity: peer_table.capacity,
                                    product,
                                },
                            );
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

/// Cross-doc link-name resolution (§synth-5-K).
///
/// Two validators run after the forge cross-doc registry is populated:
///   - `deploy/link-not-declared-in-deploy` — every forge
///     `<scxml sce:kind="link" name="X">` document declared in the
///     registry must have at least one `machines.<n>.links.X` entry
///     in the deploy.
///   - `deploy/link-not-declared-in-forge` — every
///     `machines.<n>.links.X` entry must have a matching forge
///     `<sce:link>` document name in the registry.
///
/// Returns the first failure encountered (deterministic order: iterate
/// devices → machines → links in declaration order).
///
/// `forge_link_names` is the sorted set of names returned by
/// `SceCrossDocRegistry::names_of_kind(ScxmlDocKind::Link)`. Callers
/// supply it explicitly to keep this module free of a `forge::*`
/// dependency.
pub fn validate_links_cross_doc(
    cfg: &DeployConfig,
    forge_link_names: &[String],
) -> Result<(), DeployError> {
    use std::collections::BTreeSet;

    // Build the sorted deploy-side link-name union across all machines.
    let mut deploy_link_names: BTreeSet<&str> = BTreeSet::new();
    for device in cfg.topology.values() {
        for machine in device.machines.values() {
            for name in machine.links.keys() {
                deploy_link_names.insert(name.as_str());
            }
        }
    }
    let forge_set: BTreeSet<&str> = forge_link_names.iter().map(|s| s.as_str()).collect();

    // Pass A: forge → deploy. Every forge link doc must have at least
    // one deploy entry across the build.
    for forge_name in &forge_set {
        if !deploy_link_names.contains(forge_name) {
            let candidates: Vec<String> = deploy_link_names.iter().map(|s| s.to_string()).collect();
            return Err(DeployError::LinkNotDeclaredInDeploy {
                link_name: (*forge_name).to_string(),
                candidates,
            });
        }
    }

    // Pass B: deploy → forge. Every deploy entry must have a matching
    // forge link doc name. Iterate per-machine so the error carries
    // the host machine name.
    for device in cfg.topology.values() {
        for (machine_name, machine) in device.machines.iter() {
            for link_name in machine.links.keys() {
                if !forge_set.contains(link_name.as_str()) {
                    let candidates: Vec<String> = forge_set.iter().map(|s| s.to_string()).collect();
                    return Err(DeployError::LinkNotDeclaredInForge {
                        machine: machine_name.clone(),
                        link_name: link_name.clone(),
                        candidates,
                    });
                }
            }
        }
    }

    Ok(())
}

/// SCE Protocol-Synthesis RFC §synth-5-C + §synth-8 Q8 cross-
/// doc consistency check between forge `<sce:link-class>` and the
/// deploy.yaml `driver:` allowlist entry.
///
/// Each entry in [`KNOWN_DRIVERS`] declares its implemented class;
/// this validator joins the deploy-side driver string against the
/// forge-side `LinkModel.class` and fires
/// `deploy/link-driver-class-mismatch` when they disagree.
///
/// Silent-skip cases (per `[[feedback-silently-broken-hooks]]` —
/// "data unavailable" must not synthesize false errors):
///   - Driver not in `KNOWN_DRIVERS` — falls through to target-
///     plugin path; class-check rides §synth-5-I plugin contract there.
///   - No matching forge `LinkModel` for the deploy link name —
///     `validate_links_cross_doc` already gates this case as
///     `deploy/link-not-declared-in-forge`; reaching this point
///     implies the join succeeds.
///
/// Iteration order: devices → machines → links in declaration
/// order. First failure short-circuits.
pub fn validate_link_driver_class_consistency(
    cfg: &DeployConfig,
    forge_link_models: &std::collections::HashMap<String, &crate::forge::model::LinkModel>,
) -> Result<(), DeployError> {
    for device in cfg.topology.values() {
        for (machine_name, machine) in device.machines.iter() {
            for (link_name, link) in machine.links.iter() {
                let Some(expected_class) = known_driver_class(&link.driver) else {
                    continue;
                };
                let Some(forge_link) = forge_link_models.get(link_name) else {
                    continue;
                };
                let declared_class = forge_link.class;
                if declared_class == expected_class {
                    continue;
                }
                let driver_candidates: Vec<String> = KNOWN_DRIVERS
                    .iter()
                    .filter(|(_, class, _)| *class == declared_class)
                    .map(|(name, _, _)| (*name).to_string())
                    .collect();
                return Err(DeployError::LinkDriverClassMismatch(Box::new(
                    crate::mesh::error::LinkDriverClassMismatchPayload {
                        machine: machine_name.clone(),
                        link_name: link_name.clone(),
                        driver: link.driver.clone(),
                        declared_class: declared_class.to_string(),
                        expected_class: expected_class.to_string(),
                        driver_candidates,
                    },
                )));
            }
        }
    }
    Ok(())
}

/// The listeners of a link, held to the link's document (docs/adr/0111, D1 as
/// amended 2026-12-08): the entry gives an endpoint to each listener the
/// document names, and to no other name.
///
///   - `deploy/link-listener-not-declared` — a name under the entry's
///     `listeners` that the document does not declare. Its candidates are
///     the names the document declares, in its order.
///   - `deploy/link-listener-not-bound` — a name the document declares that
///     the entry gives no endpoint. An entry that writes `bind` for a link
///     that names its listeners is refused here, by the first of them.
///
/// The undeclared name is judged first: a misspelt name is both, and the
/// refusal that names what was written carries the names to choose from.
///
/// A deploy link with no forge `LinkModel` is passed over:
/// `validate_links_cross_doc` refuses it as
/// `deploy/link-not-declared-in-forge`.
///
/// Iteration order: devices → machines → links; within a link, the
/// entry's names in their sorted order, then the document's in the order it
/// declares them. First failure short-circuits.
pub fn validate_link_listeners_cross_doc(
    cfg: &DeployConfig,
    forge_link_models: &std::collections::HashMap<String, &crate::forge::model::LinkModel>,
) -> Result<(), DeployError> {
    for device in cfg.topology.values() {
        for (machine_name, machine) in device.machines.iter() {
            for (link_name, link) in machine.links.iter() {
                let Some(forge_link) = forge_link_models.get(link_name) else {
                    continue;
                };
                let declared = &forge_link.instances.listeners;
                if let Some(listener) = link.listeners.keys().find(|name| !declared.contains(*name))
                {
                    return Err(DeployError::LinkListenerNotDeclared {
                        machine: machine_name.clone(),
                        link_name: link_name.clone(),
                        listener: listener.clone(),
                        candidates: declared.clone(),
                    });
                }
                if let Some(listener) = declared
                    .iter()
                    .find(|name| !link.listeners.contains_key(*name))
                {
                    return Err(DeployError::LinkListenerNotBound {
                        machine: machine_name.clone(),
                        link_name: link_name.clone(),
                        listener: listener.clone(),
                    });
                }
            }
        }
    }
    Ok(())
}

/// Cross-document join for §synth-5-K + §synth-5-M validators that need the RX
/// pool slot count of a deploy-declared link.
///
/// Three steps, each silent-skipping on absence per the absent-input precedent
/// (the [`MachineSchedulerConfig::tick_period_us`] populator): forge
/// `<sce:link name=link_name>` must exist, its `<sce:rx-pool ref=Y>`
/// must be declared, and that pool name must resolve to a
/// [`crate::forge::model::BufferPoolModel`] entry in the supplied
/// registry map. When all three resolve, returns the pool name + its
/// declared `slot_count` + the [`crate::forge::model::BufferPoolVariant`] discriminant so
/// consumers can distinguish reassembly bindings (§synth-5-M) from regular
/// RX (§synth-5-K burst-rate) cases without re-joining.
///
/// Single source of truth for the 3-way join.
/// Callers are validators in this module (`validate_links_burst_invariants`)
/// and in [`crate::forge::validate`] / cross-doc orchestration paths
/// where the same join is required. The function avoids `forge::*`
/// imports beyond the explicit `BufferPoolVariant` re-export to keep
/// the mesh module's dependency surface minimal — the
/// `BufferPoolModel` is consumed by reference through the registry map.
pub fn resolve_link_rx_pool_slot_count<'a>(
    link_name: &str,
    forge_link_models: &'a std::collections::HashMap<String, &'a crate::forge::model::LinkModel>,
    pool_registry_full: &'a std::collections::HashMap<
        String,
        &'a crate::forge::model::BufferPoolModel,
    >,
) -> Option<(&'a str, u32, &'a crate::forge::model::BufferPoolVariant)> {
    let forge_link = forge_link_models.get(link_name)?;
    let rx_pool_ref = forge_link.rx_pool.as_deref()?;
    let pool = pool_registry_full.get(rx_pool_ref)?;
    Some((rx_pool_ref, pool.slot_count, &pool.variant))
}

/// SCE Protocol-Synthesis RFC §synth-5-K (`deploy/link-burst-
/// absorption-insufficient` + `deploy/link-rx-dispatch-worker-tick-
/// on-high-burst`) — cross-doc validators that consume
/// [`resolve_link_rx_pool_slot_count`] to check the cooperative-tick
/// drain capacity against the declared inbound burst rate.
///
/// Silent-skips when any of the following are absent (per the
/// absent-input precedent — `[[feedback-silently-broken-hooks]]` discipline,
/// "data unavailable" must not synthesize false errors):
///   - `link.burst_pps` (no declared burst rate to test against)
///   - `scheduler.tick_period_us` (no cooperative tick to bound the
///     drain capacity by; the failure mode is only meaningful for
///     `kind: cooperative` per §synth-5-K)
///   - cross-doc join (forge link / rx_pool / BufferPoolModel) per
///     [`resolve_link_rx_pool_slot_count`]
///
/// Returns the first failure (deterministic order: devices → machines
/// → links in declaration order, then the spec's burst-absorption
/// invariant before the worker_tick-overrun invariant).
pub fn validate_links_burst_invariants(
    cfg: &DeployConfig,
    forge_link_models: &std::collections::HashMap<String, &crate::forge::model::LinkModel>,
    pool_registry_full: &std::collections::HashMap<String, &crate::forge::model::BufferPoolModel>,
) -> Result<(), DeployError> {
    for device in cfg.topology.values() {
        for (machine_name, machine) in device.machines.iter() {
            let Some(tick_period_us) = machine.scheduler.as_ref().and_then(|s| s.tick_period_us)
            else {
                continue;
            };
            for (link_name, link) in machine.links.iter() {
                let Some(burst_pps) = link.burst_pps else {
                    continue;
                };
                let Some((pool_name, slot_count, _variant)) = resolve_link_rx_pool_slot_count(
                    link_name,
                    forge_link_models,
                    pool_registry_full,
                ) else {
                    continue;
                };

                // ── `deploy/link-burst-absorption-insufficient` ──
                // §synth-5-K verbatim:
                //   `slot_count × ticks_per_second / burst_pps < 1.0`
                //   with safety factor 2.0
                // ticks_per_second = 1_000_000 / tick_period_us.
                // Re-arranged to integer math (no float):
                //   slot_count × 1_000_000 < burst_pps × tick_period_us × 2
                // The safety factor lives on the RHS to keep both
                // operands as u64; overflow-safe because all four inputs
                // are u32.
                let drain_capacity_u64 = slot_count as u64 * 1_000_000;
                let burst_load_u64 = burst_pps as u64 * tick_period_us as u64 * 2;
                if drain_capacity_u64 < burst_load_u64 {
                    // drain_per_second = slot_count × ticks_per_second
                    //                  = slot_count × 1_000_000 /
                    //                    tick_period_us
                    // For the message text we expose the effective
                    // drain-per-second WITHOUT the safety factor so the
                    // numbers reflect raw pool capacity; the burst
                    // comparison itself uses the safety factor per
                    // spec.
                    let drain_per_second = (slot_count as u64 * 1_000_000 / tick_period_us as u64)
                        .min(u32::MAX as u64) as u32;
                    return Err(DeployError::LinkBurstAbsorptionInsufficient {
                        machine: machine_name.clone(),
                        link_name: link_name.clone(),
                        pool_name: pool_name.to_string(),
                        slot_count,
                        burst_pps,
                        tick_period_us,
                        drain_per_second,
                    });
                }

                // ── `deploy/link-rx-dispatch-worker-tick-on-high-burst` ──
                // §synth-5-K verbatim:
                //   `rx_dispatch: worker_tick` declared AND
                //   `burst_pps × tick_period_us > slot_count` (one tick
                //   of arrivals overruns the pool).
                // Note the spec compares against tick_period_us in
                // microseconds; one tick = tick_period_us / 1_000_000
                // seconds, so arrivals per tick = burst_pps ×
                // tick_period_us / 1_000_000.
                if matches!(link.resolved_rx_dispatch(), RxDispatch::WorkerTick) {
                    let arrivals_per_tick_u64 =
                        (burst_pps as u64 * tick_period_us as u64) / 1_000_000;
                    if arrivals_per_tick_u64 > slot_count as u64 {
                        let arrivals_per_tick = arrivals_per_tick_u64.min(u32::MAX as u64) as u32;
                        return Err(DeployError::LinkRxDispatchWorkerTickOnHighBurst {
                            machine: machine_name.clone(),
                            link_name: link_name.clone(),
                            pool_name: pool_name.to_string(),
                            slot_count,
                            burst_pps,
                            tick_period_us,
                            arrivals_per_tick,
                        });
                    }
                }
            }
        }
    }
    Ok(())
}

/// SCE Protocol-Synthesis RFC §synth-5-M cross-doc validators for
/// reassembly-variant buffer pools bound to deploy-declared links.
///
/// Six codes ride through this one entry point;
/// each fires from a join of `deploy.links.<X>` → forge `<sce:link
/// name=X>` → its `<sce:rx-pool ref=Y>` → `BufferPoolModel` for Y
/// (resolved via [`resolve_link_rx_pool_slot_count`]). The validators
/// emit [`crate::forge::error::ValidationError`] rather than
/// [`DeployError`] because the spec anchor (§synth-5-M) lives in the forge
/// kinds catalog, not the deploy schema chapter — and the
/// `mem/*` + `reassembly/*` slash-paths align with the validation
/// stage in `[[SCE_ERROR_CONTRACT]]`.
///
/// Each validator silent-skips on absent inputs. The
/// six are ordered by spec line in the same way the diagnostic catalog
/// presents them, so a deterministic first-failure return reproduces
/// the catalog reading order.
///
/// Reassembly-specific axes use the bound pool's
/// [`crate::forge::model::BufferPoolVariant::Reassembly`] config; the
/// "regular RX pool" axis (codes #3 expected-fragmentation-rate-high
/// uses `(expected_p99 - regular_pool.slot_size) / expected_p99 >
/// 0.25` per §synth-5-M) walks every `BufferPoolVariant::Default`
/// pool bound to the link by scanning both rx_pool and tx_pool refs
/// for completeness, but silent-skips when no Default
/// pool is bound to the link — the formula references "the regular
/// RX pool's slot_size" which doesn't exist for the link in that
/// scenario.
pub fn validate_reassembly_cross_doc(
    cfg: &DeployConfig,
    forge_link_models: &std::collections::HashMap<String, &crate::forge::model::LinkModel>,
    pool_registry_full: &std::collections::HashMap<String, &crate::forge::model::BufferPoolModel>,
    // Orchestrator-resolved listener-link set
    // (`<link_name>` for every `session_arming` link whose machine's
    // source SCXML carries any `Accepting.*` substate). Drives the
    // session_arming branch of the #4 check below: when the bound
    // link is a listener, the binding silently rebinds to the
    // synthesized `established_session` sibling (RFC §synth-5-C);
    // when it is not, the binding
    // has no valid landing site and the validator fires
    // `reassembly/binding-on-unpaired-listener` in place of the
    // historic `reassembly/untrusted-link-binding` for the
    // session-arming subcase.
    //
    // Pass `&BTreeSet::new()` from deploy-unaware test paths and
    // single-doc compile paths (no SCXML axis available); the
    // session_arming branch then ALWAYS falls through to the
    // `binding-on-unpaired-listener` code, surfacing the binding
    // mistake at the only check that can reach it. Untrusted +
    // EstablishedSession branches are unaffected by this parameter.
    listener_links: &std::collections::BTreeSet<String>,
) -> Result<(), Box<crate::forge::error::ValidationError>> {
    use crate::forge::error::ValidationError;
    use crate::forge::model::BufferPoolVariant;

    for device in cfg.topology.values() {
        for (machine_name, machine) in device.machines.iter() {
            // Scheduler-derived inputs for #6 stage-copy-wcet (§synth-5-M).
            // Silent-skip when any input absent.
            let worker_slot_budget_us = machine
                .scheduler
                .as_ref()
                .and_then(|s| s.worker_slot_budget_us);
            let (clock_freq_mhz, memcpy_cycles_per_byte) =
                machine.platform.as_ref().map_or((None, None), |p| {
                    (p.clock_freq_mhz, p.memcpy_cycles_per_byte)
                });

            for (link_name, link) in machine.links.iter() {
                let Some((pool_name, _slot_count, variant)) = resolve_link_rx_pool_slot_count(
                    link_name,
                    forge_link_models,
                    pool_registry_full,
                ) else {
                    continue;
                };
                // accept_stage_copy_rate lookup — same join the
                // resolver did, surfacing the forge LinkModel reference
                // for the opt-out semantics. The lookup cannot fail
                // when the resolver succeeded (3-way join shares the
                // first step).
                let forge_link = forge_link_models.get(link_name).copied();
                // Re-fetch the full BufferPoolModel for slot_size and
                // reassembly-specific config; the resolver returns only
                // slot_count + variant ref to keep its signature lean.
                // Both halves come from the same registry entry, so the
                // second lookup is O(1) and cannot fail when the
                // resolver succeeded.
                let pool = pool_registry_full.get(pool_name).expect(
                    "resolver succeeded ⇒ pool present in registry; \
                     consistent map view assumed",
                );
                let slot_size = pool.slot_size;

                // ── #1 mem/reassembly-slot-size-below-declared-mtu ──
                // §synth-5-M. Applies to ANY RX-bound pool (the
                // happy-path datagram must fit in a single slot,
                // regardless of variant). Silent-skip when mtu_bytes
                // is absent — the under-approximation already lives
                // on `MeshDeployLinkMtuMissingOnFragmentingLink` at
                // parse time.
                if let Some(mtu_bytes) = link.mtu_bytes {
                    if slot_size < mtu_bytes {
                        return Err(Box::new(
                            ValidationError::MemReassemblySlotSizeBelowDeclaredMtu {
                                pool_name: pool_name.to_string(),
                                slot_size,
                                mtu_bytes,
                                machine: machine_name.clone(),
                                link_name: link_name.clone(),
                            },
                        ));
                    }
                }

                // ── Reassembly-variant-only checks (#2/#4/#5) ──
                // §synth-5-M applies
                // only when the bound pool carries the
                // `BufferPoolVariant::Reassembly` discriminator. The
                // `Default` arm silent-skips them entirely; this
                // matches the spec's "reassembly pool bound to a
                // link" framing — non-reassembly bindings are
                // governed by the spec's §synth-5-K / §synth-5-E plain RX
                // pathways.
                if let BufferPoolVariant::Reassembly(reassembly_cfg) = variant {
                    // ── #2 reassembly/max-fragments-insufficient-for-mtu ──
                    // §synth-5-M verbatim. Silent-skip when
                    // link.mtu_bytes absent (same reasoning as #1).
                    if let Some(mtu_bytes) = link.mtu_bytes {
                        let required = (reassembly_cfg.max_fragments_per_message as u64
                            * mtu_bytes as u64)
                            .min(u32::MAX as u64) as u32;
                        if slot_size < required {
                            return Err(Box::new(
                                ValidationError::ReassemblyMaxFragmentsInsufficientForMtu {
                                    pool_name: pool_name.to_string(),
                                    slot_size,
                                    max_fragments_per_message: reassembly_cfg
                                        .max_fragments_per_message,
                                    mtu_bytes,
                                    required,
                                    machine: machine_name.clone(),
                                    link_name: link_name.clone(),
                                },
                            ));
                        }
                    }

                    // ── #4 reassembly/untrusted-link-binding +
                    //    reassembly/binding-on-unpaired-listener ──
                    //
                    // §synth-5-M frames `untrusted-link-
                    // binding` as the rejection for non-
                    // `established_session` bindings; §synth-5-M
                    // (`binding-on-unpaired-listener`)
                    // narrows the `session_arming` subcase to the
                    // listener-pair-aware path. Routing:
                    //
                    //   trust_class = EstablishedSession → pass
                    //   trust_class = SessionArming + listener →
                    //     silent-pass (binding rebinds to the
                    //     synthesized Sibling EstablishedSession
                    //     instance, RFC §synth-5-C)
                    //   trust_class = SessionArming + non-listener →
                    //     fire `reassembly/binding-on-unpaired-listener`
                    //   trust_class = Untrusted → fire
                    //     `reassembly/untrusted-link-binding`
                    //     (Untrusted-only since the listener-pair split)
                    //
                    // Silent-skip when domain_attrs entirely absent
                    // — that scenario is named by #5 below.
                    if let Some(domain) = link.domain_attrs.as_ref() {
                        match domain.trust_class {
                            TrustClass::EstablishedSession => {
                                // Happy path — reassembly binding is
                                // valid on post-handshake trust class.
                            }
                            TrustClass::SessionArming => {
                                if !listener_links.contains(link_name) {
                                    // No `Accepting.*` substate on
                                    // the machine's source SCXML;
                                    // the listener-pair walker did
                                    // not synthesize the Sibling
                                    // EstablishedSession instance,
                                    // so the binding has no valid
                                    // landing site. RFC §synth-5-M.
                                    return Err(Box::new(
                                        ValidationError::ReassemblyBindingOnUnpairedListener {
                                            pool_name: pool_name.to_string(),
                                            machine: machine_name.clone(),
                                            link_name: link_name.clone(),
                                        },
                                    ));
                                }
                                // Listener — binding auto-rebinds to
                                // the synthesized Sibling
                                // EstablishedSession instance. Falls
                                // through to subsequent checks
                                // (#3 stage-copy rate, #6 stage-copy
                                // WCET) which evaluate against the
                                // same field set.
                            }
                            TrustClass::Untrusted => {
                                return Err(Box::new(
                                    ValidationError::ReassemblyUntrustedLinkBinding {
                                        pool_name: pool_name.to_string(),
                                        trust_class: domain.trust_class.as_str().to_string(),
                                        machine: machine_name.clone(),
                                        link_name: link_name.clone(),
                                    },
                                ));
                            }
                        }
                    } else {
                        // ── #5 reassembly/trust-class-missing-on-fragmenting-link ──
                        // §synth-5-M:
                        // domain_attrs absent on a reassembly-bound
                        // link triggers the diagnostic; the
                        // "declared without trust_class" case is
                        // already parse-rejected by
                        // `LinkDomainAttrs.trust_class` required-when-
                        // block-declared shape (parse-time).
                        return Err(Box::new(
                            ValidationError::ReassemblyTrustClassMissingOnFragmentingLink {
                                pool_name: pool_name.to_string(),
                                machine: machine_name.clone(),
                                link_name: link_name.clone(),
                            },
                        ));
                    }

                    // ── Declared-consumption — reassembly/
                    //    per-peer-quota-build-invariant-violated ──
                    //
                    // §synth-5-M verbatim:
                    //   `peer_table.capacity × per-peer-quota ≥ slot_count`
                    //
                    // This check lives here (rather than a
                    // reassembly-side consumer) because the
                    // `peer_table.capacity` source is available at
                    // this join.
                    //
                    // Silent-skip when:
                    //   - link.stateless_accept absent (no session_arming
                    //     hardening block on the link — the peer_table
                    //     source is unreachable)
                    //   - stateless_accept.peer_table absent (block
                    //     declared but capacity not enumerated)
                    //   - pool.variant.per_peer_quota == 0 (parse-time
                    //     rejection already covers; defense-in-depth)
                    //
                    // The check fires only when peer_table IS declared
                    // AND the multiplication shortfall is real. Mirrors
                    // the existing `SessionArmingQuotaVsPeerTableInvariantViolated`
                    // discipline at lines 3084-3124 above (same
                    // multiplication structure, different multiplicands).
                    if reassembly_cfg.per_peer_quota > 0 {
                        if let Some(peer_table) = link
                            .stateless_accept
                            .as_ref()
                            .and_then(|sa| sa.peer_table.as_ref())
                        {
                            let pool_slot_count = pool.slot_count;
                            let product =
                                peer_table.capacity as u64 * reassembly_cfg.per_peer_quota as u64;
                            if product < pool_slot_count as u64 {
                                return Err(Box::new(
                                    ValidationError::ReassemblyPerPeerQuotaBuildInvariantViolated {
                                        pool_name: pool_name.to_string(),
                                        slot_count: pool_slot_count,
                                        machine: machine_name.clone(),
                                        link_name: link_name.clone(),
                                        peer_table_capacity: peer_table.capacity,
                                        per_peer_quota: reassembly_cfg.per_peer_quota,
                                        product,
                                    },
                                ));
                            }
                        }
                    }
                }

                // ── pool/stage-copy-accept-rejected-under-forbid ──
                // §synth-5-K — under `forbid` policy, the
                // mere presence of `<sce:accept-stage-copy-rate>` on
                // a link source is a hard error regardless of whether
                // the rate gate would fire. Checked before #3 + #6
                // because spec contract is "the opt-out itself is
                // rejected outright"; deterministic-first-failure
                // walk order surfaces this code before the rate-gate
                // codes when both would apply.
                let policy = machine.resolved_stage_copy_policy();
                if matches!(policy, StageCopyPolicy::Forbid)
                    && forge_link.is_some_and(|l| l.accept_stage_copy_rate)
                {
                    return Err(Box::new(
                        ValidationError::PoolStageCopyAcceptRejectedUnderForbid {
                            machine: machine_name.clone(),
                            link_name: link_name.clone(),
                        },
                    ));
                }

                // ── #3 reassembly/expected-fragmentation-rate-high ──
                //     (or its policy promotion `pool/stage-copy-policy-error`)
                //
                // §synth-5-M verbatim — the formula references
                // "the regular RX pool's slot_size", which is the
                // `BufferPoolVariant::Default` pool bound to the link.
                // Silent-skip when no Default pool
                // is bound — that means the link has no "regular RX"
                // path the formula can reference. When the resolved
                // pool IS the Default variant, use its slot_size.
                //
                // Policy promotion semantics (RFC §synth-5-K):
                //   - `Warn` (default): #3 fires unless the link
                //     declares `<sce:accept-stage-copy-rate>` (opt-out
                //     suppresses the warning per §synth-5-K).
                //   - `Error`: warning promoted to
                //     `pool/stage-copy-policy-error`; opt-out still
                //     suppresses (§synth-5-K).
                //   - `Forbid`: same promotion as `Error`; opt-out
                //     itself was already rejected above, so reaching
                //     this point with `Forbid` implies no opt-out
                //     and the promoted hard error fires.
                if let Some(expected_p99_bytes) = link.expected_p99_bytes {
                    if let BufferPoolVariant::Default = variant {
                        if expected_p99_bytes > slot_size {
                            // rate_percent = (p99 - slot_size) / p99 × 100
                            // Integer math: (p99 - slot_size) × 100 / p99
                            let excess = expected_p99_bytes - slot_size;
                            let rate_percent =
                                (excess as u64 * 100 / expected_p99_bytes as u64) as u32;
                            if rate_percent > 25 {
                                let opt_out = forge_link.is_some_and(|l| l.accept_stage_copy_rate);
                                // Opt-out suppresses the diagnostic
                                // under `warn` and `error` per §synth-5-K.
                                // Under `forbid` the
                                // opt-out was rejected above so this
                                // branch is unreachable with opt-out
                                // = true on `forbid`.
                                if !opt_out {
                                    return Err(Box::new(match policy {
                                        StageCopyPolicy::Warn => {
                                            ValidationError::ReassemblyExpectedFragmentationRateHigh {
                                                pool_name: pool_name.to_string(),
                                                slot_size,
                                                expected_p99_bytes,
                                                rate_percent,
                                                machine: machine_name.clone(),
                                                link_name: link_name.clone(),
                                            }
                                        }
                                        StageCopyPolicy::Error
                                        | StageCopyPolicy::Forbid => {
                                            ValidationError::PoolStageCopyPolicyError {
                                                pool_name: pool_name.to_string(),
                                                slot_size,
                                                expected_p99_bytes,
                                                rate_percent,
                                                machine: machine_name.clone(),
                                                link_name: link_name.clone(),
                                                policy: policy.as_str().to_string(),
                                            }
                                        }
                                    }));
                                }
                            }
                        }
                    }
                }

                // ── #6 reassembly/stage-copy-wcet-exceeds-slot-budget ──
                // §synth-5-M verbatim. Four inputs required:
                // expected_p99_bytes (link), memcpy_cycles_per_byte +
                // clock_freq_mhz (platform), worker_slot_budget_us
                // (scheduler). Silent-skip on any absence — the
                // formula has no meaningful interpretation otherwise.
                if let (
                    Some(expected_p99_bytes),
                    Some(memcpy_cycles_per_byte),
                    Some(clock_freq_mhz),
                    Some(worker_slot_budget_us),
                ) = (
                    link.expected_p99_bytes,
                    memcpy_cycles_per_byte,
                    clock_freq_mhz,
                    worker_slot_budget_us,
                ) {
                    // stage_copy_wcet_us = bytes × cycles_per_byte /
                    //                      clock_freq_mhz
                    // Cycles ÷ MHz = microseconds (1 MHz = 1 cycle/us).
                    // Use f64 for the intermediate product to avoid
                    // overflow on large p99; round half-up to u32.
                    let stage_copy_wcet_us = ((expected_p99_bytes as f64
                        * memcpy_cycles_per_byte as f64)
                        / clock_freq_mhz as f64)
                        .ceil()
                        .min(u32::MAX as f64) as u32;
                    if stage_copy_wcet_us > worker_slot_budget_us {
                        return Err(Box::new(
                            ValidationError::ReassemblyStageCopyWcetExceedsSlotBudget {
                                machine: machine_name.clone(),
                                link_name: link_name.clone(),
                                expected_p99_bytes,
                                memcpy_cycles_per_byte,
                                clock_freq_mhz,
                                worker_slot_budget_us,
                                stage_copy_wcet_us,
                            },
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

/// SCE Protocol-Synthesis RFC §synth-5-K — stateless_accept extern
/// allowlist (C13 deferred-2). For each link with a `stateless_accept`
/// block, the `hmac_extern` + `rng_extern` symbol names must be
/// present in the §synth-5-I baseline intrinsics whitelist
/// ([`crate::forge::intrinsic_registry::BASELINE_SYMBOLS`]) OR in the
/// passed `plugin_symbols` slice (target_plugin-loaded entries per the
/// §synth-5-I plugin loader). When the symbol is in neither, the validator returns
/// [`DeployError::StatelessAcceptExternNotWhitelisted`] carrying the
/// sorted union of baseline + plugin names as `Fix::ReplaceOneOf`
/// candidates.
///
/// Lives at the orchestrator level because target-plugin loading is
/// deploy-driven, mirroring the target-plugin loader precedent — the baseline
/// whitelist is a compile-time const, but the plugin set varies per
/// deploy.
pub fn validate_stateless_accept_externs(
    cfg: &DeployConfig,
    plugin_symbols: &[crate::forge::target_plugin::PluginSymbol],
) -> Result<(), DeployError> {
    use crate::forge::intrinsic_registry::{lookup_symbol, BASELINE_SYMBOLS};

    let plugin_has = |name: &str| plugin_symbols.iter().any(|s| s.name == name);
    let resolved = |name: &str| lookup_symbol(name).is_some() || plugin_has(name);

    // Closed-set candidates = sorted union of baseline + plugin names.
    // Built lazily on first miss so the happy path stays allocation-
    // free. The union is sorted because the wire payload's
    // `Fix::ReplaceOneOf` ride determinism matters for byte-stable
    // golden tests (FixCarriesCandidates non_overlap_class).
    let build_candidates = || -> Vec<String> {
        let mut out: Vec<String> = BASELINE_SYMBOLS
            .iter()
            .map(|s| s.name.to_string())
            .collect();
        for ps in plugin_symbols {
            out.push(ps.name.clone());
        }
        out.sort();
        out.dedup();
        out
    };

    for device in cfg.topology.values() {
        for (machine_name, machine) in device.machines.iter() {
            for (link_name, link) in machine.links.iter() {
                let Some(sa) = link.stateless_accept.as_ref() else {
                    continue;
                };
                for (role, extern_name) in [("hmac", &sa.hmac_extern), ("rng", &sa.rng_extern)] {
                    if !resolved(extern_name) {
                        return Err(DeployError::StatelessAcceptExternNotWhitelisted {
                            machine: machine_name.clone(),
                            link_name: link_name.clone(),
                            extern_name: extern_name.clone(),
                            role: role.to_string(),
                            candidates: build_candidates(),
                        });
                    }
                }
            }
        }
    }
    Ok(())
}

/// SCE Mesh §mesh-14 (SCE Protocol-Synthesis RFC §synth-5-K) — when a machine declares a
/// `platform:` block, the `class` axis (`mcu` / `ap`) and the `os`
/// axis must be mutually admissible per [`PlatformClass::admits_os`].
/// `class: mcu` admits only `bare_metal` / `rtos`; `class: ap` admits
/// only the general-purpose OS values (`linux`, `qnx`, `macos`,
/// `freebsd`, `windows`).
///
/// Enforced at parse time so a contradictory pairing (e.g. `class: mcu` +
/// `os: linux`) cannot reach the codegen-matrix walker (RFC §synth-5-J-4 /
/// §synth-5-J-5) that consumes `class` to gate MCU-only kinds.
fn validate_platform_class_os_consistency(cfg: &DeployConfig) -> Result<(), DeployError> {
    for device in cfg.topology.values() {
        for (machine_name, machine) in device.machines.iter() {
            let Some(platform) = machine.platform.as_ref() else {
                continue;
            };
            if !platform.class.admits_os(platform.os) {
                return Err(DeployError::PlatformClassOsMismatch {
                    machine: machine_name.clone(),
                    class: platform.class.as_str(),
                    os: platform.os.as_str(),
                });
            }
        }
    }
    Ok(())
}

/// SCE Mesh §mesh-14 (SCE Protocol-Synthesis RFC §synth-5-K) — when a
/// machine's scheduler runs in cooperative mode, `worker_stack_budget`
/// is REQUIRED. The cooperative worker drives `<send>` queue draining
/// inside a fixed stack frame; without an authored bound the codegen
/// has no static budget to check TLV-decode recursion against, and a
/// malformed TLV-chain could silently overflow at runtime.
///
/// Rejected at parse time so a `kind: cooperative` block cannot reach
/// the §synth-5-J-1 cooperative tick template emitter without a budget.
fn validate_scheduler_cooperative_stack_budget(cfg: &DeployConfig) -> Result<(), DeployError> {
    for device in cfg.topology.values() {
        for (machine_name, machine) in device.machines.iter() {
            let Some(sched) = machine.scheduler.as_ref() else {
                continue;
            };
            if matches!(sched.kind, SchedulerKind::Cooperative)
                && sched.worker_stack_budget.is_none()
            {
                return Err(DeployError::SchedulerCooperativeMissingStackBudget {
                    machine: machine_name.clone(),
                });
            }
        }
    }
    Ok(())
}

/// SCE Protocol-Synthesis RFC §synth-5-K (`deploy/worker-slot-budget-missing`)
/// — when a machine's scheduler runs in cooperative mode,
/// `worker_slot_budget_us` is REQUIRED. The per-slot WCET ceiling feeds
/// the §synth-5-B aggregate WCET check and the cooperative slot-count
/// derivation; without it the build cannot bound TLV/algorithm worst-
/// case execution time per tick, and the slot-count vs worker-count
/// invariant cannot be enforced.
fn validate_worker_slot_budget_required_when_cooperative(
    cfg: &DeployConfig,
) -> Result<(), DeployError> {
    for device in cfg.topology.values() {
        for (machine_name, machine) in device.machines.iter() {
            let Some(sched) = machine.scheduler.as_ref() else {
                continue;
            };
            if matches!(sched.kind, SchedulerKind::Cooperative)
                && sched.worker_slot_budget_us.is_none()
            {
                return Err(DeployError::SchedulerCooperativeMissingSlotBudget {
                    machine: machine_name.clone(),
                });
            }
        }
    }
    Ok(())
}

/// SCE Protocol-Synthesis RFC §synth-5-K
/// (`deploy/keepalive-jitter-budget-missing`) — when a machine's
/// scheduler runs in cooperative mode, `keepalive_jitter_budget_us` is
/// REQUIRED. The sum of worst-case slot budgets in one tick window must
/// fit inside this bound; without an authored ceiling, the §synth-5-B
/// aggregate WCET consumer cannot enforce keepalive emission jitter
/// limits and zenoh peers may drop liveliness tokens under scheduler
/// stress.
fn validate_keepalive_jitter_required_when_cooperative(
    cfg: &DeployConfig,
) -> Result<(), DeployError> {
    for device in cfg.topology.values() {
        for (machine_name, machine) in device.machines.iter() {
            let Some(sched) = machine.scheduler.as_ref() else {
                continue;
            };
            if matches!(sched.kind, SchedulerKind::Cooperative)
                && sched.keepalive_jitter_budget_us.is_none()
            {
                return Err(
                    DeployError::SchedulerCooperativeMissingKeepaliveJitterBudget {
                        machine: machine_name.clone(),
                    },
                );
            }
        }
    }
    Ok(())
}

/// SCE Protocol-Synthesis RFC §synth-5-Q (Session runtime) — the
/// `session_runtime:` block configures the runtime a `tokio` host creates for
/// the machine's sessions.
///
/// - `cooperative` and `rt` create no such runtime, so the block under either
///   is refused (`deploy/scheduler-session-runtime-not-applicable`).
/// - `drive: worker-pool` needs `worker_threads` of at least 1, and
///   `worker_threads` is meaningless without it
///   (`deploy/scheduler-worker-threads-invalid`).
/// - `rx_busy_poll_us` is at least 1, and a wait that spins longer than a tick
///   contradicts the tick the same scheduler declares, so it is no more than
///   `tick_period_us` when that is stated
///   (`deploy/scheduler-rx-busy-poll-invalid`).
///
/// A scheduler with no block is not looked at: the block is optional, and
/// absence emits nothing.
fn validate_scheduler_session_runtime(cfg: &DeployConfig) -> Result<(), DeployError> {
    for device in cfg.topology.values() {
        for (machine_name, machine) in device.machines.iter() {
            let Some(sched) = machine.scheduler.as_ref() else {
                continue;
            };
            let Some(block) = sched.session_runtime.as_ref() else {
                continue;
            };
            if !matches!(sched.kind, SchedulerKind::Tokio) {
                return Err(DeployError::SchedulerSessionRuntimeNotApplicable {
                    machine: machine_name.clone(),
                    kind: sched.kind.as_str(),
                });
            }
            let fault = match (block.drive, block.worker_threads) {
                (SessionDrive::WorkerPool, None) => Some(WorkerThreadsFault::Missing),
                (SessionDrive::WorkerPool, Some(0)) => Some(WorkerThreadsFault::BelowOne),
                (SessionDrive::OwnThread, Some(_)) => Some(WorkerThreadsFault::WithoutWorkerPool),
                (SessionDrive::WorkerPool, Some(_)) | (SessionDrive::OwnThread, None) => None,
            };
            if let Some(fault) = fault {
                return Err(DeployError::SchedulerWorkerThreadsInvalid {
                    machine: machine_name.clone(),
                    fault,
                    worker_threads: block.worker_threads,
                });
            }
            let busy_poll_fault = match (block.rx_busy_poll_us, sched.tick_period_us) {
                (Some(0), _) => Some(RxBusyPollFault::Zero),
                (Some(budget), Some(tick_period_us)) if budget > tick_period_us => {
                    Some(RxBusyPollFault::ExceedsTick { tick_period_us })
                }
                _ => None,
            };
            if let Some(fault) = busy_poll_fault {
                return Err(DeployError::SchedulerRxBusyPollInvalid {
                    machine: machine_name.clone(),
                    fault,
                    rx_busy_poll_us: block.rx_busy_poll_us.unwrap_or(0),
                });
            }
        }
    }
    Ok(())
}

/// SCE Protocol-Synthesis RFC §synth-5-R (Queryables a machine serves) — a
/// machine's `queryables:` is read once, by
/// [`crate::mesh::queryable::resolve_queryables`], and the first thing it
/// refuses is the error. A machine that declares none is not looked at.
fn validate_queryables(cfg: &DeployConfig) -> Result<(), DeployError> {
    for device in cfg.topology.values() {
        for (machine_name, machine) in device.machines.iter() {
            if machine.queryables.is_empty() {
                continue;
            }
            crate::mesh::queryable::resolve_queryables(machine_name, &machine.queryables)?;
        }
    }
    Ok(())
}

/// SCE Protocol-Synthesis RFC §synth-5-K
/// (`deploy/scheduler-incompatible-with-worker-count`) — when a machine
/// declares more workers than the cooperative scheduler can host in one
/// tick window, raise the deploy-side anchor for the over-subscription.
///
/// The derived slot count is `floor(tick_period_us / worker_slot_budget_us)`.
/// Validator silent-skips when:
/// - `scheduler.kind` is not `cooperative` (tokio/rt use preemption, no
///   slot accounting),
/// - `tick_period_us` is absent (no derivation possible —
///   absent-input silent-skip on missing deploy info),
/// - `worker_slot_budget_us` is absent (already caught by
///   [`validate_worker_slot_budget_required_when_cooperative`]).
///
/// The forge-side anchor for the same axis is `worker/scheduler-unsupported`
/// (spec §synth-5-D), raised during [`crate::compile_forge_with_deploy`]
/// when a Worker doc compiles against a machine without an entry for
/// itself in `machines.<m>.workers` (signals: undeclared worker, scheduler
/// cannot account for it).
/// SCE Protocol-Synthesis RFC §synth-5-N — paired
/// validators for the multi-link concurrency contract on the
/// cooperative-scheduler path.
///
/// **#1 `link/concurrent-count-exceeds-scheduler-slots`** (MCU-only
/// per §synth-5-N prose, gated on `platform.class: mcu`). The
/// per-tick slot ceiling is
/// `floor(tick_period_us / per_link_budget_us)`,
/// mirroring [`validate_machine_scheduler_worker_capacity`]. Fires
/// when `links.len() > slot_count`.
///
/// **#2 `link/per-link-budget-exceeds-tick-period`** (all classes —
/// the sanity check is "a single link's budget can't exceed one
/// tick" regardless of platform). Fires when
/// `per_link_budget_us > tick_period_us`.
///
/// Both silent-skip when any of the following are absent:
///   - `scheduler.kind` != `cooperative` (tokio/rt use preemption;
///     spec §synth-5-N AP path uses `tokio::spawn` per link — no slot
///     accounting),
///   - `tick_period_us` absent,
///   - `per_link_budget_us` absent (single-doc
///     compile paths + machines that opt out of the budget cap
///     silent-skip).
///
/// Returns the first failure (deterministic order: devices →
/// machines → per-link budget check first → slot count second).
fn validate_machine_scheduler_link_concurrency(cfg: &DeployConfig) -> Result<(), DeployError> {
    for device in cfg.topology.values() {
        for (machine_name, machine) in device.machines.iter() {
            let Some(sched) = machine.scheduler.as_ref() else {
                continue;
            };
            if !matches!(sched.kind, SchedulerKind::Cooperative) {
                continue;
            }
            let (Some(tick_period_us), Some(per_link_budget_us)) =
                (sched.tick_period_us, sched.per_link_budget_us)
            else {
                continue;
            };

            // ── #2 `link/per-link-budget-exceeds-tick-period` ──
            // §synth-5-N verbatim. All cooperative-scheduled
            // platforms, regardless of class. Single-link sanity
            // check (literal code-name reading).
            if per_link_budget_us > tick_period_us {
                return Err(DeployError::LinkPerLinkBudgetExceedsTickPeriod {
                    machine: machine_name.clone(),
                    per_link_budget_us,
                    tick_period_us,
                });
            }

            // ── #1 `link/concurrent-count-exceeds-scheduler-slots` ──
            // §synth-5-N verbatim, MCU-only. AP cooperative
            // schedulers (rare) use `tokio::spawn` per link per §synth-5-N
            // — no slot accounting. Silent-skip when
            // platform.class != mcu OR platform entirely absent.
            let is_mcu = machine
                .platform
                .as_ref()
                .is_some_and(|p| matches!(p.class, PlatformClass::Mcu));
            if !is_mcu {
                continue;
            }
            if per_link_budget_us == 0 {
                continue;
            }
            let slot_count = tick_period_us / per_link_budget_us;
            let link_count = machine.links.len() as u32;
            if link_count > slot_count {
                return Err(DeployError::LinkConcurrentCountExceedsSchedulerSlots {
                    machine: machine_name.clone(),
                    link_count,
                    slot_count,
                    tick_period_us,
                    per_link_budget_us,
                });
            }
        }
    }
    Ok(())
}

fn validate_machine_scheduler_worker_capacity(cfg: &DeployConfig) -> Result<(), DeployError> {
    for device in cfg.topology.values() {
        for (machine_name, machine) in device.machines.iter() {
            let Some(sched) = machine.scheduler.as_ref() else {
                continue;
            };
            if !matches!(sched.kind, SchedulerKind::Cooperative) {
                continue;
            }
            let (Some(tick_period_us), Some(worker_slot_budget_us)) =
                (sched.tick_period_us, sched.worker_slot_budget_us)
            else {
                continue;
            };
            if worker_slot_budget_us == 0 {
                continue;
            }
            let slot_count = tick_period_us / worker_slot_budget_us;
            let worker_count = machine.workers.len() as u32;
            if worker_count > slot_count {
                return Err(DeployError::SchedulerIncompatibleWithWorkerCount {
                    machine: machine_name.clone(),
                    worker_count,
                    slot_count,
                    tick_period_us,
                    worker_slot_budget_us,
                });
            }
        }
    }
    Ok(())
}

/// SCE Protocol-Synthesis RFC §synth-5-D (`timer/slot-overflow`) — when a
/// machine declares more `Timer` docs under `machines.<m>.timers` than
/// `scheduler.timer_wheel_depth` static wheel slots can accommodate,
/// the build cannot fit the timer set into the wheel at compile time.
///
/// Validator silent-skips when:
/// - `machine.scheduler` is absent (no scheduler declared → no wheel),
/// - `scheduler.timer_wheel_depth` is absent (absent-input
///   silent-skip — the deploy doesn't carry wheel sizing),
/// - `machine.timers` is empty (no timers to overflow).
fn validate_machine_timer_wheel_capacity(cfg: &DeployConfig) -> Result<(), DeployError> {
    for device in cfg.topology.values() {
        for (machine_name, machine) in device.machines.iter() {
            let Some(sched) = machine.scheduler.as_ref() else {
                continue;
            };
            let Some(wheel_depth) = sched.timer_wheel_depth else {
                continue;
            };
            let timer_count = machine.timers.len() as u32;
            if timer_count > wheel_depth {
                return Err(DeployError::TimerSlotOverflow {
                    machine: machine_name.clone(),
                    timer_count,
                    wheel_depth,
                });
            }
        }
    }
    Ok(())
}

/// SCE Mesh §mesh-14 rule 5 — author-declared machine ids must not use the
/// reserved `__sce_synth_invoke__` infix. Synthesized children from
/// `<invoke type="scxml">` inline `<content>` (§mesh-9.6.6) are named
/// `<parent>__sce_synth_invoke__<id>`; a collision would silently
/// shadow or be shadowed by the synthesized peer at runtime, and the
/// partition coverage rules could not tell the two apart.
///
/// **Explicit override carve-out** (§mesh-9.6.6 rule 3): when the author
/// reassigns a synth machine to a different partition, they must also
/// add the synth to `topology.*.machines` so transport codegen can
/// emit the wire. Such an entry carries the reserved infix by
/// construction. It is admitted iff the name matches the synth shape
/// `<parent>__sce_synth_invoke__<id>` where `<parent>` is itself a
/// declared machine — so the entry is provably the projection of an
/// inline invoke that the author intended to distribute, not a typo.
/// Typos that merely contain the infix (no matching parent) continue
/// to fire `PartitionSynthInfixCollision` as before.
fn validate_synth_invoke_infix(cfg: &DeployConfig) -> Result<(), DeployError> {
    // Pre-compute the set of all declared machine ids once — the
    // carve-out below needs a membership check per infix-bearing name.
    let all_machines: std::collections::HashSet<&str> = cfg
        .topology
        .values()
        .flat_map(|d| d.machines.keys().map(String::as_str))
        .collect();
    for device in cfg.topology.values() {
        for name in device.machines.keys() {
            let Some((parent, _)) = name.split_once(SYNTH_INVOKE_INFIX) else {
                continue; // no infix, no collision concern
            };
            if !parent.is_empty() && all_machines.contains(parent) {
                // Explicit override surface — author declares synth
                // under a non-parent partition, a sibling topology
                // entry for it is required so transport codegen can
                // emit channels. Admit.
                continue;
            }
            return Err(DeployError::PartitionSynthInfixCollision {
                machine: name.clone(),
            });
        }
    }
    Ok(())
}

/// SCE_MESH.md §mesh-14 rules 7-10 — structural checks on `partitions:`
/// that do not require SCXML cross-reference. Rule 6 (duplicate
/// partition names) is enforced at deserialization time via the
/// custom [`PartitionMap`] visitor; rules 1, 2, 5, 11 (coverage,
/// default-partition discipline, synthesized-invoke infix collision,
/// nested-parallel partitioning) require SCXML inspection and land
/// in a later phase. This validator is a no-op when `partitions:` is
/// absent.
/// SCE_MESH §mesh-14 arch-debt #4 closure helper — partition names are
/// emitted as a C++ namespace segment (`P_<partition>`) by codegen, so
/// they must be valid C++ identifiers. Mirrors the C/C++ identifier
/// rule: first character is a letter (ASCII) or underscore, subsequent
/// characters are letters, digits, or underscores. Unicode identifiers
/// (`u8R"(..."` syntax) are intentionally not accepted — the underlying
/// codegen also emits machine names verbatim, so partition naming
/// should follow the same conservative subset.
fn is_cpp_identifier(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn validate_partitions_schema(cfg: &DeployConfig) -> Result<(), DeployError> {
    let Some(partitions) = &cfg.partitions else {
        return Ok(());
    };

    // Build a device lookup: machine_name → device_name. Device names
    // themselves live as HashMap keys in cfg.topology; the lookup is
    // only needed for rule 7 (multi-device detection).
    let mut machine_device: BTreeMap<&str, &str> = BTreeMap::new();
    for (device_name, device) in &cfg.topology {
        for machine_name in device.machines.keys() {
            machine_device.insert(machine_name.as_str(), device_name.as_str());
        }
    }

    // SCE_MESH.md §mesh-14.4 × §mesh-14 — SOME/IP server pool machines cannot be
    // partitioned. Pool semantics scope one router to N SOME/IP sessions
    // on a single process; partition semantics split one machine across
    // M OS processes. deploy.yaml defines neither a pool-of-partitions
    // nor a partition-of-pools, so the parser rejects the combination
    // at the machine-listing site instead of accepting a shape whose
    // runtime behaviour is undefined. Pre-build the pool-machine set so
    // the per-partition loop below is one BTreeSet::contains per listed
    // machine rather than a nested topology walk.
    let pool_machines: std::collections::BTreeSet<&str> = cfg
        .topology
        .values()
        .flat_map(|device| device.machines.iter())
        .filter_map(|(name, m)| {
            m.server
                .as_ref()
                .and_then(|s| s.instances.as_ref())
                .map(|_| name.as_str())
        })
        .collect();

    // Rules 7, 9, 10 operate per-partition. Collect the (unit, partition)
    // pairs for rule 8 across all partitions so two partitions claiming
    // the same unit produce one diagnostic with both partition names.
    let mut unit_owners: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for (partition_name, decl) in partitions.iter() {
        // SCE_MESH §mesh-14 arch-debt #4 closure — codegen bakes the
        // partition name into `SCE::Generated::<machine>::P_<partition>`.
        // A name that is not a legal C++ identifier (starts with a
        // digit, contains hyphens / dots / spaces / etc.) would emit
        // non-compiling generated code. Detected at deploy parse so
        // the failure surfaces before codegen rather than at gcc.
        if !is_cpp_identifier(partition_name) {
            return Err(DeployError::PartitionNameNotIdentifier {
                partition: partition_name.clone(),
            });
        }

        // Rule 10 — empty partition. Checked first so it pre-empts the
        // rule-9 check (which would read no entries and pass vacuously).
        if decl.contains.parallel_regions.is_empty() && decl.contains.invokes.is_empty() {
            return Err(DeployError::PartitionEmpty {
                partition: partition_name.clone(),
            });
        }

        // §mesh-14 L2729-2730 — `transport_binding:` must name a transport
        // whose primary purpose is same-machine IPC. Unknown names and
        // known-but-incapable transports both fall here, with `reason`
        // telling the two shapes apart so the diagnostic is self-
        // explaining without the reader needing to cross-reference the
        // registry. Absent ⇒ skip (§mesh-14 L2730 defaults apply at codegen
        // time).
        if let Some(transport_name) = decl.transport_binding.as_deref() {
            match crate::mesh::transport::lookup(transport_name) {
                None => {
                    let known_names: Vec<String> = crate::mesh::transport::implemented_names()
                        .iter()
                        .map(|s| (*s).to_string())
                        .collect();
                    return Err(DeployError::PartitionTransportBindingUnsupported {
                        partition: partition_name.clone(),
                        transport: transport_name.to_string(),
                        failure: PartitionTransportBindingFailure::Unknown { known_names },
                    });
                }
                Some(desc) if !desc.supports_inter_partition_ipc => {
                    return Err(DeployError::PartitionTransportBindingUnsupported {
                        partition: partition_name.clone(),
                        transport: transport_name.to_string(),
                        failure: PartitionTransportBindingFailure::Incapable {
                            transport: transport_name.to_string(),
                        },
                    });
                }
                Some(_) => {}
            }
        }

        // §mesh-14 L2731-2732 — `barrier_timeout_ms:` is Option<u32>; `None`
        // / absent selects the W3C normative default of infinity. A
        // finite value of `0` would fire the §mesh-16.5 barrier before any
        // region can report `ParallelRegionDone`, unconditionally
        // raising `error.communication / PARALLEL_BARRIER_TIMEOUT` on
        // every `<parallel>` activation — the knob exists to bound
        // authentic hangs, not to convert barriers into errors. Authors
        // wanting "do not wait" must omit the key and rely on standard
        // SCXML transitions. Root-hosting-only semantics (§synth-5-M
        // "applies only to partitions hosting the root of a
        // `<parallel>`") is SCXML cross-reference scope (§mesh-16.5 runtime)
        // and is not enforced here — schema accept + range check only.
        if let Some(value) = decl.barrier_timeout_ms {
            if value == 0 {
                return Err(DeployError::PartitionBarrierTimeoutInvalid {
                    partition: partition_name.clone(),
                    value,
                    reason: "barrier_timeout_ms (0) would fire the §16.5 parallel-final \
                             barrier before any region can report ParallelRegionDone"
                        .to_string(),
                });
            }
        }

        // §mesh-14.4 × §mesh-14 pool-in-partition guard — reject before rule 7
        // so a pool machine listed across multiple devices surfaces the
        // spec-linked message instead of the generic multi-device one.
        // Iteration follows `machines:` author order, matching rule 7's
        // existing walk; a partition that lists multiple pool machines
        // names the first in source order, which is stable across
        // repeat parses of the same file.
        for machine in &decl.machines {
            if pool_machines.contains(machine.as_str()) {
                return Err(DeployError::PartitionPoolMachine {
                    machine: machine.clone(),
                    partition: partition_name.clone(),
                });
            }
        }

        // Rule 7 — single device per partition. Resolve every machine in
        // `machines:` to its host device; if the set has cardinality > 1
        // the partition would span devices. Unknown machines are not
        // rejected here — topology-stage validation catches those with
        // a more precise diagnostic.
        let mut devices: BTreeMap<&str, ()> = BTreeMap::new();
        for machine in &decl.machines {
            if let Some(device) = machine_device.get(machine.as_str()) {
                devices.insert(*device, ());
            }
        }
        if devices.len() > 1 {
            let device_list: Vec<String> = devices.keys().map(|s| s.to_string()).collect();
            return Err(DeployError::PartitionMultiDevice {
                partition: partition_name.clone(),
                devices: device_list,
            });
        }

        // Rule 9 — every `contains:` entry must reference a machine in
        // the partition's own `machines:` list. Using a BTreeSet so
        // membership checks are O(log n) without allocation per
        // contained entry.
        let listed: std::collections::BTreeSet<&str> =
            decl.machines.iter().map(|s| s.as_str()).collect();
        for region in &decl.contains.parallel_regions {
            if !listed.contains(region.machine.as_str()) {
                return Err(DeployError::PartitionMachineNotListed {
                    partition: partition_name.clone(),
                    machine: region.machine.clone(),
                });
            }
            let key = format!("parallel_region:{}/{}", region.machine, region.region);
            unit_owners
                .entry(key)
                .or_default()
                .push(partition_name.clone());
        }
        for invoke in &decl.contains.invokes {
            if !listed.contains(invoke.machine.as_str()) {
                return Err(DeployError::PartitionMachineNotListed {
                    partition: partition_name.clone(),
                    machine: invoke.machine.clone(),
                });
            }
            let key = format!("invoke:{}/{}", invoke.machine, invoke.invoke);
            unit_owners
                .entry(key)
                .or_default()
                .push(partition_name.clone());
        }
    }

    // Rule 8 — each unit belongs to exactly one partition. Report the
    // first unit observed in more than one partition with all owners
    // named so authors fix the collision in one edit.
    for (unit, owners) in &unit_owners {
        if owners.len() > 1 {
            return Err(DeployError::PartitionUnitDuplicate {
                unit: unit.clone(),
                partitions: owners.clone(),
            });
        }
    }

    Ok(())
}

/// Reject any `discovery:` top-level block (SCE Mesh §mesh-3.3 invariant,
/// §mesh-13 rejected list). Parsed as opaque [`serde_yaml_ng::Value`] so an authored
/// `discovery:` key lands here rather than triggering the generic
/// `deny_unknown_fields` message; the validator produces a spec-linked
/// diagnostic that names the replacement mechanisms (§mesh-14.4 binding
/// value-field placeholders for per-binding runtime target selection,
/// external OEM config for transport-level peer discovery). `null` /
/// absent discovery values deserialise as `None` and pass through.
fn validate_discovery_not_supported(cfg: &DeployConfig) -> Result<(), DeployError> {
    // §mesh-3.3: transport-native routing is the source of truth for peer
    // availability, so there is no SCE-side discovery config to interpret.
    // Absence is the only supported state; anything authored is an error.
    let Some(value) = &cfg.discovery else {
        return Ok(());
    };
    Err(DeployError::DiscoveryNotSupported {
        content_kind: summarize_discovery_content(value),
    })
}

/// Render a short, deterministic description of the rejected
/// `discovery:` content. Used in both the `thiserror` message (so the
/// author sees what was rejected) and the diagnostic `key_fragments`
/// (so two different authored shapes get distinct fnv1a ids).
fn summarize_discovery_content(value: &serde_yaml_ng::Value) -> String {
    use serde_yaml_ng::Value;
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(_) => "scalar bool".to_string(),
        Value::Number(_) => "scalar number".to_string(),
        Value::String(_) => "scalar string".to_string(),
        Value::Sequence(_) => "sequence".to_string(),
        Value::Mapping(map) if map.is_empty() => "empty object".to_string(),
        Value::Mapping(map) => {
            let mut keys: Vec<String> = map
                .keys()
                .map(|k| match k {
                    Value::String(s) => s.clone(),
                    other => format!("{other:?}"),
                })
                .collect();
            keys.sort();
            format!("object with keys [{}]", keys.join(", "))
        }
        Value::Tagged(_) => "tagged value".to_string(),
    }
}

/// Walk every device that declared a `transports.dds.qos:` overlay and
/// reject values that declare a DDS default (SCE_MESH.md §mesh-8.2).
///
/// The overlay's *shape* is already closed by `deny_unknown_fields`: a
/// deployment reaching for `reliability:` or `durability:` cannot parse.
/// This validator covers the other half — a field that parses but says
/// nothing.
fn validate_dds_qos(cfg: &DeployConfig) -> Result<(), DeployError> {
    use std::collections::BTreeMap;
    let mut by_device: BTreeMap<&str, &DdsQosConfig> = BTreeMap::new();
    for (device_name, device) in cfg.topology.iter() {
        if let Some(qos) = device.transports.dds.as_ref().and_then(|d| d.qos.as_ref()) {
            by_device.insert(device_name.as_str(), qos);
        }
    }
    for (device, qos) in by_device {
        if let Some(reason) = qos.validation_error() {
            return Err(DeployError::InvalidDdsQos {
                device: device.to_string(),
                reason,
            });
        }
    }
    Ok(())
}

/// Walk every device that declared a `transports.custom_tcp:` block and
/// reject socket-layer values that would disable what they configure
/// (SCE_MESH.md §mesh-16.8.3). Parse time, like its siblings — the
/// alternative is a `listen(fd, 0)` whose only symptom is that every
/// peer connection is refused.
fn validate_custom_tcp_socket(cfg: &DeployConfig) -> Result<(), DeployError> {
    use std::collections::BTreeMap;
    // Deterministic order so the first reported violation is stable —
    // the topology map is a HashMap.
    let mut by_device: BTreeMap<&str, &CustomTcpTransportConfig> = BTreeMap::new();
    for (device_name, device) in cfg.topology.iter() {
        if let Some(tcp) = device.transports.custom_tcp.as_ref() {
            by_device.insert(device_name.as_str(), tcp);
        }
    }
    for (device, tcp) in by_device {
        if let Some(reason) = tcp.validation_error() {
            return Err(DeployError::InvalidCustomTcpSocket {
                device: device.to_string(),
                reason,
            });
        }
    }
    Ok(())
}

/// Walk every machine that declared an explicit `dedup:` section and
/// reject a zero window (SCE_MESH.md §mesh-10.5). Parse time, for the
/// same reason as [`validate_ordering_timings`]: the alternative is a
/// generated `DedupRouterT<0>` whose `static_assert` fires as a C++
/// error pointing at machine-written code.
fn validate_dedup_window(cfg: &DeployConfig) -> Result<(), DeployError> {
    use std::collections::BTreeMap;
    // Deterministic order (sorted by machine name) so the first reported
    // violation is stable across runs — the topology map is a HashMap.
    let mut by_machine: BTreeMap<&str, &DedupConfig> = BTreeMap::new();
    for device in cfg.topology.values() {
        for (machine_name, machine) in &device.machines {
            if let Some(d) = &machine.dedup {
                by_machine.insert(machine_name.as_str(), d);
            }
        }
    }
    for (machine, dedup) in by_machine {
        if let Some(reason) = dedup.validation_error() {
            return Err(DeployError::InvalidDedupWindow {
                machine: machine.to_string(),
                reason,
            });
        }
    }
    Ok(())
}

/// Hold every causal binding to the settings it subsumes and to the
/// topology its view names (docs/adr/0085, sections 3.2 and 3.3). One delivery rule per binding: `ordering:` beside
/// `delivery: causal` is refused, and so is a machine's `dedup:` section
/// when every binding it would reach is causal, since it would read as
/// configured and filter nothing. A causal binding names its group; the
/// group's view names declared instances, holds this instance, and is the
/// same on every binding that names the group, because epoch 0 is one view.
///
/// Walked in sorted order so the first reported conflict is stable.
fn validate_delivery(cfg: &DeployConfig) -> Result<(), DeployError> {
    // §mesh-10.12, the settings: one delivery rule per binding, a group only
    // on a causal binding and a causal binding only with its group, and a
    // view of declared instances that is the same wherever the group is named.
    use std::collections::BTreeMap;
    let conflict = |machine: &str, target: &str, reason: String| DeployError::DeliveryConflict {
        machine: machine.to_string(),
        target: target.to_string(),
        reason,
    };
    // The first declaration of each group, to hold every other to it.
    let mut groups: BTreeMap<&str, (&[String], String)> = BTreeMap::new();
    let devices: BTreeMap<&str, &DeviceConfig> =
        cfg.topology.iter().map(|(n, d)| (n.as_str(), d)).collect();
    for (device_name, device) in &devices {
        let machines: BTreeMap<&str, &MachineConfig> = device
            .machines
            .iter()
            .map(|(n, m)| (n.as_str(), m))
            .collect();
        for (machine_name, machine) in machines {
            let this_instance = format!("{device_name}/{machine_name}");
            let bindings: BTreeMap<&str, &BindingConfig> = machine
                .bindings
                .iter()
                .map(|(t, b)| (t.as_str(), b))
                .collect();
            for (target, binding) in &bindings {
                let target = *target;
                match (binding.delivery, binding.group.as_ref()) {
                    (None, None) => {}
                    (None, Some(_)) => {
                        return Err(conflict(
                            machine_name,
                            target,
                            format!(
                                "binding `{target}` declares `group:` without `delivery: causal`. \
                                 A group is read only on a causal binding; add \
                                 `delivery: causal` or remove `group:`."
                            ),
                        ));
                    }
                    (Some(DeliveryMode::Causal), None) => {
                        return Err(conflict(
                            machine_name,
                            target,
                            format!(
                                "binding `{target}` declares `delivery: causal` without `group:`. \
                                 A causal binding names its group and its initial view \
                                 (`group: {{ name, view }}`)."
                            ),
                        ));
                    }
                    (Some(DeliveryMode::Causal), Some(group)) => {
                        if !binding.ordering.is_none() {
                            return Err(conflict(
                                machine_name,
                                target,
                                format!(
                                    "binding `{target}` declares `ordering: required` beside \
                                     `delivery: causal`. A causal route delivers each change \
                                     once and in causal order by its vectors, which subsumes \
                                     per-source ordering; remove `ordering:` from the binding."
                                ),
                            ));
                        }
                        if let Some(reason) = causal_view_error(cfg, target, group, &this_instance)
                        {
                            return Err(conflict(machine_name, target, reason));
                        }
                        if let Some(reason) =
                            causal_shm_size_error(&devices, machine_name, target, binding)
                        {
                            return Err(conflict(machine_name, target, reason));
                        }
                        if let Err(reason) = causal_pool_members(cfg, target, binding) {
                            return Err(conflict(machine_name, target, reason));
                        }
                        let here = format!("{this_instance} `{target}`");
                        match groups.get(group.name.as_str()) {
                            Some((view, first)) if *view != group.view.as_slice() => {
                                return Err(conflict(
                                    machine_name,
                                    target,
                                    format!(
                                        "binding `{target}` declares the view {:?} for group \
                                         '{}', and {first} declares {:?}. A group has one view \
                                         at epoch 0; declare the same view on every binding \
                                         that names it.",
                                        group.view, group.name, view
                                    ),
                                ));
                            }
                            Some(_) => {}
                            None => {
                                groups.insert(group.name.as_str(), (group.view.as_slice(), here));
                            }
                        }
                    }
                }
            }
            let every_binding_causal = !bindings.is_empty()
                && bindings
                    .values()
                    .all(|b| b.delivery == Some(DeliveryMode::Causal));
            if machine.dedup.is_some() && machine.server.is_none() && every_binding_causal {
                return Err(conflict(
                    machine_name,
                    "",
                    "the `dedup:` section reaches no binding: every binding of the machine is \
                     `delivery: causal`, whose vectors drop a duplicate exactly. Remove the \
                     `dedup:` section."
                        .to_string(),
                ));
            }
        }
    }
    Ok(())
}

/// Refuse `deadline_ms:` on a binding that carries one-way sends ([`BindingConfig::one_way`];
/// docs/adr/0182, D5). The key is the deadline a request takes when its `<param>` gives none
/// (SCE_MESH.md section 9.5), and such a binding holds no request, so the key would read as a
/// bound and bound nothing. Walks machines in name order, and a machine's bindings in target
/// order, so the refusal reported first is the same on every run.
fn validate_one_way_deadlines(cfg: &DeployConfig) -> Result<(), DeployError> {
    let machines: BTreeMap<&str, &MachineConfig> = cfg
        .topology
        .values()
        .flat_map(|device| &device.machines)
        .map(|(name, machine)| (name.as_str(), machine))
        .collect();
    for (machine, config) in machines {
        let mut targets: Vec<(&TargetId, &BindingConfig)> = config.bindings.iter().collect();
        targets.sort_by(|a, b| a.0.cmp(b.0));
        for (target, binding) in targets {
            if let (Some(_), Some(one_way)) = (binding.deadline_ms, binding.one_way()) {
                return Err(DeployError::DeadlineOnOneWayBinding {
                    machine: machine.to_string(),
                    target: target.as_str().to_string(),
                    binding: one_way,
                });
            }
        }
    }
    Ok(())
}

/// One member of a causal group that a causal SOME/IP pool binding reaches,
/// and the pool instance that member is.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CausalPoolMember {
    /// The member as the view names it, `<device>/<machine>`.
    pub member: String,
    /// The member's machine: the `source` of every envelope it sends, its
    /// vector among them, by which the route's answer to that vector finds
    /// the member's instance (docs/adr/0085, section 3.4).
    pub machine: String,
    /// The SOME/IP instance id the member serves.
    pub instance: u16,
}

/// The view members a causal SOME/IP pool binding (`instances:` with
/// `instance_from:`) reaches, each with its pool instance, in the view's
/// order; empty for any other binding.
///
/// A pool binding addresses each message to one instance, chosen by the
/// document's `<param>` for a change. A causal route also sends what no
/// document sends: its vector, to every member of the view, and a repair
/// (docs/adr/0085, sections 3.2 and 3.3). The view names members as
/// `<device>/<machine>`, so the deploy tells which instance a member is by
/// what that machine serves on that device: a `server:` over SOME/IP with
/// exactly one instance, one of the binding's `instances:`. A member the
/// deploy cannot place so is the reason returned, and the deploy is refused.
/// View members of another machine than the target are not in the pool.
pub fn causal_pool_members(
    cfg: &DeployConfig,
    target: &str,
    binding: &BindingConfig,
) -> Result<Vec<CausalPoolMember>, String> {
    let (Some(group), Some(pool)) = (binding.group.as_ref(), binding.instances.as_ref()) else {
        return Ok(Vec::new());
    };
    if binding.delivery != Some(DeliveryMode::Causal) || binding.transport != "someip" {
        return Ok(Vec::new());
    }
    let peer = target.trim_start_matches('#');
    let mut members = Vec::new();
    for member in &group.view {
        let Some((device_name, machine_name)) = member.split_once('/') else {
            continue;
        };
        if machine_name != peer {
            continue;
        }
        let served = cfg
            .topology
            .get(device_name)
            .and_then(|device| device.machines.get(machine_name))
            .and_then(|machine| machine.server.as_ref())
            .filter(|server| server.transport == "someip")
            .and_then(|server| server.instances.as_deref());
        match served {
            Some([instance]) if pool.contains(instance) => members.push(CausalPoolMember {
                member: member.clone(),
                machine: machine_name.to_string(),
                instance: *instance,
            }),
            Some([instance]) => {
                return Err(format!(
                    "binding `{target}` is a causal SOME/IP pool over the instances {pool:?}, and \
                     the view member '{member}' serves instance {instance}, which the pool does \
                     not hold. Add {instance} to the binding's `instances:` or serve one of \
                     them on '{member}'."
                ));
            }
            Some(many) => {
                return Err(format!(
                    "binding `{target}` is a causal SOME/IP pool, and the view member '{member}' \
                     serves the {} instances {many:?}, so the deploy cannot tell which one is the \
                     member. A causal route sends its vector to every member's instance; serve \
                     exactly one instance on '{member}' (`server: {{ instances: [<id>] }}`).",
                    many.len()
                ));
            }
            None => {
                return Err(format!(
                    "binding `{target}` is a causal SOME/IP pool, and the view member '{member}' \
                     declares no SOME/IP `server:` with its instance, so the deploy cannot tell \
                     which instance of the pool it is. A causal route sends its vector to every \
                     member's instance; declare `server: {{ transport: someip, instances: [<id>] \
                     }}` for '{member}'."
                ));
            }
        }
    }
    if members.is_empty() {
        return Err(format!(
            "binding `{target}` is a causal SOME/IP pool, and its group's view names no \
             instance of '{peer}', so the route has no member to send its vector to. Name the \
             members of the pool in the view as `<device>/{peer}`."
        ));
    }
    Ok(members)
}

/// Why a causal shm binding and its peer's causal binding back cannot share
/// one channel layout, or `None`. Each peer of a causal shm pair drains the
/// channel the other creates (docs/adr/0085, section 3.2: the receiving side
/// reads through its router), and opens it with its own binding's arena and
/// ring, so the two bindings declare the same `shm_arena_bytes` and
/// `shm_ring_capacity`. A peer without a causal binding back has no route to
/// read with, and nothing to agree with.
fn causal_shm_size_error(
    devices: &std::collections::BTreeMap<&str, &DeviceConfig>,
    machine_name: &str,
    target: &str,
    binding: &BindingConfig,
) -> Option<String> {
    if binding.transport != "shm" {
        return None;
    }
    let peer = target.trim_start_matches('#');
    let back_target = format!("#{machine_name}");
    let back = devices
        .values()
        .filter_map(|device| device.machines.get(peer))
        .flat_map(|machine| machine.bindings.iter())
        .find(|(t, b)| {
            t.as_str() == back_target
                && b.transport == "shm"
                && b.delivery == Some(DeliveryMode::Causal)
        })
        .map(|(_, b)| b)?;
    for key in ["shm_arena_bytes", "shm_ring_capacity"] {
        if binding.extra.get(key) != back.extra.get(key) {
            return Some(format!(
                "binding `{target}` and the binding `{back_target}` of '{peer}' are the two \
                 ends of one causal shm route, and declare different `{key}`. Each end opens \
                 the channel the other creates with its own layout; declare the same `{key}` \
                 on both."
            ));
        }
    }
    None
}

/// Why a causal binding's group cannot be the view of epoch 0, or `None`:
/// a name, at least one and at most [`MAX_CAUSAL_VIEW`] instances, each
/// named once as `<device>/<machine>` of a declared instance, and this
/// instance among them (every member sends to the route and reads it).
fn causal_view_error(
    cfg: &DeployConfig,
    target: &str,
    group: &CausalGroupConfig,
    this_instance: &str,
) -> Option<String> {
    if group.name.is_empty() {
        return Some(format!(
            "binding `{target}` names a group with an empty `name:`."
        ));
    }
    if group.view.is_empty() || group.view.len() > MAX_CAUSAL_VIEW {
        return Some(format!(
            "binding `{target}` declares a view of {} instances for group '{}'; a view holds \
             1 to {MAX_CAUSAL_VIEW}, the bound of the envelope's causal vector.",
            group.view.len(),
            group.name
        ));
    }
    let mut seen: Vec<&str> = Vec::with_capacity(group.view.len());
    for entry in &group.view {
        if seen.contains(&entry.as_str()) {
            return Some(format!(
                "binding `{target}` names '{entry}' twice in the view of group '{}'; each \
                 instance is one member of the view.",
                group.name
            ));
        }
        seen.push(entry.as_str());
        let declared = entry.split_once('/').is_some_and(|(device, machine)| {
            cfg.topology
                .get(device)
                .is_some_and(|d| d.machines.contains_key(machine))
        });
        if !declared {
            return Some(format!(
                "binding `{target}` names '{entry}' in the view of group '{}', which is no \
                 instance the deploy declares; name each member as `<device>/<machine>`.",
                group.name
            ));
        }
    }
    if !seen.contains(&this_instance) {
        return Some(format!(
            "binding `{target}` declares a view of group '{}' that does not name \
             '{this_instance}'; every member of the group sends to the route and reads it, \
             so the view names this instance.",
            group.name
        ));
    }
    None
}

/// Walk every machine that declared an explicit `ordering:` section and
/// reject zero/Nyquist violations. Runs at parse time so the diagnostic
/// surfaces the offending deploy.yaml line rather than a deferred
/// runtime mis-tick.
fn validate_ordering_timings(cfg: &DeployConfig) -> Result<(), DeployError> {
    use std::collections::BTreeMap;
    // Walk in deterministic order (sorted by machine name) so the first
    // reported violation is stable across runs even though the
    // underlying topology map is a HashMap.
    let mut by_machine: BTreeMap<&str, &OrderingTimings> = BTreeMap::new();
    for device in cfg.topology.values() {
        for (machine_name, machine) in &device.machines {
            if let Some(t) = &machine.ordering {
                by_machine.insert(machine_name.as_str(), t);
            }
        }
    }
    for (machine, timings) in by_machine {
        if let Some(reason) = timings.validation_error() {
            return Err(DeployError::InvalidOrderingTimings {
                machine: machine.to_string(),
                reason,
            });
        }
    }
    Ok(())
}

/// Walk every machine that declared an explicit `liveliness:` section
/// and reject (a) values below [`MIN_LIVELINESS_LEASE_MS`] and (b)
/// machines whose transport-set + partition shape would compile a
/// handler that never fires. Runs at parse time so the diagnostic
/// surfaces the offending deploy.yaml line rather than a deferred
/// runtime misbehaviour.
///
/// The transport-compat check closes the silent-broken window where a
/// `liveliness:`-declared machine carried the `error.communication`
/// handler required by
/// `crate::generator::reject_liveliness_without_handler`
/// but the codegen template emitted zero observer code, leaving the
/// handler unreachable (`feedback_silently_broken_hooks`).
///
/// **Acceptance shapes (post-RFC F.X-4):**
/// - **Zenoh transport (any partition shape).** `sce/live/<machine>` and
///   per-partition `sce/live/<machine>/<partition>` tokens are emitted
///   on every Zenoh binding; row 8 + row 13 always reachable.
/// - **SomeIP transport (any partition shape).** Under F.X-4 D4-shape-1
///   every SOMEIP `liveliness:` opt-in implicitly enables row 8
///   machine-level emission via the F.X-4 sub-range `[0x8280, 0x82FF]`
///   (vsomeip `register_availability_handler` on the machine-level
///   service). Row 13 region-liveness additionally fires when the
///   machine appears across ≥2 sibling partitions (RFC F.X-3); single-
///   partition machines are valid because row 8 alone keeps the silent-
///   broken window closed.
///
/// **Rejection shapes:**
/// - Lease value invalid (any transport).
/// - Neither Zenoh nor SomeIP transport — no observer code emitted at
///   all.
fn validate_liveliness(cfg: &DeployConfig) -> Result<(), DeployError> {
    use std::collections::BTreeMap;
    let mut by_machine: BTreeMap<&str, (&LivelinessConfig, &MachineConfig)> = BTreeMap::new();
    for device in cfg.topology.values() {
        for (machine_name, machine) in &device.machines {
            if let Some(l) = &machine.liveliness {
                by_machine.insert(machine_name.as_str(), (l, machine));
            }
        }
    }
    for (machine_name, (liveliness, machine)) in by_machine {
        if let Some(reason) = liveliness.validation_error() {
            return Err(DeployError::InvalidLiveliness {
                machine: machine_name.to_string(),
                reason,
            });
        }
        let has_zenoh = machine_uses_zenoh_transport(machine);
        let has_someip = machine_uses_someip_transport(machine);
        if has_zenoh {
            // Zenoh path covers row 8 + row 13 unconditionally.
            continue;
        }
        if has_someip {
            // RFC F.X-4 D4-shape-1: every SOMEIP `liveliness:` opt-in
            // is implicitly accepted because machine-level emission
            // (row 8) is automatic. Partition count only affects whether
            // row 13 (region-liveness) ALSO fires; a single-partition
            // machine still has row 8 coverage and the
            // reject_liveliness_without_handler gate ensures the SCXML
            // carries an `error.communication` transition. The
            // silent-broken window is closed.
            continue;
        }
        return Err(DeployError::InvalidLiveliness {
            machine: machine_name.to_string(),
            reason: "machine has neither Zenoh nor SomeIP transport; `liveliness:` \
                     requires at least one `transport: zenoh_keyexpr` (any partition shape) \
                     or `transport: someip` (any partition shape, RFC F.X-4 covers \
                     row 8 unconditionally) — add a compatible binding/server or \
                     drop `liveliness:`"
                .to_string(),
        });
    }
    Ok(())
}

/// Returns true when at least one of the machine's bindings or its
/// server declaration selects the Zenoh transport. Used by
/// [`validate_liveliness`] to gate `liveliness:` on transport
/// compatibility — see that function's doc comment for rationale.
fn machine_uses_zenoh_transport(machine: &MachineConfig) -> bool {
    machine
        .bindings
        .values()
        .any(|b| b.transport == "zenoh_keyexpr")
        || machine
            .server
            .as_ref()
            .is_some_and(|s| s.transport == "zenoh_keyexpr")
}

/// Returns true when at least one of the machine's bindings or its
/// server declaration selects the SomeIP transport. Sibling to
/// [`machine_uses_zenoh_transport`]; used by [`validate_liveliness`]
/// for the §mesh-16.4 SomeIP region-liveness acceptance branch (RFC F.X-3).
fn machine_uses_someip_transport(machine: &MachineConfig) -> bool {
    machine.bindings.values().any(|b| b.transport == "someip")
        || machine
            .server
            .as_ref()
            .is_some_and(|s| s.transport == "someip")
}

// ── SCE Mesh §mesh-14.4 binding pool support ─────────────────────
//
// A binding value field may carry `{name}` tokens substituted at runtime
// from `<send>`/`<invoke>` `<param>` values. Detection is textual and
// transport-agnostic: any string value in `extra` is scanned. SOME/IP
// pool bindings additionally require an explicit `instances:` list
// because vsomeip's `request_service(SERVICE, ANY_INSTANCE)` does not
// subscribe to every instance.

/// Extract every `{name}` placeholder from a string value. Names are
/// `[A-Za-z_][A-Za-z0-9_]*`. Malformed braces (unbalanced, empty name,
/// invalid characters inside) return `Err` so the caller surfaces them
/// as a build-time diagnostic rather than silently accepting them.
pub(crate) fn extract_placeholders(s: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            // Find the matching `}`.
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end] != b'}' {
                end += 1;
            }
            if end >= bytes.len() {
                return Err(format!(
                    "unbalanced '{{' at byte {i} — every '{{' must have a matching '}}' \
                     within the same value"
                ));
            }
            if end == start {
                return Err(format!(
                    "empty placeholder `{{}}` at byte {i} — placeholder name cannot be empty"
                ));
            }
            let name = &s[start..end];
            let first = name.chars().next().unwrap();
            if !(first.is_ascii_alphabetic() || first == '_') {
                return Err(format!(
                    "placeholder '{{{name}}}' at byte {i} — name must start with an \
                     ASCII letter or underscore"
                ));
            }
            if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return Err(format!(
                    "placeholder '{{{name}}}' at byte {i} — name may only contain ASCII \
                     letters, digits, and underscores"
                ));
            }
            out.push(name.to_string());
            i = end + 1;
        } else if bytes[i] == b'}' {
            return Err(format!(
                "unmatched '}}' at byte {i} — every '}}' must be paired with an earlier '{{'"
            ));
        } else {
            i += 1;
        }
    }
    Ok(out)
}

/// True iff the binding carries any `{name}` placeholder in a string
/// `extra` value. Parse errors from [`extract_placeholders`] are also
/// signalled here — the caller surfaces them through the dedicated
/// diagnostic so an invalid placeholder never silently degrades to "no
/// pool behaviour".
fn binding_placeholder_names(binding: &BindingConfig) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    for value in binding.extra.values() {
        if let serde_yaml_ng::Value::String(s) = value {
            let placeholders = extract_placeholders(s)?;
            for name in placeholders {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
    }
    Ok(names)
}

/// SCE_MESH.md §mesh-14.4 — server-side multi-instance pool gating.
///
/// A machine declaring `server.instances:` is accepted iff its server
/// transport's registry flag `supports_multi_instance_server` is `true`
/// (SOME/IP today; see transport.rs for the exhaustive list). Any
/// other transport's entry rejects at parse time with the transport
/// name in the diagnostic, so an author who picks the wrong transport
/// for a pooled server learns at `deploy.yaml` parse rather than via a
/// silent codegen divergence. Unknown transports fall through to the
/// reject branch — an unregistered transport cannot promise the
/// peer-identity semantic the pool relies on.
fn validate_server_pool_rejection(cfg: &DeployConfig) -> Result<(), DeployError> {
    use std::collections::BTreeMap;
    // Deterministic sorted scan so the first reported violation is stable
    // across runs even though `topology` is a HashMap.
    let mut by_machine: BTreeMap<&str, &ServerConfig> = BTreeMap::new();
    for device in cfg.topology.values() {
        for (machine_name, machine) in &device.machines {
            if let Some(server) = &machine.server {
                by_machine.insert(machine_name.as_str(), server);
            }
        }
    }
    for (machine_name, server) in by_machine {
        if server.instances.is_none() {
            continue;
        }
        let supported = super::transport::lookup(&server.transport)
            .is_some_and(|d| d.supports_multi_instance_server);
        if !supported {
            return Err(DeployError::ServerPoolNotSupported {
                machine: machine_name.to_string(),
                transport: server.transport.clone(),
            });
        }
    }
    Ok(())
}

/// SCE_MESH.md §mesh-14.4 — a binding requesting a runtime pool may only
/// target a transport whose
/// [`crate::mesh::transport::TransportDescriptor::pool_shape`] answers
/// [`crate::mesh::transport::PoolShape::supports_pool`] with
/// `true`. A pool request is expressed via one of two transport-specific
/// mechanisms:
///   - **Zenoh**: `{name}` placeholder embedded in `key:`.
///   - **SOME/IP**: `instance_from: <param-name>` binding field, paired
///     with an explicit `instances:` list (vsomeip's `ANY_INSTANCE` is
///     not a wildcard; the finite instance set must be declared so
///     codegen can emit one `request_service` per member at `init()`).
///
/// The two mechanisms are mutually exclusive per binding — the author
/// chooses the mechanism by transport, not by field-packing style.
/// Bindings without pool requests pass through (pool support is purely
/// additive).
///
/// **Precondition.** This validator assumes [`validate_machine_name_uniqueness`]
/// has already run and succeeded. The internal `by_machine` map
/// collapses duplicate machine names silently (last-writer-wins on
/// `BTreeMap::insert`); without upstream uniqueness enforcement, the
/// diagnostic from this validator could point at the wrong device's
/// copy of a duplicate machine. The `debug_assert_eq!` below pins the
/// precondition explicitly — a debug build that reorders
/// `parse_deploy_str`'s validator chain will trip this assertion rather
/// than ship a misleading diagnostic.
/// Every member-enumerating key this binding declares, as
/// `(deploy.yaml key, is_empty)` pairs in a fixed order.
///
/// Returned as data rather than branched on inline so the "declared a
/// list this transport does not read" gate is exhaustive by
/// construction: a future carrier adds its key here and every rejection
/// below covers it without a second edit.
fn declared_pool_member_lists(binding: &BindingConfig) -> Vec<(&'static str, bool)> {
    let mut out = Vec::new();
    if let Some(list) = &binding.instances {
        out.push(("instances", list.is_empty()));
    }
    if let Some(list) = &binding.members {
        out.push(("members", list.is_empty()));
    }
    out
}

fn validate_pool_capability(cfg: &DeployConfig) -> Result<(), DeployError> {
    use crate::mesh::transport::PoolMemberCarrier;
    use std::collections::BTreeMap;
    let mut by_machine: BTreeMap<&str, &MachineConfig> = BTreeMap::new();
    for device in cfg.topology.values() {
        for (machine_name, machine) in &device.machines {
            by_machine.insert(machine_name.as_str(), machine);
        }
    }
    // Hack-5 guard: the BTreeMap collapses duplicates silently. If the
    // caller pipeline forgot to run machine-name uniqueness first, the
    // collapsed count would be strictly less than the raw declaration
    // count and every downstream diagnostic in this function would
    // read from the last-seen copy instead of the real duplicate.
    let total_declarations: usize = cfg.topology.values().map(|d| d.machines.len()).sum();
    debug_assert_eq!(
        by_machine.len(),
        total_declarations,
        "validate_pool_capability was called before validate_machine_name_uniqueness: \
         {} machine declarations collapsed to {} unique names. Reorder parse_deploy_str \
         so duplicate-detection precedes pool validation.",
        total_declarations,
        by_machine.len(),
    );
    for (machine_name, machine) in by_machine {
        let mut sorted_bindings: Vec<(&TargetId, &BindingConfig)> =
            machine.bindings.iter().collect();
        sorted_bindings.sort_by_key(|(k, _)| k.as_str());
        for (binding_key, binding) in sorted_bindings {
            let placeholders = binding_placeholder_names(binding).map_err(|reason| {
                DeployError::PoolInvalidPlaceholder {
                    machine: machine_name.to_string(),
                    binding: binding_key.as_str().to_string(),
                    reason,
                }
            })?;
            let has_placeholder = !placeholders.is_empty();
            let has_instance_from = binding.instance_from.is_some();

            // The descriptor answers every question below. An unknown
            // transport carries no pool of any shape, and its own
            // rejection (`validate_transport_names`) is the accurate
            // one — here it only means "no pool", so a binding that
            // requests none passes through to that validator.
            let descriptor = crate::mesh::transport::lookup(&binding.transport);
            let carrier = descriptor
                .map(|d| d.pool_member_carrier)
                .unwrap_or(crate::mesh::transport::PoolMemberCarrier::None);
            let declared_member_lists = declared_pool_member_lists(binding);

            // Mechanism constraints, both read off the carrier axis.
            //
            // `instance_from:` names a `<param>` whose value becomes a
            // typed `uint16_t`; a transport whose members are string
            // segments has no such argument to pass it to. Conversely a
            // `{name}` embed needs a string slot in the address, which
            // a typed instance id is not. Either mix-up would sink into
            // codegen and emit a binding that silently ignores the
            // author's selection, so both are parse-time rejects.
            //
            // Asked of the registry rather than as
            // `transport != "someip"`: the carrier is a property of the
            // transport's addressing model, and the name test was right
            // only until a second carrier landed.
            if has_instance_from && !carrier.selects_via_instance_from() {
                return Err(DeployError::PoolBindingFieldNotSupported {
                    machine: machine_name.to_string(),
                    binding: binding_key.as_str().to_string(),
                    transport: binding.transport.clone(),
                    declared_field: "instance_from".to_string(),
                    expected_mechanism: carrier.selection_mechanism().map(str::to_string),
                });
            }
            // A carrier of `None` is skipped here on purpose: it means the
            // transport has no pool at all, which the capability gate
            // below reports as `PoolNotSupportedByTransport` — the
            // accurate answer, and a different repair from "you wrote
            // the other carrier's syntax".
            if has_placeholder
                && !carrier.accepts_placeholder()
                && carrier != PoolMemberCarrier::None
            {
                return Err(DeployError::PoolBindingFieldNotSupported {
                    machine: machine_name.to_string(),
                    binding: binding_key.as_str().to_string(),
                    transport: binding.transport.clone(),
                    // The `{name}` embed is the declaration here: it is
                    // written inside the address rather than as its own
                    // key, but it is the same mistake as `instances:` on
                    // a string carrier — the other carrier's syntax.
                    declared_field: "{name} placeholder".to_string(),
                    expected_mechanism: carrier.selection_mechanism().map(str::to_string),
                });
            }

            // A member list nobody reads is indistinguishable from one
            // that took effect, which is exactly the failure `members:`
            // was at risk of reproducing: before this gate, `instances:`
            // on a Zenoh binding parsed, stored, and was never read by
            // anything. Reject any list whose key is not the one this
            // transport's carrier enumerates.
            for (field, is_empty) in &declared_member_lists {
                if carrier.member_list_field() != Some(*field) {
                    return Err(DeployError::PoolBindingFieldNotSupported {
                        machine: machine_name.to_string(),
                        binding: binding_key.as_str().to_string(),
                        transport: binding.transport.clone(),
                        declared_field: (*field).to_string(),
                        expected_mechanism: carrier.selection_mechanism().map(str::to_string),
                    });
                }
                // An empty list is a member set of size zero: the
                // binding declares a pool that can never resolve. Held
                // here rather than under the bounded branch so a
                // declared-but-poolless binding is rejected too.
                if *is_empty {
                    return Err(DeployError::PoolEmptyMemberList {
                        machine: machine_name.to_string(),
                        binding: binding_key.as_str().to_string(),
                        declared_field: (*field).to_string(),
                    });
                }
            }

            let pool_requested = has_placeholder || has_instance_from;
            if !pool_requested {
                continue;
            }
            // Transport capability gate.
            let Some(descriptor) = descriptor else {
                return Err(DeployError::PoolNotSupportedByTransport {
                    machine: machine_name.to_string(),
                    binding: binding_key.as_str().to_string(),
                    transport: binding.transport.clone(),
                    realised_transports: crate::mesh::transport::pool_alternatives(),
                });
            };
            if !descriptor.pool_shape.supports_pool() {
                return Err(DeployError::PoolNotSupportedByTransport {
                    machine: machine_name.to_string(),
                    binding: binding_key.as_str().to_string(),
                    transport: binding.transport.clone(),
                    realised_transports: crate::mesh::transport::pool_alternatives(),
                });
            }
            // A pool reads its member from a `<param>` on the `<send>` /
            // `<invoke>` that triggered the dispatch. Two deploy.yaml
            // features dispatch on this binding with no such trigger to
            // read, so each would silently address a member the author
            // never named — the same class of silent-success the sibling
            // pool diagnostics exist to prevent.
            //
            // `outbound_buffer:` gates on ONE readiness signal per
            // binding (a SOME/IP (service, instance) availability
            // handler, a Zenoh publisher's matching status) while a pool
            // has one address per member. Asked of the registry rather
            // than as `transport in ("someip", "zenoh_keyexpr")`: whether a
            // transport is buffered at all is the registry's answer, and
            // the template's emission loop reads the same flag.
            if machine.outbound_buffer.is_some() && descriptor.buffers_outbound {
                return Err(DeployError::PoolDispatchWithoutMember {
                    machine: machine_name.to_string(),
                    binding: binding_key.as_str().to_string(),
                    transport: binding.transport.clone(),
                    feature: "outbound_buffer".to_string(),
                    reason: "the buffer holds sends until ONE readiness signal for this \
                             binding fires, and a pool has one address per member"
                        .to_string(),
                });
            }
            // A machine-lifetime subscription is issued at `init()` from
            // an envelope the router builds itself, so there is no
            // `<param>` on it and no member to resolve. Matched against
            // this binding's own key: a pool binding on `#a` says nothing
            // about a subscription whose source is a non-pool `#b`.
            if machine
                .subscriptions
                .iter()
                .any(|s| s.source == binding_key.as_str())
            {
                return Err(DeployError::PoolDispatchWithoutMember {
                    machine: machine_name.to_string(),
                    binding: binding_key.as_str().to_string(),
                    transport: binding.transport.clone(),
                    feature: "subscriptions".to_string(),
                    reason: "the subscribe is issued at init() from a router-built envelope \
                             that carries no <param>, so no member can be resolved"
                        .to_string(),
                });
            }
            // Bounded-pool requirement: the selecting mechanism and the
            // member enumeration go together. Both halves are read from
            // the registry — the shape decides *whether* a list is
            // required, the carrier decides *which key* carries it.
            if descriptor.pool_shape.requires_member_list() {
                let expected = carrier.member_list_field().expect(
                    "bounded pool without an enumerating key: \
                             pool_axes_agree_on_absence pins this",
                );
                if !declared_member_lists.iter().any(|(f, _)| *f == expected) {
                    return Err(DeployError::PoolMissingMemberList {
                        machine: machine_name.to_string(),
                        binding: binding_key.as_str().to_string(),
                        transport: binding.transport.clone(),
                        expected_field: expected.to_string(),
                    });
                }
            }
            // A bounded string-segment pool enumerates the values of
            // exactly one placeholder: the member list *is* that
            // placeholder's value set. Two placeholders would make the
            // member set a cartesian product the list cannot express,
            // and codegen would have to guess which factor it holds.
            // (An open pool is unaffected — it enumerates nothing.)
            if descriptor.pool_shape.requires_member_list()
                && carrier.accepts_placeholder()
                && placeholders.len() > 1
            {
                return Err(DeployError::PoolInvalidPlaceholder {
                    machine: machine_name.to_string(),
                    binding: binding_key.as_str().to_string(),
                    reason: format!(
                        "a bounded pool on transport '{}' enumerates the values of one \
                         placeholder in `{}:`, but this binding embeds {} ({}) — \
                         the member set of a multi-placeholder address is a product \
                         the list cannot express",
                        binding.transport,
                        carrier.member_list_field().unwrap_or("members"),
                        placeholders.len(),
                        placeholders.join(", ")
                    ),
                });
            }
        }
    }
    Ok(())
}

/// SCE_MESH.md §mesh-14.6 — validate every binding's `reply_from:`
/// responder set.
///
/// A correlation entry is a one-shot resource: whoever is allowed to
/// match it retires it, and the request can then never be answered by
/// anyone else. The responder set is therefore the security boundary of
/// the RPC reply path, and it is validated here rather than at codegen
/// so an unresolvable or unrealisable set surfaces against the
/// deploy.yaml line that declared it.
///
/// Three rejections, all at parse time:
///
/// * empty list — an empty responder set would make every reply
///   uncorrelatable, which is never the author's intent; omitting the
///   field is how you ask for the same-target default.
/// * a member that is not a `#<machine>` target, or names a machine the
///   topology does not declare — the gate would silently never match.
/// * a set wider than the binding's own target on a transport whose
///   [`crate::mesh::transport::TransportDescriptor::supports_cross_target_reply`]
///   is `false` — the declared set could never be exercised.
///
/// Declaring only the binding's own target is always legal on every
/// transport: that is the default set written out explicitly.
fn validate_reply_from(cfg: &DeployConfig) -> Result<(), DeployError> {
    // §mesh-14.6: the responder set is the security boundary of the RPC
    // reply path, so its three rejections are enforced here at parse
    // time rather than at codegen.
    use std::collections::{BTreeMap, BTreeSet};

    // Every machine name across all devices — a responder may live on a
    // different ECU than the requester.
    let mut known_machines: BTreeSet<&str> = BTreeSet::new();
    for device in cfg.topology.values() {
        for name in device.machines.keys() {
            known_machines.insert(name.as_str());
        }
    }

    // Deterministic sorted scan so the first reported violation is
    // stable across runs even though `topology` is a HashMap.
    let mut by_binding: BTreeMap<(&str, &TargetId), &BindingConfig> = BTreeMap::new();
    for device in cfg.topology.values() {
        for (machine_name, machine) in &device.machines {
            for (target, binding) in &machine.bindings {
                by_binding.insert((machine_name.as_str(), target), binding);
            }
        }
    }

    for ((machine_name, target), binding) in by_binding {
        let Some(responders) = &binding.reply_from else {
            continue;
        };
        let invalid = |reason: String| DeployError::InvalidReplyFrom {
            machine: machine_name.to_string(),
            binding: target.as_str().to_string(),
            reason,
        };

        if responders.is_empty() {
            return Err(invalid(
                "the list is empty; omit `reply_from:` to keep the same-target default".to_string(),
            ));
        }

        let mut widens = false;
        for raw in responders {
            if !raw.starts_with('#') {
                return Err(invalid(format!(
                    "member '{raw}' is not a target identifier — write '#{raw}' to name a machine"
                )));
            }
            let Some(member) = TargetId::new(raw.clone()) else {
                return Err(invalid("a member is empty".to_string()));
            };
            if !known_machines.contains(member.name()) {
                return Err(invalid(format!(
                    "names machine '{}', which the topology does not declare",
                    member.name()
                )));
            }
            if member.as_str() != target.as_str() {
                widens = true;
            }
        }

        if widens {
            let supported = crate::mesh::transport::lookup(&binding.transport)
                .is_some_and(|d| d.supports_cross_target_reply);
            if !supported {
                return Err(DeployError::CrossTargetReplyNotSupported {
                    machine: machine_name.to_string(),
                    binding: target.as_str().to_string(),
                    transport: binding.transport.clone(),
                });
            }
        }
    }
    Ok(())
}

/// Transports whose RX path supports buffer-pool kind staging
/// (SCE Protocol-Synthesis RFC §synth-5-E). A binding may
/// declare `stage_pool: <name>` only on a transport in this list; any
/// other transport raises `mesh/deploy-stage-pool-transport-mismatch`.
///
/// Currently empty. The mesh RPC transports SCE knows today (zenoh_keyexpr,
/// someip, dds, shm, local, custom_tcp) route logical events rather
/// than allocating from a slot table — none of them actually surface
/// `Sample::take()` semantics. The list is empty because no transport
/// has that wiring, not because none has been requested: an entry
/// without it would name a transport whose `take()` returns nothing.
/// The empty list keeps the diagnostic strict — every
/// `stage_pool` declaration today fails loud, matching the
/// `feedback_silently_broken_hooks.md` invariant. See SCE Protocol-Synthesis
/// RFC §synth-5-E.
const TRANSPORTS_SUPPORTING_STAGE_POOL: &[&str] = &[];

/// Validate that every `binding.stage_pool` declaration sits on a
/// transport whose RX path supports buffer-pool kind staging
/// (SCE Protocol-Synthesis RFC §synth-5-E). Runs as part of
/// [`parse_deploy_str`] so the diagnostic fires at parse time —
/// independent of forge-side cross-reference resolution, which lives
/// in [`validate_stage_pool_references`] (a separate post-parse pass
/// gated on the build's [`crate::forge::pool_registry::ForgePoolRegistry`] being available).
fn validate_stage_pool_transport(cfg: &DeployConfig) -> Result<(), DeployError> {
    use std::collections::BTreeMap;
    let mut by_machine: BTreeMap<&str, &MachineConfig> = BTreeMap::new();
    for device in cfg.topology.values() {
        for (machine_name, machine) in &device.machines {
            by_machine.insert(machine_name.as_str(), machine);
        }
    }
    for (machine_name, machine) in by_machine {
        let mut sorted_bindings: Vec<(&TargetId, &BindingConfig)> =
            machine.bindings.iter().collect();
        sorted_bindings.sort_by_key(|(k, _)| k.as_str());
        for (binding_key, binding) in sorted_bindings {
            let Some(stage_pool) = binding.stage_pool.as_deref() else {
                continue;
            };
            if !TRANSPORTS_SUPPORTING_STAGE_POOL.contains(&binding.transport.as_str()) {
                return Err(DeployError::StagePoolTransportMismatch {
                    machine: machine_name.to_string(),
                    binding: binding_key.as_str().to_string(),
                    stage_pool: stage_pool.to_string(),
                    transport: binding.transport.clone(),
                });
            }
        }
    }
    Ok(())
}

/// Validate that every `binding.stage_pool` reference resolves to a
/// declared forge buffer-pool kind name (SCE Protocol-Synthesis RFC §synth-5-E
/// cross-schema reference resolution). Runs
/// as a post-parse pass — `parse_deploy_str` produces the
/// `DeployConfig` first, the build pipeline assembles the
/// [`crate::forge::pool_registry::ForgePoolRegistry`] from every
/// parsed `.forge` file, then this validator checks each declared
/// reference against the registry.
///
/// Two diagnostics emerge from this pass:
///
/// * `mesh/deploy-stage-pool-not-declared` — name not present in any
///   `.forge` file in the build. The candidate list rides
///   `Fix::ReplaceOneOf` over the registry's declared buffer-pool
///   names (sorted) so authors can pick a legal pool or extend the
///   build with the missing forge file.
/// * `mesh/deploy-stage-pool-wrong-kind` — name resolves to a forge
///   artifact whose kind is not `buffer-pool` (today the only kind
///   that backs the `Sample::take()` slot contract).
///
/// Transport-mismatch is **not** checked here — `parse_deploy_str`
/// already rejected those bindings via [`validate_stage_pool_transport`];
/// any binding that reaches this validator has already cleared the
/// transport gate.
pub fn validate_stage_pool_references(
    cfg: &DeployConfig,
    pool_registry: &crate::forge::pool_registry::ForgePoolRegistry,
) -> Result<(), DeployError> {
    validate_stage_pool_references_with(cfg, pool_registry, TRANSPORTS_SUPPORTING_STAGE_POOL)
}

/// Inner form of [`validate_stage_pool_references`] that takes the
/// supported-transports list as a parameter. The public API plumbs
/// the production `TRANSPORTS_SUPPORTING_STAGE_POOL` const; tests
/// pass a synthetic list to exercise the cross-ref arms while the
/// production list is still empty (every entry is forward-looking
/// infrastructure consumed by future atomics, see
/// `TRANSPORTS_SUPPORTING_STAGE_POOL` doc-comment).
fn validate_stage_pool_references_with(
    cfg: &DeployConfig,
    pool_registry: &crate::forge::pool_registry::ForgePoolRegistry,
    supported_transports: &[&str],
) -> Result<(), DeployError> {
    use crate::forge::pool_registry::ForgePoolKind;
    use std::collections::BTreeMap;
    let mut by_machine: BTreeMap<&str, &MachineConfig> = BTreeMap::new();
    for device in cfg.topology.values() {
        for (machine_name, machine) in &device.machines {
            by_machine.insert(machine_name.as_str(), machine);
        }
    }
    for (machine_name, machine) in by_machine {
        let mut sorted_bindings: Vec<(&TargetId, &BindingConfig)> =
            machine.bindings.iter().collect();
        sorted_bindings.sort_by_key(|(k, _)| k.as_str());
        for (binding_key, binding) in sorted_bindings {
            let Some(stage_pool) = binding.stage_pool.as_deref() else {
                continue;
            };
            // Skip bindings whose transport doesn't support stage
            // pool — `validate_stage_pool_transport` is the canonical
            // gate; reaching this validator implies that gate already
            // passed. Defensively skip rather than re-raise so the
            // two passes can run in either order without producing a
            // duplicate diagnostic.
            if !supported_transports.contains(&binding.transport.as_str()) {
                continue;
            }
            match pool_registry.lookup(stage_pool) {
                Some(ForgePoolKind::BufferPool) => {} // canonical case
                None => {
                    let candidates = pool_registry.names_of_kind(ForgePoolKind::BufferPool);
                    return Err(DeployError::StagePoolNotDeclared {
                        machine: machine_name.to_string(),
                        binding: binding_key.as_str().to_string(),
                        stage_pool: stage_pool.to_string(),
                        candidates,
                    });
                }
            }
            // future: when the registry classifies more pool kinds,
            // a `Some(other_kind)` arm raises `StagePoolWrongKind`.
            // The diagnostic is already wired through DeployError +
            // DiagnosticPayload + golden — this match is the only
            // place to grow when that day comes.
        }
    }
    Ok(())
}

/// Walk every binding that declared an explicit `retry:` section and
/// reject malformed values (SCE Mesh §mesh-16.7 row 3). Runs at parse time
/// so the diagnostic surfaces the offending deploy.yaml line rather
/// than generating a router whose retry layer behaves identically to
/// the opt-out path or whose timing values are arithmetically degenerate
/// (zero backoff, sub-unit multiplier, jitter >100%, etc.).
///
/// Mirrors the [`validate_outbound_buffer`] pattern below for symmetry:
/// determinism over machine name → target id order keeps diagnostics
/// stable across runs even when the underlying HashMap iteration is not.
fn validate_retry_policy(cfg: &DeployConfig) -> Result<(), DeployError> {
    use std::collections::BTreeMap;
    let mut by_path: BTreeMap<(String, String), &RetryPolicyConfig> = BTreeMap::new();
    for device in cfg.topology.values() {
        for (machine_name, machine) in &device.machines {
            for (target_id, binding) in &machine.bindings {
                if let Some(r) = &binding.retry {
                    by_path.insert((machine_name.to_string(), target_id.to_string()), r);
                }
            }
        }
    }
    for ((machine, target), policy) in by_path {
        if let Some(reason) = policy.validation_error() {
            return Err(DeployError::InvalidRetryPolicy {
                machine,
                target,
                reason,
            });
        }
    }
    Ok(())
}

/// Walk every binding that declared an explicit `auth:` section and
/// reject malformed values + per-transport unsupported placements
/// (SCE Mesh §mesh-16.7 row 10). Runs at parse time so the diagnostic
/// surfaces the offending deploy.yaml line rather than generating a
/// router whose row-10 wiring would silently no-op (custom_tcp / shm
/// have no observable auth signal) or whose pinned fingerprint cannot
/// be byte-for-byte canonicalized at runtime.
///
/// Mirrors [`validate_retry_policy`] for stable diagnostic ordering
/// across runs: BTreeMap keyed on (machine, target) drains in
/// canonical order regardless of HashMap iteration noise.
fn validate_auth_policy(cfg: &DeployConfig) -> Result<(), DeployError> {
    use std::collections::BTreeMap;
    let mut by_path: BTreeMap<(String, String), (&str, &AuthPolicyConfig)> = BTreeMap::new();
    for device in cfg.topology.values() {
        for (machine_name, machine) in &device.machines {
            for (target_id, binding) in &machine.bindings {
                if let Some(a) = &binding.auth {
                    by_path.insert(
                        (machine_name.to_string(), target_id.to_string()),
                        (binding.transport.as_str(), a),
                    );
                }
            }
        }
    }
    for ((machine, target), (transport, policy)) in by_path {
        if let Some(reason) = policy.validation_error(transport) {
            return Err(DeployError::InvalidAuthPolicy {
                machine,
                target,
                reason,
            });
        }
    }
    Ok(())
}

/// Walk every machine that declared an explicit `outbound_buffer:`
/// section and reject the two ways it can fail to buffer anything
/// (SCE Mesh §mesh-10.10): a capacity-zero value, and a machine with no
/// binding the buffer instruments. Runs at parse time so the diagnostic
/// surfaces the offending deploy.yaml line rather than generating a
/// router whose buffer behaves identically to the opt-out path.
fn validate_outbound_buffer(cfg: &DeployConfig) -> Result<(), DeployError> {
    use std::collections::BTreeMap;
    // The bindings travel with the buffer: the second check below needs
    // the machine's transports, and looking them up again by name would
    // reintroduce the duplicate-machine hazard `validate_pool_capability`
    // documents.
    let mut by_machine: BTreeMap<&str, (&OutboundBufferConfig, &MachineConfig)> = BTreeMap::new();
    for device in cfg.topology.values() {
        for (machine_name, machine) in &device.machines {
            if let Some(b) = &machine.outbound_buffer {
                by_machine.insert(machine_name.as_str(), (b, machine));
            }
        }
    }
    for (machine, (buffer, machine_cfg)) in by_machine {
        if let Some(reason) = buffer.validation_error() {
            return Err(DeployError::InvalidOutboundBuffer {
                machine: machine.to_string(),
                reason,
            });
        }
        // §10.10 buffering is per-target and only exists for transports
        // that expose a readiness edge to gate on
        // (`TransportDescriptor::buffers_outbound`). On a machine with no
        // such binding the section reaches nothing at all — the generated
        // router emits the `OutboundBuffer.h` include and not one buffer
        // member — so the author opted into readiness gating and got the
        // opt-out path, with nothing saying so.
        //
        // Asked of the registry, which is also where the template's
        // emission loop asks, so the two cannot disagree about which
        // bindings are buffered.
        let buffered: Vec<&str> = machine_cfg
            .bindings
            .values()
            .filter(|b| {
                crate::mesh::transport::lookup(&b.transport).is_some_and(|d| d.buffers_outbound)
            })
            .map(|b| b.transport.as_str())
            .collect();
        if buffered.is_empty() {
            // Name the transports that do buffer, derived rather than
            // spelled out, so the list cannot drift from the registry.
            let mut candidates: Vec<&str> = crate::mesh::transport::known_names()
                .iter()
                .copied()
                .filter(|n| crate::mesh::transport::lookup(n).is_some_and(|d| d.buffers_outbound))
                .collect();
            candidates.sort_unstable();
            return Err(DeployError::InvalidOutboundBuffer {
                machine: machine.to_string(),
                reason: format!(
                    "no binding on this machine is on a transport that buffers outbound \
                     sends, so the section gates nothing — §10.10 readiness gating needs a \
                     transport that reports when a peer becomes reachable ({})",
                    candidates.join(", ")
                ),
            });
        }
    }
    Ok(())
}

/// Walk every binding on `transport: store` (docs/adr/0182, D1) and refuse, as
/// [`DeployError::InvalidStoreBinding`], one that cannot join its two machines through the
/// session store they share:
///
/// * a key the binding does not read: `receipt:` (its receipt is the store's, durable by
///   construction), and `retry:` and `auth:` (nothing is transmitted, so nothing is sent again
///   or refused by the peer); `deadline_ms:`, which no binding of one-way sends reads, is
///   [`validate_one_way_deadlines`]'s;
/// * an end that is no keyed pool (`sessions:`): an envelope is appended by the write that
///   keeps a session's checkpoint and taken in by the session its receiving key names, and a
///   machine that is one session declares `sessions: { key_from: none }`;
/// * a target that names no machine of the deployment, or one of another device: the
///   deployment names no store, and the program opens one per device it runs
///   (docs/SCE_SERVER_DEPLOY.md section 1);
/// * another end that does not bind this machine back over the store: each end's peer table
///   names the queue it appends to and the queue it reads, and a machine reads only the
///   queues of the peers its table holds.
///
/// What a pool refuses on any binding of its own (`ordering: required`, `delivery: causal`)
/// is [`validate_sessions`]'s, and a binding of an open machine on a transport that does not
/// serve one is [`validate_instances`]'s, as it is on every such transport; both run before
/// this. Walks machines in name order, and a machine's bindings in target order, so the refusal
/// reported first is the same on every run.
fn validate_store_bindings(cfg: &DeployConfig) -> Result<(), DeployError> {
    // Machine names are unique across the deployment (`validate_machine_name_uniqueness`, which
    // runs first), so each names one device.
    let machines: BTreeMap<&str, (&str, &MachineConfig)> = cfg
        .topology
        .iter()
        .flat_map(|(device_name, device)| {
            device
                .machines
                .iter()
                .map(move |(name, machine)| (name.as_str(), (device_name.as_str(), machine)))
        })
        .collect();
    for (&name, &(device, machine)) in &machines {
        let mut targets: Vec<(&TargetId, &BindingConfig)> = machine
            .bindings
            .iter()
            .filter(|(_, binding)| binding.transport == "store")
            .collect();
        targets.sort_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
        for (target, binding) in targets {
            let refuse = |key: Option<&'static str>, reason: String| {
                Err(DeployError::InvalidStoreBinding {
                    machine: name.to_string(),
                    target: target.as_str().to_string(),
                    key,
                    reason,
                })
            };
            for (key, written, why) in [
                (
                    "receipt",
                    binding.receipt.is_some(),
                    "its receipt is the store's, durable by construction: an envelope is \
                     appended by the write that keeps the checkpoint that sent it, and taken in \
                     once by the session it names",
                ),
                (
                    "retry",
                    binding.retry.is_some(),
                    "nothing is transmitted, so nothing fails to be sent and is sent again",
                ),
                (
                    "auth",
                    binding.auth.is_some(),
                    "nothing is transmitted, so no peer refuses an envelope: the sender is the \
                     session whose write the store judged under its lease",
                ),
            ] {
                if written {
                    return refuse(
                        Some(key),
                        format!("`{key}:` is not read on a store binding, since {why}"),
                    );
                }
            }
            let not_a_pool = |machine: &str| {
                format!(
                    "machine '{machine}' is no keyed pool (`sessions:`), and a store binding joins \
                     two: an envelope is appended by the write that keeps a session's checkpoint \
                     and taken in by the session its receiving key names, so a machine that is \
                     one session declares `sessions: {{ key_from: none }}`"
                )
            };
            if machine.sessions.is_none() {
                return refuse(None, not_a_pool(name));
            }
            let peer = target.name();
            let Some(&(peer_device, peer_machine)) = machines.get(peer) else {
                return refuse(
                    None,
                    format!(
                        "it names '{peer}', no machine of the deployment, and a store binding \
                         joins two machines whose sessions one store keeps"
                    ),
                );
            };
            if peer_device != device {
                return refuse(
                    None,
                    format!(
                        "machine '{peer}' runs on device '{peer_device}' and this one on device \
                         '{device}', and a store binding joins the machines of one device, whose \
                         program opens one store; join machines of two devices by `https` or \
                         `wss`"
                    ),
                );
            }
            if peer_machine.sessions.is_none() {
                return refuse(None, not_a_pool(peer));
            }
            let back = peer_machine
                .bindings
                .iter()
                .find(|(back, _)| back.name() == name)
                .map(|(_, back)| back.transport.as_str());
            if back != Some("store") {
                let said = match back {
                    None => format!("declares no binding to '#{name}'"),
                    Some(other) => format!("binds '#{name}' over transport '{other}'"),
                };
                return refuse(
                    None,
                    format!(
                        "machine '{peer}' {said}, and both ends of a store binding declare it: \
                         each end's peer table names the queue it appends to and the queue it \
                         reads"
                    ),
                );
            }
        }
    }
    Ok(())
}

/// Walk every machine that declares `sessions:` (SCE_MESH.md section 14.4,
/// "Keyed session pool") and refuse a section that cannot be served, as
/// [`DeployError::InvalidSessions`]: one whose own values are not a key source
/// and an idle time ([`SessionsConfig::validation_error`]), and one beside a
/// part of the deployment a keyed pool cannot keep.
///
/// * A `server:` block: it serves the machine on the generated C++ router as a
///   declared set of instances, and `sessions:` serves it on a host core as an
///   open set of keys. One machine is one of the two pools.
/// * A binding with `ordering: required`: its sequence numbers count every
///   envelope of the link, and the link's envelopes are spread over the
///   sessions, so no one session could keep the sequence.
/// * A binding with `delivery: causal`: its causal layer is one replica of a
///   group, and a pool would be as many replicas as it holds sessions.
/// * A binding with `receipt: durable`, its own or another machine's to it,
///   other than an `https` binding the pool accepts, or a store or an
///   `http_api` binding, which read no `receipt:` and are refused for it by
///   [`validate_store_bindings`] and
///   [`validate_bindings`](crate::mesh::http_api::validate_bindings)
///   ([`pooled_durable_refusal`]): every session sends under the machine's
///   one name from a router of its own, and durable receipt keeps one stream
///   per peer name, so the sessions would number one stream twice.
///
/// What needs the machine's document (the key field of its requests) is
/// checked where the machine is generated, by
/// [`crate::mesh::topology::resolve_keyed_pool`]. Walks machines in name
/// order, and a machine's bindings in target order, so the refusal reported
/// first is the same on every run.
fn validate_sessions(cfg: &DeployConfig) -> Result<(), DeployError> {
    let machines: BTreeMap<&str, &MachineConfig> = cfg
        .topology
        .values()
        .flat_map(|device| {
            device
                .machines
                .iter()
                .map(|(name, machine)| (name.as_str(), machine))
        })
        .collect();
    let mut by_machine: BTreeMap<&str, (&SessionsConfig, &MachineConfig)> = BTreeMap::new();
    for device in cfg.topology.values() {
        for (machine_name, machine) in &device.machines {
            if let Some(sessions) = &machine.sessions {
                by_machine.insert(machine_name.as_str(), (sessions, machine));
            }
        }
    }
    for (machine, (sessions, machine_cfg)) in by_machine {
        let refuse = |reason: String| {
            Err(DeployError::InvalidSessions {
                machine: machine.to_string(),
                reason,
            })
        };
        if let Some(reason) = sessions.validation_error() {
            return refuse(reason);
        }
        // docs/adr/0116, D5: a position is one of the journals the pool follows, which a reader
        // of them passes; a pool that follows none would hold such a request for ever.
        if sessions.position_from.is_some() && machine_cfg.follows.is_empty() {
            return refuse(
                "`position_from` names where a request carries a position of the journals the \
                 pool follows, and the machine follows none (`follows:`), so no reader of a \
                 journal ever passes it"
                    .to_string(),
            );
        }
        if let Some(server) = &machine_cfg.server {
            return refuse(format!(
                "the machine also declares a `server:` block on transport '{}', which serves it \
                 on the C++ router as a declared set of instances; a machine is one pool, so \
                 declare `server:` or `sessions:`, not both",
                server.transport
            ));
        }
        let mut targets: Vec<(&TargetId, &BindingConfig)> = machine_cfg.bindings.iter().collect();
        targets.sort_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
        for (target, binding) in targets {
            if binding.ordering == OrderingRequirement::Required {
                return refuse(format!(
                    "binding '{}' declares `ordering: required`, whose sequence numbers count \
                     every envelope of the link; a pool spreads the link's envelopes over its \
                     sessions, so no session could keep the sequence",
                    target.as_str()
                ));
            }
            if binding.delivery == Some(DeliveryMode::Causal) {
                return refuse(format!(
                    "binding '{}' declares `delivery: causal`, whose causal layer is one replica \
                     of its group; a pool would be as many replicas as it holds sessions",
                    target.as_str()
                ));
            }
        }
        if let Some(reason) = pooled_durable_refusal(&machines, machine) {
            return refuse(reason);
        }
    }
    Ok(())
}

/// Why the keyed pool `pool` cannot keep a binding under `receipt: durable` that it is an
/// end of, if it cannot (SCE_MESH.md sections 10.11 and 14.4; docs/adr/0109, D10).
///
/// A router keeps durable receipt per peer name: one counter numbers what it sends a peer, and
/// one mark tells a repeat of what the peer sent it. Every session of a pool has a router of its
/// own and sends under the machine's one name, so two sessions sending to one peer number from
/// the same first number, and the peer takes the second session's envelopes for repeats of the
/// first's; one stream sent to a pool is spread over its sessions, none of which sees its
/// numbers one after another. Durable receipt is kept for a pool where neither a session's
/// counter nor its mark is the stream's: on an `https` binding the pool accepts, whose outbox
/// the store numbers for each client whatever session appended to it, and whose exchanges the
/// server answers once a durable checkpoint holds what they carried. The pool accepts where its
/// own binding declares `listen:` and where the binding of the machine at the other end
/// declares `url:`. Walks machines in name order, and a machine's bindings in target order.
fn pooled_durable_refusal(machines: &BTreeMap<&str, &MachineConfig>, pool: &str) -> Option<String> {
    for (&name, &machine) in machines {
        let mut durable: Vec<(&TargetId, &BindingConfig)> = machine
            .bindings
            .iter()
            // docs/adr/0182, D1, and docs/adr/0238, step 8: a store binding and an `http_api` one
            // read no `receipt:`, and a `receipt:` written on one is the refusal of the binding's
            // own rule, which names the key it does not read.
            .filter(|(target, binding)| {
                !matches!(
                    binding.transport.as_str(),
                    "store" | crate::mesh::http_api::TRANSPORT
                ) && binding.receipt() == ReceiptMode::Durable
                    && (name == pool || target.name() == pool)
            })
            .collect();
        durable.sort_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
        let accepting = if name == pool { "listen" } else { "url" };
        for (target, binding) in durable {
            if binding.transport != "https" || !binding.extra.contains_key(accepting) {
                return Some(format!(
                    "binding '{}' of machine '{name}' declares `receipt: durable` on transport \
                     '{}', which a keyed pool keeps only on an `https` binding it accepts, whose \
                     outbox the store numbers for each client whatever session wrote to it; on \
                     any other binding each session numbers its own stream under the machine's \
                     one name, so the other end would drop one session's envelopes as repeats \
                     of another's",
                    target.as_str(),
                    binding.transport
                ));
            }
        }
    }
    None
}

/// Walk every machine that declares `instances: open` (docs/adr/0113, D1 and
/// D7) and refuse, as [`DeployError::InvalidInstances`], one whose instances
/// could not be told apart or served:
///
/// * beside `sessions:`, which would be several masters of one key, where the
///   lease and fence of a keyed pool (SCE_MESH.md section 14.4) choose one;
/// * beside `server:`, which serves the machine on the C++ router as the
///   instances it declares;
/// * beside `invoked_by:`, and where another machine is `invoked_by:` it: a
///   child session is one endpoint under one name, and its envelopes carry no
///   instance (SCE_MESH.md section 21.1);
/// * in a `partitions:` entry, which splits one copy of the machine over
///   processes;
/// * with a binding, its own or one to it, that declares `delivery: causal`,
///   whose identity is the replica's (SCE_MESH.md section 10.9, invariant 9);
/// * with a binding, its own or one to it, on a transport without the row
///   `serves_open_instances` of the registry
///   ([`crate::mesh::transport::TransportDescriptor`]);
/// * with a binding the machine accepts (`listen:`), or one another machine
///   dials it by (`url:`): the link that names a sender is the one the
///   instance dials, and the mailbox kept per sender is the other side's.
///
/// Walks machines in name order, and a machine's bindings in target order, so
/// the refusal reported first is the same on every run.
fn validate_instances(cfg: &DeployConfig) -> Result<(), DeployError> {
    let machines: BTreeMap<&str, &MachineConfig> = cfg
        .topology
        .values()
        .flat_map(|device| {
            device
                .machines
                .iter()
                .map(|(name, machine)| (name.as_str(), machine))
        })
        .collect();
    for (&open, machine) in &machines {
        if !machine.is_open() {
            // docs/adr/0113, D4: the terms of membership are an open machine's,
            // and a machine that runs once has no members to hold to them.
            if machine.members.is_some() {
                return Err(DeployError::InvalidMembers {
                    machine: open.to_string(),
                    field: None,
                    reason: "the machine runs once (it declares no `instances: open`), so it \
                             has no members to hold to them"
                        .to_string(),
                });
            }
            continue;
        }
        let refuse = |reason: String| {
            Err(DeployError::InvalidInstances {
                machine: open.to_string(),
                reason,
            })
        };
        let beside = [
            (
                "sessions",
                machine.sessions.is_some(),
                "a pool of open machines would be several masters of one key, which the lease \
                 and fence of a keyed pool choose one of",
            ),
            (
                "server",
                machine.server.is_some(),
                "it serves the machine on the C++ router as the instances it declares, which is \
                 not an open set",
            ),
            (
                "invoked_by",
                machine.invoked_by.is_some(),
                "a child session is one endpoint under one name",
            ),
        ];
        if let Some((section, _, why)) = beside.into_iter().find(|(_, declared, _)| *declared) {
            return refuse(format!("the machine also declares `{section}:`, and {why}"));
        }
        if let Some((child, _)) = cfg.children_of(open).first() {
            return refuse(format!(
                "machine '{child}' is a child session of it (`invoked_by:`), and every instance \
                 would start one under that one name, whose envelopes carry no instance"
            ));
        }
        if let Some(partitions) = &cfg.partitions {
            let places = |decl: &PartitionDecl| {
                let contains = &decl.contains;
                decl.machines.iter().any(|listed| listed == open)
                    || contains
                        .parallel_regions
                        .iter()
                        .any(|unit| unit.machine == open)
                    || contains.invokes.iter().any(|unit| unit.machine == open)
            };
            if let Some((partition, _)) = partitions.iter().find(|(_, decl)| places(decl)) {
                return refuse(format!(
                    "partition '{partition}' places the machine, and a partition splits one copy \
                     of a machine over processes"
                ));
            }
        }
        for (&name, other) in &machines {
            let own = name == open;
            let mut joined: Vec<(&TargetId, &BindingConfig)> = other
                .bindings
                .iter()
                .filter(|(target, _)| own || target.name() == open)
                .collect();
            joined.sort_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
            for (target, binding) in joined {
                let at = format!("binding '{}' of machine '{name}'", target.as_str());
                if binding.delivery == Some(DeliveryMode::Causal) {
                    return refuse(format!(
                        "{at} declares `delivery: causal`, whose identity is the replica's and \
                         not the instance's"
                    ));
                }
                let transport = binding.transport.as_str();
                if !crate::mesh::transport::lookup(transport)
                    .is_some_and(|descriptor| descriptor.serves_open_instances)
                {
                    return refuse(format!(
                        "{at} is on transport '{transport}', whose links do not name the \
                         instance that sends and keep a mailbox for it; the transports that do: {}",
                        crate::mesh::transport::open_instance_alternatives()
                    ));
                }
                let (accepting, why) = if own {
                    ("listen", "the machine accepts")
                } else {
                    ("url", "another machine dials it")
                };
                if binding.extra.contains_key(accepting) {
                    return refuse(format!(
                        "{at} declares `{accepting}:`, so {why}, and an instance is named by \
                         the link it dials itself"
                    ));
                }
                // docs/adr/0117, D4: a server holds a request of an instance under the `key`
                // authenticator to a freshness step, which has no default.
                if !own
                    && binding.extra.get("authenticator").and_then(|a| a.as_str()) == Some("key")
                    && !binding.extra.contains_key("fresh_ms")
                {
                    return refuse(format!(
                        "{at} is under the `key` authenticator and declares no `fresh_ms:`, the \
                         step a request of an instance signs a value of, which has no default"
                    ));
                }
            }
        }
        // docs/adr/0113, D4 and D6: a server holds its members to terms the
        // deployment writes, and none of them has a default.
        let Some(members) = machine.members else {
            return refuse(
                "the machine declares no `members: { lease_ms, provisional_ms, \
                 max_instances }`, and none of the three has a default"
                    .to_string(),
            );
        };
        if let Some((field, reason)) = members_refusal(&members) {
            return Err(DeployError::InvalidMembers {
                machine: open.to_string(),
                field: Some(field),
                reason,
            });
        }
    }
    Ok(())
}

/// Why an open machine's `members:` cannot be kept, if it cannot, with the
/// field at fault: a field below 1, or a provisional lease longer than the
/// lease it leads to.
fn members_refusal(members: &MembersConfig) -> Option<(&'static str, String)> {
    let below = [
        ("lease_ms", members.lease_ms == 0),
        ("provisional_ms", members.provisional_ms == 0),
        ("max_instances", members.max_instances == 0),
        ("max_subscriptions", members.max_subscriptions == Some(0)),
    ];
    if let Some((field, _)) = below.into_iter().find(|(_, zero)| *zero) {
        return Some((
            field,
            format!(
                "`{field}` is 0, and a member is held for a millisecond at least, and one at \
                 least is held"
            ),
        ));
    }
    if members.person.is_some_and(|person| person.login_ms == 0) {
        return Some((
            "person",
            "`login_ms` is 0, and a person signs in while the offer waits".to_string(),
        ));
    }
    (members.provisional_ms > members.lease_ms).then(|| {
        (
            "provisional_ms",
            format!(
                "`provisional_ms` ({}) is longer than `lease_ms` ({}), and a member no \
                 session kept yet is held no longer than one a session kept",
                members.provisional_ms, members.lease_ms
            ),
        )
    })
}

/// Whether `name` may name an observed stream (docs/adr/0114, D6): a letter,
/// then letters, digits, `_` or `-`. A follower is told an entry of the
/// stream by the origin `journal://<stream>/<position>` (D4), which such a
/// name keeps one segment of the URI.
fn is_stream_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Refuse, as [`DeployError::InvalidJournal`], what the deployment alone
/// says of the event journal that cannot be kept (docs/adr/0114):
///
/// * `journal: true` on a machine that is no keyed pool: an entry is appended
///   by the write that keeps a session's checkpoint, and its stream is the
///   session (D1, D2);
/// * `follows:` on a machine that is no keyed pool, or one whose
///   `sessions.key_from` is `client`: an entry is delivered to the session
///   the key field of its data names, or to the pool's one session when
///   `key_from` is `none`, and it comes on no client's link (D4);
/// * `follows:` naming the machine itself, whose own entries were taken as
///   they were said and would take effect twice (D4); a name twice; a machine
///   that keeps no journal; a name that is neither a machine of the
///   deployment nor a stream of `streams:`; and a machine of another device,
///   whose journal is kept in a store a process of this one does not open
///   ("Not in scope": a journal several stores share);
/// * a stream of `streams:` whose name is no stream name
///   ([`is_stream_name`]) or is a machine's, since one name is never of both
///   (D4, D6), that names no schema, or names one twice or by an empty or
///   absolute path;
/// * `pull:` or `inbound:` of a stream (docs/adr/0243, D2; docs/adr/0238, step
///   8) that names no machine of the deployment, or one that is no keyed pool;
///   an `inbound:` machine that serves no HTTP API, over which the other
///   system tells its changes; both keys on one stream, whose entries one of
///   the two writes; and one machine that is the `inbound` of two streams,
///   whose document names neither.
///
/// What needs the documents (an entry's schema, the key field of a followed
/// entry) is judged where the machine is generated. Walks streams and machines
/// in name order, so the refusal reported first is the same on every run.
fn validate_journal(cfg: &DeployConfig) -> Result<(), DeployError> {
    let machines: BTreeMap<&str, (&str, &MachineConfig)> = cfg
        .topology
        .iter()
        .flat_map(|(device_name, device)| {
            device
                .machines
                .iter()
                .map(move |(name, machine)| (name.as_str(), (device_name.as_str(), machine)))
        })
        .collect();
    let mut inbound_of: BTreeMap<&str, &str> = BTreeMap::new();
    for (stream, declared) in &cfg.streams {
        let refuse = |reason: String| {
            Err(DeployError::InvalidJournal {
                at: JournalDeclaration::Stream {
                    stream: stream.clone(),
                },
                reason,
            })
        };
        if !is_stream_name(stream) {
            return refuse(
                "a stream's name is a letter, then letters, digits, `_` or `-`, so that the \
                 origin `journal://<stream>/<position>` a follower is told keeps it one segment"
                    .to_string(),
            );
        }
        if machines.contains_key(stream.as_str()) {
            return refuse(
                "a machine of the deployment has the same name, and a stream and a machine of \
                 one deployment have different names, so a name in `follows:` says which it is"
                    .to_string(),
            );
        }
        if declared.schemas.is_empty() {
            return refuse(
                "it names no schema, and an entry of an observed stream is a record of one of \
                 the stream's schemas"
                    .to_string(),
            );
        }
        let mut seen = std::collections::BTreeSet::new();
        for schema in &declared.schemas {
            if schema.trim().is_empty() || Path::new(schema).is_absolute() {
                return refuse(format!(
                    "the schema '{schema}' is not the path of a document relative to deploy.yaml"
                ));
            }
            if !seen.insert(schema.as_str()) {
                return refuse(format!("it names the schema '{schema}' twice"));
            }
        }
        // docs/adr/0243, D2 and docs/adr/0238, step 8: the machine whose sessions write the
        // stream is a keyed pool of the deployment, whose write of a session's checkpoint
        // appends what the session pulled or said.
        for (key, named, act, appended) in [
            (
                "pull",
                &declared.pull,
                "pull into",
                "a pulled page is appended by the write that keeps a keyed session's \
                 checkpoint, with the cursor past it",
            ),
            (
                "inbound",
                &declared.inbound,
                "say the entries of",
                "an observation is appended by the write that keeps the checkpoint of the \
                 keyed session that said it",
            ),
        ] {
            let Some(writer) = named else { continue };
            match machines.get(writer.as_str()) {
                None => {
                    return refuse(format!(
                        "its `{key}:` names '{writer}', which is no machine of the deployment, \
                         and the sessions that {act} a stream are those of one of its machines"
                    ))
                }
                Some((_, machine)) if machine.sessions.is_none() => {
                    return refuse(format!(
                        "its `{key}:` names '{writer}', which declares no `sessions:`, and \
                         {appended}"
                    ))
                }
                Some(_) => {}
            }
        }
        if let Some(inbound) = &declared.inbound {
            // docs/adr/0238, step 8, item 17: the other system tells its changes by the requests
            // it makes, which reach a machine over an HTTP API alone.
            let (_, says) = machines[inbound.as_str()];
            if !crate::mesh::http_api::serves(says) {
                return refuse(format!(
                    "its `inbound:` names '{inbound}', which declares no binding on \
                     `transport: http_api`, and what another system says reaches a machine as \
                     the requests its client makes there"
                ));
            }
            if declared.pull.is_some() {
                return refuse(
                    "it has both `pull:` and `inbound:`, and a stream is written from one \
                     side: the deployment's machine asks the other system for its changes, or \
                     the other system tells them"
                        .to_string(),
                );
            }
            if let Some(other) = inbound_of.insert(inbound.as_str(), stream.as_str()) {
                return refuse(format!(
                    "its `inbound:` names '{inbound}', which is the `inbound` of the stream \
                     '{other}' already, and the machine's document names no stream, so what it \
                     says is an entry of one"
                ));
            }
        }
    }
    for (&name, &(device, machine)) in &machines {
        if machine.journal && machine.sessions.is_none() {
            return Err(DeployError::InvalidJournal {
                at: JournalDeclaration::Journal {
                    machine: name.to_string(),
                },
                reason: "the machine declares no `sessions:`, and an entry is appended by the \
                         write that keeps a keyed session's checkpoint, to the stream that is \
                         the session"
                    .to_string(),
            });
        }
        if machine.follows.is_empty() {
            continue;
        }
        let refuse = |followed: Option<&str>, reason: String| {
            Err(DeployError::InvalidJournal {
                at: JournalDeclaration::Follows {
                    machine: name.to_string(),
                    followed: followed.map(str::to_string),
                },
                reason,
            })
        };
        match machine.sessions.as_ref().map(SessionsConfig::key_source) {
            None => {
                return refuse(
                    None,
                    "the machine declares no `sessions:`, and an entry it follows is delivered \
                     to the session `sessions.key_from` names for it"
                        .to_string(),
                )
            }
            Some(Ok(SessionKeySource::Client)) => {
                return refuse(
                    None,
                    "`sessions.key_from` is `client`, and an entry it follows comes on no \
                     client's link: name the field of the entries' data that keys the session \
                     (`data.<field>`), or keep one session that takes every entry (`none`)"
                        .to_string(),
                )
            }
            // docs/adr/0114, D4: a field of each entry's data names its session,
            // or the pool keeps one session that takes them all. A key source
            // that is none of these was refused by `validate_sessions`.
            Some(Ok(SessionKeySource::Field(_) | SessionKeySource::One) | Err(_)) => {}
        }
        let mut seen = std::collections::BTreeSet::new();
        for followed in &machine.follows {
            if !seen.insert(followed.as_str()) {
                return refuse(
                    Some(followed.as_str()),
                    format!("it names '{followed}' twice"),
                );
            }
            if followed == name {
                return refuse(
                    Some(followed.as_str()),
                    "the machine follows itself, and its own entries were taken in as they \
                     were said, so each would take effect twice"
                        .to_string(),
                );
            }
            match machines.get(followed.as_str()) {
                Some((_, other)) if !other.journal => {
                    return refuse(
                        Some(followed.as_str()),
                        format!(
                        "machine '{followed}' keeps no journal (`journal: true`), so it makes no \
                         entry to follow"
                    ),
                    )
                }
                Some((other_device, _)) if *other_device != device => {
                    return refuse(
                        Some(followed.as_str()),
                        format!(
                            "machine '{followed}' runs on device '{other_device}' and this one on \
                         '{device}', and a journal is read from the store its writer keeps, \
                         which a process of another device does not open"
                        ),
                    )
                }
                Some(_) => {}
                None if cfg.streams.contains_key(followed) => {}
                None => {
                    return refuse(
                        Some(followed.as_str()),
                        format!(
                            "'{followed}' is neither a machine of the deployment nor a stream of \
                         `streams:`"
                        ),
                    )
                }
            }
        }
    }
    Ok(())
}

/// Refuse what SCE_MESH.md section 10.11 refuses of `persistence:` and
/// `receipt:` when the deployment is read (docs/adr/0109, D10), each by a code
/// of its own:
///
/// * a machine's `receipt: { window, retry_ms }` block with a field below 1,
///   or on a machine none of whose bindings is durable, which leaves the block
///   reading nothing ([`DeployError::InvalidReceipt`]);
/// * a binding with `receipt: durable` one of whose machines is not
///   checkpointed ([`DeployError::ReceiptWithoutPersistence`]): the receiver
///   acknowledges only what a durable checkpoint holds and the sender keeps
///   what it sent in its own, so both ends checkpoint. A machine is
///   checkpointed when it declares `persistence: checkpoint` or is a keyed
///   pool, whose sessions are kept as their checkpoints, and an `invoked_by`
///   child when the top-level machine whose tree holds it is. An end this
///   deployment does not declare is the links' validation's to judge.
///
/// What needs the backend or the document is refused where the machine is
/// generated: a core that keeps no checkpoint or durable receipt
/// ([`crate::mesh::error::CodegenError::DurableReceiptUnsupported`]), which
/// leaves a durable binding only to the Rust host core and so only to the
/// transports it serves, each of which carries the acknowledgement back; and
/// a document with no saved state
/// ([`crate::mesh::error::CodegenError::PersistenceWithoutSavedState`]).
/// Walks machines in name order, and a machine's bindings in target order.
fn validate_receipt(cfg: &DeployConfig) -> Result<(), DeployError> {
    let machines: BTreeMap<&str, &MachineConfig> = cfg
        .topology
        .values()
        .flat_map(|device| {
            device
                .machines
                .iter()
                .map(|(name, machine)| (name.as_str(), machine))
        })
        .collect();
    for (&name, machine) in &machines {
        let mut targets: Vec<(&TargetId, &BindingConfig)> = machine.bindings.iter().collect();
        targets.sort_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
        let durable: Vec<&TargetId> = targets
            .iter()
            .filter(|(_, binding)| binding.receipt() == ReceiptMode::Durable)
            .map(|(target, _)| *target)
            .collect();
        if let Some(block) = &machine.receipt {
            let refuse = |reason: &str| {
                Err(DeployError::InvalidReceipt {
                    machine: name.to_string(),
                    reason: reason.to_string(),
                })
            };
            if block.window == 0 {
                return refuse(
                    "`window` is 0, and a durable binding holds at least one envelope \
                     unacknowledged",
                );
            }
            if block.retry_ms == 0 {
                return refuse(
                    "`retry_ms` is 0, and a held envelope waits at least 1 ms for its \
                     acknowledgement before it is sent again",
                );
            }
            if durable.is_empty() {
                return refuse(
                    "no binding of the machine declares `receipt: durable`, so the block sets \
                     nothing; make a binding durable or remove the block",
                );
            }
        }
        for target in durable {
            for end in [name, target.name()] {
                if machines.contains_key(end) && !checkpointed(&machines, end) {
                    return Err(DeployError::ReceiptWithoutPersistence {
                        machine: name.to_string(),
                        target: target.as_str().to_string(),
                        missing: end.to_string(),
                    });
                }
            }
        }
    }
    Ok(())
}

/// Whether the machine `name` of `machines` is checkpointed (SCE_MESH.md
/// section 10.11): it declares `persistence: checkpoint`, or is a keyed pool,
/// or is an `invoked_by` child of a machine that is. The walk up the
/// `invoked_by` chain is bounded by the machines there are, so a chain that
/// loops, which [`validate_child_entries`] refuses, ends.
fn checkpointed(machines: &BTreeMap<&str, &MachineConfig>, name: &str) -> bool {
    let mut at = name;
    for _ in 0..=machines.len() {
        let Some(machine) = machines.get(at) else {
            return false;
        };
        if machine.persistence.is_some() || machine.sessions.is_some() {
            return true;
        }
        match &machine.invoked_by {
            Some(parent) => at = parent.machine.as_str(),
            None => return false,
        }
    }
    false
}

/// Walk every machine that declared an explicit
/// `server.response_deadline_ms` and reject values below
/// [`MIN_SERVER_RESPONSE_DEADLINE_MS`], or declared on a transport
/// whose registry entry cannot arm the deadline. Runs at parse time so
/// the diagnostic surfaces the offending deploy.yaml line rather than a
/// silent runtime cleanup cascade — or, for the transport arm, rather
/// than a knob the generated router quietly ignores.
fn validate_server_response_deadline(cfg: &DeployConfig) -> Result<(), DeployError> {
    use std::collections::BTreeMap;
    let mut by_machine: BTreeMap<&str, &ServerConfig> = BTreeMap::new();
    for device in cfg.topology.values() {
        for (machine_name, machine) in &device.machines {
            if let Some(s) = &machine.server {
                by_machine.insert(machine_name.as_str(), s);
            }
        }
    }
    for (machine, server) in by_machine {
        if let Some(reason) = server.response_deadline_validation_error() {
            return Err(DeployError::InvalidServerResponseDeadline {
                machine: machine.to_string(),
                reason,
            });
        }
    }
    Ok(())
}

/// Ensure each machine name appears under at most one device.
///
/// Machine names are used globally (receiver lookup, SCXML `<send
/// target="#X"/>` resolution, generated C++ namespace `SCE::Generated::X`),
/// so duplicates across devices would cause ambiguous resolution at best
/// and silent code-collision at worst.
///
/// Uses `BTreeMap` for deterministic error messages — the first duplicate
/// reported is the alphabetically earliest machine name regardless of the
/// underlying `HashMap` iteration order.
fn validate_machine_name_uniqueness(cfg: &DeployConfig) -> Result<(), DeployError> {
    use std::collections::BTreeMap;
    let mut seen: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (device_name, device) in &cfg.topology {
        for machine_name in device.machines.keys() {
            seen.entry(machine_name.as_str())
                .or_default()
                .push(device_name.as_str());
        }
    }
    for (machine, devices) in seen {
        if devices.len() > 1 {
            let mut sorted: Vec<String> = devices.into_iter().map(String::from).collect();
            sorted.sort();
            return Err(DeployError::DuplicateMachine {
                machine: machine.to_string(),
                devices: sorted,
            });
        }
    }
    Ok(())
}

/// The machine entries that are child sessions (SCE_MESH.md §mesh-21.1 and
/// §mesh-21.2, "Child Sessions in Mesh"; docs/adr/0043), checked against the
/// deploy alone: each entry is a
/// machine the host starts (`source:`) or a child session (`invoked_by:`),
/// and not both; a child declares none of its parent process's sections; its
/// parent is a machine of its device whose chain of parents ends at a
/// machine the host starts; no two entries name one site; its parent is not
/// a server pool; and no partition places it.
///
/// What needs the parent's document (that the named `<invoke>` exists and has
/// a literal id, and that every talking child is named) is checked where the
/// parent is built, by
/// [`crate::mesh::topology::validate_child_session_sites`].
///
/// Walks entries in name order, so the refusal reported first is the same on
/// every run though `topology` is a `HashMap`. Assumes
/// [`validate_machine_name_uniqueness`] has run: a name is one entry.
fn validate_child_entries(cfg: &DeployConfig) -> Result<(), DeployError> {
    use crate::mesh::error::{ChildEntryFault, ParentChain};
    let mut entries: BTreeMap<&str, (&str, &MachineConfig)> = BTreeMap::new();
    for (device_name, device) in &cfg.topology {
        for (name, machine) in &device.machines {
            entries.insert(name.as_str(), (device_name.as_str(), machine));
        }
    }

    for (name, (_, machine)) in &entries {
        let fault = match (&machine.source, &machine.invoked_by) {
            (None, None) => Some(ChildEntryFault::NoOrigin),
            (Some(_), Some(_)) => Some(ChildEntryFault::BothOrigins),
            (Some(_), None) => None,
            (None, Some(_)) => [
                ("platform", machine.platform.is_some()),
                ("scheduler", machine.scheduler.is_some()),
                ("memory", machine.memory.is_some()),
                // A child is a session of its parent's tree, started by the
                // parent's `<invoke>`: it is not keyed, its parent is.
                ("sessions", machine.sessions.is_some()),
            ]
            .into_iter()
            .find(|(_, declared)| *declared)
            .map(|(section, _)| ChildEntryFault::ProcessSection(section)),
        };
        if let Some(fault) = fault {
            return Err(DeployError::ChildEntryShape {
                machine: (*name).to_string(),
                fault,
            });
        }
    }

    for (name, (device, machine)) in &entries {
        let Some(invoked_by) = &machine.invoked_by else {
            continue;
        };
        // The machines this child could name: those of its own device.
        let candidates = || -> Vec<String> {
            entries
                .iter()
                .filter(|(other, (other_device, _))| other != &name && other_device == device)
                .map(|(other, _)| (*other).to_string())
                .collect()
        };
        let parent_on_device = entries
            .get(invoked_by.machine.as_str())
            .is_some_and(|(parent_device, _)| parent_device == device);
        if !parent_on_device {
            return Err(DeployError::ChildUnknownParent {
                machine: (*name).to_string(),
                parent: invoked_by.machine.clone(),
                chain: ParentChain::default(),
                candidates: candidates(),
            });
        }
        // Up the chain of parents until a machine the host starts. A parent
        // that is no machine of the device is its own entry's refusal.
        let mut chain = vec![(*name).to_string()];
        let mut next = Some(invoked_by);
        while let Some(step) = next {
            let looped = chain.contains(&step.machine);
            chain.push(step.machine.clone());
            if looped {
                return Err(DeployError::ChildUnknownParent {
                    machine: (*name).to_string(),
                    parent: invoked_by.machine.clone(),
                    chain: ParentChain(chain),
                    candidates: candidates(),
                });
            }
            next = entries
                .get(step.machine.as_str())
                .and_then(|(_, parent)| parent.invoked_by.as_ref());
        }
    }

    let mut sites: BTreeMap<(&str, &str), &str> = BTreeMap::new();
    for (name, (_, machine)) in &entries {
        let Some(invoked_by) = &machine.invoked_by else {
            continue;
        };
        let site = (invoked_by.machine.as_str(), invoked_by.invoke.as_str());
        if let Some(first) = sites.insert(site, *name) {
            return Err(DeployError::ChildDuplicateSite {
                first: first.to_string(),
                second: (*name).to_string(),
                parent: invoked_by.machine.clone(),
                invoke: invoked_by.invoke.clone(),
            });
        }
        // A server pool on the C++ router, or a keyed pool on a host core
        // (SCE_MESH.md section 14.4): either runs many sessions under the
        // parent's one name.
        let pooled = entries
            .get(invoked_by.machine.as_str())
            .is_some_and(|(_, parent)| {
                parent.sessions.is_some()
                    || parent
                        .server
                        .as_ref()
                        .is_some_and(|server| server.instances.is_some())
            });
        if pooled {
            return Err(DeployError::ChildPooledParent {
                machine: (*name).to_string(),
                parent: invoked_by.machine.clone(),
            });
        }
    }

    if let Some(partitions) = &cfg.partitions {
        for (partition, decl) in partitions.iter() {
            let listed = decl
                .machines
                .iter()
                .find(|listed| sites.values().any(|child| child == &listed.as_str()));
            let placed = decl.contains.invokes.iter().find_map(|unit| {
                sites
                    .get(&(unit.machine.as_str(), unit.invoke.as_str()))
                    .map(|child| (*child).to_string())
            });
            if let Some(machine) = listed.cloned().or(placed) {
                return Err(DeployError::ChildPartitioned {
                    machine,
                    partition: partition.clone(),
                });
            }
        }
    }
    Ok(())
}

/// SCE Mesh RFC F.X-1 — hybrid (counter + optional author-pin) §mesh-9.6 SOMEIP
/// scxml-invoke service ID assignment. Returns the assignment map for use
/// by codegen; errors are converted to [`DeployError`] variants on the way
/// out so the validator and the codegen call site share one source of
/// truth.
///
/// **Participant projection.** A machine is a participant iff it (a)
/// declares `bindings["#X"].transport: someip` for a declared peer `X`
/// (excluding internal targets and dangling references) or (b) is named as
/// the peer `X` in such a binding from another machine. Mirrors the
/// projection of the legacy `validate_someip_scxml_invoke_service_id_collisions`
/// (deleted since), so the two validators saw the same set during the
/// F.X-1 → F.X-3 coexistence window. Same conservative single-domain
/// assumption — multi-OEM `vsomeip.json` `network:` boundaries are a
/// separate landing.
///
/// **Rejection shapes** (each maps to a typed [`DeployError`] variant):
/// 1. **Overflow** — participant count > 128 (the invoke sub-range ceiling
///    under subsystem range partitioning).
/// 2. **Pin out-of-range** — author-pinned `someip_service_id:` falls
///    outside the §mesh-9.6 invoke sub-range `[0x8100, 0x817F]` (the upper half
///    of the SCE-reserved range is reserved for §mesh-16.4 region-liveness).
/// 3. **Pin-vs-pin collision** — two or more machines pin the same value.
///
/// Pin-vs-auto collision is impossible by construction:
/// [`crate::mesh::transport::someip::assign_invoke_service_ids`]'s counter
/// skips slots already claimed by pins.
pub(crate) fn assign_someip_invoke_service_ids(
    cfg: &DeployConfig,
) -> Result<std::collections::BTreeMap<String, u16>, DeployError> {
    use crate::mesh::transport::someip::{assign_invoke_service_ids, AssignInvokeServiceIdError};

    let declared_machines: std::collections::HashSet<&str> = cfg
        .topology
        .values()
        .flat_map(|d| d.machines.keys().map(|k| k.as_str()))
        .collect();

    let mut participants: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for device in cfg.topology.values() {
        for (machine_name, machine_cfg) in &device.machines {
            for (target_id, binding) in &machine_cfg.bindings {
                if binding.transport != "someip" {
                    continue;
                }
                if target_id.is_internal() {
                    continue;
                }
                let peer = target_id.name();
                if !declared_machines.contains(peer) {
                    continue;
                }
                participants.insert(machine_name.clone());
                participants.insert(peer.to_string());
            }
        }
    }

    // Build the (machine_name → optional pin) map the assigner consumes.
    // A non-participant machine's `someip_service_id:` (if any) is ignored
    // — the field carries no meaning for machines that do not register a
    // §mesh-9.6 service. Surfacing a "pin on non-participant" rejection would
    // duplicate the upstream "binding refers to non-existent peer" check,
    // so silent ignore is the right shape (consistent with the participant
    // projection the legacy validator uses).
    let mut participants_with_pins: std::collections::BTreeMap<String, Option<u16>> =
        std::collections::BTreeMap::new();
    for name in &participants {
        let pin = cfg
            .topology
            .values()
            .find_map(|d| d.machines.get(name))
            .and_then(|m| m.someip_service_id);
        participants_with_pins.insert(name.clone(), pin);
    }

    match assign_invoke_service_ids(&participants_with_pins) {
        Ok(map) => Ok(map),
        Err(AssignInvokeServiceIdError::Overflow {
            participant_count,
            ceiling,
        }) => Err(DeployError::SomeipScxmlInvokeServiceIdOverflow {
            participant_count,
            ceiling,
        }),
        Err(AssignInvokeServiceIdError::PinOutOfRange {
            machine,
            pinned_id,
            range_lo,
            range_hi,
        }) => Err(DeployError::SomeipScxmlInvokeServiceIdPinOutOfRange {
            machine,
            pinned_id,
            range_lo,
            range_hi,
        }),
        Err(AssignInvokeServiceIdError::PinCollision {
            machines,
            pinned_id,
        }) => Err(DeployError::SomeipScxmlInvokeServiceIdPinCollision {
            machines,
            pinned_id,
        }),
    }
}

/// Parse-time validator wrapper around [`assign_someip_invoke_service_ids`].
/// Discards the assignment map; codegen calls the assigner directly to
/// obtain the same map without re-running the participant projection.
fn validate_someip_scxml_invoke_service_ids(cfg: &DeployConfig) -> Result<(), DeployError> {
    assign_someip_invoke_service_ids(cfg).map(|_| ())
}

/// Walk the deploy participant set for §mesh-16.4 SomeIP region-partition
/// liveness, project each (machine, partition) pair into the canonical
/// participant key `<machine>__P__<partition>`, gather per-partition
/// pins from `someip_liveness_service_id:`, and run the F.X-3 hybrid
/// allocator
/// ([`crate::mesh::transport::someip::assign_liveness_service_ids`]).
/// Returns the deterministic
/// `BTreeMap<participant_key, vsomeip::service_t>` codegen consumes for
/// the §mesh-16.4 SomeIP path.
///
/// **Participant projection.** Every partition that hosts a machine
/// which (a) declares `liveliness:` AND (b) uses SomeIP transport AND
/// (c) appears across ≥2 sibling partitions is a liveness participant.
/// The `validate_liveliness` gate already enforces (b) AND (c) when (a)
/// holds, so this function is a participant collector — the
/// well-formedness of the input is upstream's concern.
///
/// **Rejection shapes** (each maps to a typed [`DeployError`] variant):
/// 1. **Overflow** — participant count > 128 (the liveness sub-range
///    ceiling under subsystem range partitioning, RFC F.X-3 D1).
/// 2. **Pin out-of-range** — author-pinned `someip_liveness_service_id:`
///    falls outside the §mesh-16.4 liveness sub-range `[0x8180, 0x81FF]`.
/// 3. **Pin-vs-pin collision** — two or more partitions pin the same
///    value.
///
/// Pin-vs-auto collision is impossible by construction (assigner counter
/// skips reserved slots).
pub(crate) fn assign_someip_liveness_service_ids(
    cfg: &DeployConfig,
) -> Result<std::collections::BTreeMap<String, u16>, DeployError> {
    use crate::mesh::transport::someip::{
        assign_liveness_service_ids, AssignLivenessServiceIdError,
    };

    // 1. Identify SomeIP-transport machines that opt into `liveliness:`
    //    AND appear across ≥2 sibling partitions. Region-liveness (row 13)
    //    is partition-axis-keyed; a machine in a single partition has no
    //    sibling for `register_availability_handler` to observe. This
    //    self-contained projection check no longer relies on
    //    `validate_liveliness` to gate single-partition out — RFC F.X-4
    //    D4 loosened that gate to accept single-partition SOMEIP
    //    (row 8 covers it), so the F.X-3 assigner explicitly narrows to
    //    its own row-13 scope here.
    let mut someip_liveness_machines: std::collections::BTreeSet<&str> =
        std::collections::BTreeSet::new();
    for device in cfg.topology.values() {
        for (machine_name, machine_cfg) in &device.machines {
            if machine_cfg.liveliness.is_none() {
                continue;
            }
            if !machine_uses_someip_transport(machine_cfg) {
                continue;
            }
            // A machine using both Zenoh and SomeIP routes liveness over
            // Zenoh; the F.X-3 SomeIP path activates only when SomeIP
            // is the sole transport carrying the liveness signal.
            if machine_uses_zenoh_transport(machine_cfg) {
                continue;
            }
            // ≥2 partition gate (row-13-specific; row 8 has no such
            // requirement under RFC F.X-4).
            let sibling_partition_count = cfg.partitions.as_ref().map_or(0, |m| {
                m.iter()
                    .filter(|(_, p)| p.machines.iter().any(|n| n == machine_name))
                    .count()
            });
            if sibling_partition_count < 2 {
                continue;
            }
            someip_liveness_machines.insert(machine_name.as_str());
        }
    }

    // 2. For each (machine, partition) pair, build the participant key
    //    and collect the optional pin. BTreeMap insertion order = lex
    //    order so the assigner's deterministic output is preserved.
    let mut participants_with_pins: std::collections::BTreeMap<String, Option<u16>> =
        std::collections::BTreeMap::new();
    if let Some(partitions) = cfg.partitions.as_ref() {
        for (partition_name, partition_decl) in partitions.iter() {
            for machine_name in &partition_decl.machines {
                if !someip_liveness_machines.contains(machine_name.as_str()) {
                    continue;
                }
                let key = format!("{machine_name}__P__{partition_name}");
                participants_with_pins.insert(key, partition_decl.someip_liveness_service_id);
            }
        }
    }

    match assign_liveness_service_ids(&participants_with_pins) {
        Ok(map) => Ok(map),
        Err(AssignLivenessServiceIdError::Overflow {
            participant_count,
            ceiling,
        }) => Err(DeployError::SomeipLivenessServiceIdOverflow {
            participant_count,
            ceiling,
        }),
        Err(AssignLivenessServiceIdError::PinOutOfRange {
            partition_key,
            pinned_id,
            range_lo,
            range_hi,
        }) => Err(DeployError::SomeipLivenessServiceIdPinOutOfRange {
            partition_key,
            pinned_id,
            range_lo,
            range_hi,
        }),
        Err(AssignLivenessServiceIdError::PinCollision {
            partition_keys,
            pinned_id,
        }) => Err(DeployError::SomeipLivenessServiceIdPinCollision {
            partition_keys,
            pinned_id,
        }),
    }
}

/// Parse-time validator wrapper around [`assign_someip_liveness_service_ids`].
/// Discards the assignment map; codegen calls the assigner directly to
/// obtain the same map without re-running the participant projection.
fn validate_someip_liveness_service_ids(cfg: &DeployConfig) -> Result<(), DeployError> {
    assign_someip_liveness_service_ids(cfg).map(|_| ())
}

/// Walk the deploy participant set for §mesh-16.7 row 8 SOME/IP machine-level
/// liveness, collect each SOME/IP `liveliness:`-opt-in machine as a
/// participant keyed on `<machine>`, gather per-machine pins from
/// `someip_machine_liveness_service_id:`, and run the F.X-4 hybrid
/// allocator
/// ([`crate::mesh::transport::someip::assign_machine_liveness_service_ids`]).
/// Returns the deterministic
/// `BTreeMap<machine_name, vsomeip::service_t>` codegen consumes for the
/// §mesh-16.7 SOMEIP machine-level liveness path.
///
/// **Participant projection (RFC F.X-4 D4-shape-1).** Every machine that
/// (a) declares `liveliness:` AND (b) uses SOME/IP transport AND (c) does
/// NOT use Zenoh transport (Zenoh covers row 8 unconditionally via the
/// 2-segment `sce/live/<machine>` token) is a participant. Critically,
/// **partition count is irrelevant for machine-level liveness** —
/// single-partition SOME/IP machines that opt into `liveliness:` are
/// valid F.X-4 participants and must reach codegen. This is the explicit
/// difference from F.X-3's region-liveness participant projection (which
/// requires ≥2 sibling partitions).
///
/// **Rejection shapes** (each maps to a typed [`DeployError`] variant):
/// 1. **Overflow** — participant count > 128 (the F.X-4 sub-range
///    ceiling, RFC F.X-4 D1).
/// 2. **Pin out-of-range** — author-pinned
///    `someip_machine_liveness_service_id:` falls outside the §mesh-16.7
///    SOME/IP machine-liveness sub-range `[0x8280, 0x82FF]`.
/// 3. **Pin-vs-pin collision** — two or more machines pin the same value.
///
/// Pin-vs-auto collision is impossible by construction (assigner counter
/// skips reserved slots).
pub(crate) fn assign_someip_machine_liveness_service_ids(
    cfg: &DeployConfig,
) -> Result<std::collections::BTreeMap<String, u16>, DeployError> {
    use crate::mesh::transport::someip::{
        assign_machine_liveness_service_ids, AssignMachineLivenessServiceIdError,
    };

    // BTreeMap insertion preserves lex order so the assigner's
    // deterministic output is stable across deploy.yaml edits that
    // don't change the participant set.
    let mut participants_with_pins: std::collections::BTreeMap<String, Option<u16>> =
        std::collections::BTreeMap::new();
    for device in cfg.topology.values() {
        for (machine_name, machine_cfg) in &device.machines {
            if machine_cfg.liveliness.is_none() {
                continue;
            }
            if !machine_uses_someip_transport(machine_cfg) {
                continue;
            }
            // A machine using both Zenoh and SomeIP routes liveness over
            // Zenoh; the F.X-4 SomeIP path activates only when SomeIP
            // is the sole transport carrying the liveness signal.
            if machine_uses_zenoh_transport(machine_cfg) {
                continue;
            }
            participants_with_pins.insert(
                machine_name.clone(),
                machine_cfg.someip_machine_liveness_service_id,
            );
        }
    }

    match assign_machine_liveness_service_ids(&participants_with_pins) {
        Ok(map) => Ok(map),
        Err(AssignMachineLivenessServiceIdError::Overflow {
            participant_count,
            ceiling,
        }) => Err(DeployError::SomeipMachineLivenessServiceIdOverflow {
            participant_count,
            ceiling,
        }),
        Err(AssignMachineLivenessServiceIdError::PinOutOfRange {
            machine,
            pinned_id,
            range_lo,
            range_hi,
        }) => Err(DeployError::SomeipMachineLivenessServiceIdPinOutOfRange {
            machine,
            pinned_id,
            range_lo,
            range_hi,
        }),
        Err(AssignMachineLivenessServiceIdError::PinCollision {
            machines,
            pinned_id,
        }) => Err(DeployError::SomeipMachineLivenessServiceIdPinCollision {
            machines,
            pinned_id,
        }),
    }
}

/// Parse-time validator wrapper around
/// [`assign_someip_machine_liveness_service_ids`]. Discards the assignment
/// map; codegen calls the assigner directly to obtain the same map without
/// re-running the participant projection.
fn validate_someip_machine_liveness_service_ids(cfg: &DeployConfig) -> Result<(), DeployError> {
    assign_someip_machine_liveness_service_ids(cfg).map(|_| ())
}

// ── Helpers for topology/codegen ────────────────────────────

impl DeployConfig {
    /// The label a refusal of a fact this deployment states carries as its
    /// `location.file`: the path it was read from, as given, or
    /// [`DEPLOY_FILE_NAME`] for a text that came with none.
    ///
    /// ⚠ Every such refusal used to carry the literal `deploy.yaml`, so a
    /// deployment read from `site/a.yaml` was reported at a file of another
    /// name, and two deployments of one build were reported at the same one.
    pub fn label(&self) -> &str {
        self.source.as_deref().unwrap_or(DEPLOY_FILE_NAME)
    }

    /// Where in this deployment's text `err` stands, when it is a refusal of
    /// a key of it ([`DeployError::mark_in`]): with [`Self::label`], the
    /// `location` of its record. `None` for any other refusal, and for a
    /// deployment that keeps no text.
    pub fn mark_of(
        &self,
        err: &crate::mesh::error::MeshError,
    ) -> Option<crate::mesh::deploy_marks::Mark> {
        match err {
            crate::mesh::error::MeshError::Deploy(refusal) => {
                refusal.mark_in(self.text.as_deref()?)
            }
            _ => None,
        }
    }

    /// What this deployment's storing forms hold (docs/adr/0077 §7), as a
    /// compile takes it.
    pub fn codec_capacities(&self) -> crate::forge::model::CodecCapacities {
        self.codecs
            .iter()
            .map(|(codec, config)| (codec.clone(), config.capacity.clone()))
            .collect()
    }

    /// Whether a machine of this deployment holds the build to C's limits on
    /// identifiers (`platform.strict_c99_identifiers: true`): a name the
    /// generator makes of others, an instance's unit among them
    /// (docs/adr/0166, D6), is then held to the 63 significant characters
    /// C11 gives an internal identifier.
    pub fn holds_strict_identifiers(&self) -> bool {
        self.topology
            .values()
            .flat_map(|device| device.machines.values())
            .any(|machine| {
                machine
                    .platform
                    .as_ref()
                    .and_then(|platform| platform.strict_c99_identifiers)
                    == Some(true)
            })
    }

    /// Find the device config that owns a given machine.
    ///
    /// Since devices are a flat `HashMap`, this is O(devices) — fine for
    /// any realistic deployment. Returns `None` if the machine is not
    /// declared on any device.
    pub fn device_for_machine(&self, machine_name: &str) -> Option<&DeviceConfig> {
        self.device_entry_for_machine(machine_name).map(|(_, d)| d)
    }

    /// The name `deploy.yaml` gives the device that owns a machine.
    ///
    /// The name is the map key, which [`Self::device_for_machine`]
    /// cannot return. Surfaces that report a deployment to a human need
    /// it — the pseudocode review surface says which device a machine
    /// runs on, and "the device" is not a fact a reviewer can act on.
    pub fn device_name_for_machine(&self, machine_name: &str) -> Option<&str> {
        self.device_entry_for_machine(machine_name)
            .map(|(name, _)| name.as_str())
    }

    /// The child sessions `parent` starts that the deploy names, as
    /// `(child name, invoke id)` sorted by name (SCE_MESH.md, "Child Sessions
    /// in Mesh").
    pub fn children_of(&self, parent: &str) -> Vec<(&str, &str)> {
        let mut children: Vec<(&str, &str)> = self
            .topology
            .values()
            .flat_map(|device| device.machines.iter())
            .filter_map(|(name, machine)| {
                machine
                    .invoked_by
                    .as_ref()
                    .filter(|site| site.machine == parent)
                    .map(|site| (name.as_str(), site.invoke.as_str()))
            })
            .collect();
        children.sort_unstable();
        children
    }

    /// Whether `machine_name` is a machine of this deployment that runs as an
    /// open set of instances ([`MachineConfig::is_open`]).
    pub fn is_open_machine(&self, machine_name: &str) -> bool {
        self.device_for_machine(machine_name)
            .and_then(|device| device.machines.get(machine_name))
            .is_some_and(MachineConfig::is_open)
    }

    /// The terms of membership of each machine this deployment runs as an open
    /// set of instances, by its name (docs/adr/0113, D4 and D6): what a server
    /// bound to one holds its instances to. Parse-time validation gave every
    /// open machine its `members:`.
    pub fn open_members(&self) -> BTreeMap<String, MembersConfig> {
        self.topology
            .values()
            .flat_map(|device| device.machines.iter())
            .filter(|(_, machine)| machine.is_open())
            .filter_map(|(name, machine)| Some((name.clone(), machine.members?)))
            .collect()
    }

    /// The first machine, in name order, this deployment runs as an open set
    /// of instances, which a backend that serves none names when it refuses
    /// the deployment (docs/adr/0113, D7).
    pub fn first_open_machine(&self) -> Option<&str> {
        self.topology
            .values()
            .flat_map(|device| device.machines.iter())
            .filter(|(_, machine)| machine.is_open())
            .map(|(name, _)| name.as_str())
            .min()
    }

    /// One predicate for "which device owns this machine", so the name
    /// and the config can never come from different devices.
    fn device_entry_for_machine(&self, machine_name: &str) -> Option<(&String, &DeviceConfig)> {
        self.topology
            .iter()
            .find(|(_, d)| d.machines.contains_key(machine_name))
    }

    /// Find a machine name in deploy.yaml by matching the source filename.
    ///
    /// Fallback for when `model.name` (the machine name, the file stem
    /// written as an identifier) does not match the deploy.yaml key. This
    /// happens when the SCXML `name` attribute differs from the filename
    /// (e.g., `motor_someip_multi.scxml` has `<scxml name="motor">` and
    /// deploy.yaml uses `motor:` as the key).
    ///
    /// Returns the deploy.yaml machine key whose `source:` is a `.scxml`
    /// document the statechart parser names `machine`: the stem of its file
    /// written as an identifier
    /// ([`crate::model::statechart_machine_name`]), so a `source:` of
    /// `motor-ctl.scxml` is found by the machine `motor_ctl` its parse
    /// produces. Returns `None` if no match.
    pub fn find_machine_name_by_source(&self, machine: &str) -> Option<String> {
        for device in self.topology.values() {
            for (name, cfg) in &device.machines {
                let Some(source) = cfg.source_path() else {
                    continue;
                };
                let file_name = source.rsplit('/').next().unwrap_or(source);
                let Some(stem) = file_name.strip_suffix(".scxml") else {
                    continue;
                };
                if crate::model::statechart_machine_name(stem) == machine {
                    return Some(name.clone());
                }
            }
        }
        None
    }

    /// The key of the machine a statechart whose parse names it `machine` is
    /// generated as: `machine` where this deployment declares a machine of that
    /// name, else the machine whose `source:` is the document
    /// ([`Self::find_machine_name_by_source`]), else `machine` itself, which then
    /// names none of this deployment's. The one resolution every deploy-derived
    /// step of a machine's generation reads its entry by, so no two steps judge
    /// different entries of one machine.
    pub fn machine_key_for(&self, machine: &str) -> String {
        if self.device_for_machine(machine).is_some() {
            return machine.to_string();
        }
        self.find_machine_name_by_source(machine)
            .unwrap_or_else(|| machine.to_string())
    }

    /// What this deployment states of the machine a statechart whose parse names it
    /// `machine` is generated as ([`Self::machine_key_for`]), by its key: `None` for
    /// a document that is no machine of it.
    pub fn machine_entry_for(&self, machine: &str) -> Option<(String, &MachineConfig)> {
        let key = self.machine_key_for(machine);
        let entry = self.device_for_machine(&key)?.machines.get(&key)?;
        Some((key, entry))
    }
}

// ── Cross-machine EventSchema validation ───────────────────────
//
// For every `<send target="#X">` whose sender and receiver are
// distinct machines on the mesh topology, the validator compares
// the EventSchema each side imports for the send's `event` name and
// rejects three divergence shapes (per
// [`crate::mesh::error::EventSchemaMismatchReason`]):
//
//   * NotOneSchema — both sides declare a schema and the two are not
//     revisions of one schema
//     ([`crate::forge::schema_revision::divergence`], docs/adr/0044;
//     [`crate::forge::schema_revision::scoped_divergence`] for a schema
//     whose field holds a list, a record, a union or an optional over
//     one, docs/adr/0086 section 10).
//     Two revisions of one schema pass: the devices of one deployment
//     run different builds while it is upgraded, and every lane reads
//     an older delivery through its defaults and walks past a newer
//     delivery's added fields.
//   * SenderOnly — sender declares a schema, receiver does not.
//   * ReceiverOnly — receiver declares a schema, sender does not.
//
// Both-schemaless events fall through silently per the schemaless
// fallback (the same contract the receive-side and send-side
// validators honour). W3C-reserved targets (`#_parent` / `#_child`
// / `#_internal` / `#_scxml_`) and intra-machine sends skip the
// cross-machine check by construction. Dynamic targets
// (`<send targetexpr="…">`) and dynamic event names
// (`<send eventexpr="…">`) are not statically resolvable and skip
// silently — the existing typed-expression pipeline catches deeper
// misuse at codegen time.

/// Per-statechart `<send>` / `<raise>` action gathered for the
/// cross-machine schema validator. Carries only the fields the
/// validator reads to keep the borrow surface small and the walker
/// independent of the full executable-content shape.
struct CrossMachineSendSite<'a> {
    /// SCXML event name (the `event="..."` attribute).
    event_name: &'a str,
    /// Raw `target` attribute value, including the leading `#`.
    target: &'a str,
}

/// Recursive walk over an action sequence (transition body,
/// onentry/onexit block, initial-transition / history-default
/// sequence, `<if>` / `<foreach>` body) collecting every
/// `<send target="#X">` site whose event + target are statically
/// resolvable. Dynamic shapes silently skip by contract.
fn collect_cross_machine_send_sites<'a>(
    actions: &'a [crate::model::Action],
    out: &mut Vec<CrossMachineSendSite<'a>>,
) {
    for action in actions {
        if action.action_type == "send" || action.action_type == "raise" {
            // Dynamic event name (`eventexpr`) or dynamic target
            // (`targetexpr`) sites are not resolvable here; the
            // typed-expression pipeline catches misuse at codegen.
            if !action.event.is_empty() && !action.target.is_empty() {
                out.push(CrossMachineSendSite {
                    event_name: &action.event,
                    target: &action.target,
                });
            }
        }
        // Composite-action bodies. Which blocks those are is
        // `Action::nested_blocks` — the shapes are mutually exclusive by
        // `action_type`, and it lists them all unconditionally because an
        // empty vec costs nothing and a list keyed on the type would be a
        // second place to forget one.
        for block in action.nested_blocks() {
            collect_cross_machine_send_sites(block.actions, out);
        }
    }
}

/// Cross-machine
/// EventSchema consistency check. See module-level commentary above
/// for the full rejection-shape contract.
///
/// `scxml_models` is the orchestrator's pass-2 capture (each entry
/// is `(path, SCXMLModel)`). The deploy topology resolves each
/// machine's `source:` against the SCXML model by file basename so
/// the validator can build per-machine schema visibility from the
/// statechart's `<sce:import>` declarations.
///
/// `event_schemas_by_doc_name` is the build-wide EventSchema
/// registry keyed by file stem; the per-statechart resolver
/// (`crate::forge::event_schema_check::resolve_imported_event_schemas`)
/// projects each machine's in-scope schemas out of this registry.
///
/// Returns the first failing diagnostic. Today's traversal order is
/// machine-name lexicographic (BTreeMap iteration) and within a
/// machine, document-order over the SCXML state graph — stable
/// across builds so fixture asserts can pin the offending send
/// without flakiness.
pub fn validate_event_schemas_cross_machine(
    cfg: &DeployConfig,
    scxml_models: &[(std::path::PathBuf, crate::model::SCXMLModel)],
) -> Result<(), DeployError> {
    use std::collections::BTreeMap;
    use std::path::Path;

    // Step 1: machine name → &SCXMLModel. Match by file basename
    // (each machine's `source:` resolves to exactly one SCXMLModel
    // in pass-2's vector; collisions are unreachable because the
    // orchestrator already de-dupes scxml paths upstream).
    let mut machine_to_scxml: BTreeMap<&str, &crate::model::SCXMLModel> = BTreeMap::new();
    for device in cfg.topology.values() {
        for (machine_name, machine_cfg) in &device.machines {
            // A child session's document is its parent's `<invoke>`'s, not a
            // file of the build's set, so it has no basename to match here.
            let source_basename = machine_cfg
                .source_path()
                .and_then(|source| Path::new(source).file_name())
                .and_then(|s| s.to_str())
                .unwrap_or("");
            if source_basename.is_empty() {
                continue;
            }
            if let Some((_, model)) = scxml_models.iter().find(|(path, _)| {
                path.file_name().and_then(|s| s.to_str()) == Some(source_basename)
            }) {
                machine_to_scxml.insert(machine_name.as_str(), model);
            }
        }
    }

    // Step 2: machine name → its resolved schema visibility, read from
    // the model rather than re-resolved here.
    //
    // `imported_event_schemas` is the map the parse seam resolved by
    // following each `<sce:import src="…">` to the document it names, and
    // it is what every backend lowers against. Re-deriving per-machine
    // visibility from a build-wide index keyed by file stem would answer
    // the same question a second, weaker way — two documents with the same
    // stem index identically — so a cross-machine mismatch could be
    // declared (or missed) against a schema neither machine actually
    // generates. Comparing what the machines really carry is the only
    // comparison worth making.
    let mut machine_to_schemas: BTreeMap<
        &str,
        &BTreeMap<String, crate::forge::model::EventSchemaModel>,
    > = BTreeMap::new();
    for (machine_name, scxml) in &machine_to_scxml {
        machine_to_schemas.insert(*machine_name, &scxml.imported_event_schemas);
    }

    // Step 3: walk each machine's SCXML for cross-machine
    // `<send target="#X">` sites and compare schemas.
    for (sender_machine, scxml) in &machine_to_scxml {
        let mut sites: Vec<CrossMachineSendSite> = Vec::new();
        for block in scxml.content_blocks() {
            collect_cross_machine_send_sites(block.actions(), &mut sites);
        }

        let sender_schemas = machine_to_schemas
            .get(sender_machine)
            .expect("inserted above");

        for site in &sites {
            // Strip the leading `#` per
            // [`crate::mesh::target::TargetId::name`]. Reject
            // W3C-reserved targets here without a TargetId roundtrip
            // — the literal-set match is short and the
            // failure-mode-of-interest here is cross-machine
            // routing, not the W3C internals.
            if !site.target.starts_with('#') {
                continue;
            }
            let target_name = &site.target[1..];
            if matches!(target_name, "_parent" | "_child" | "_internal" | "_scxml_") {
                continue;
            }
            if target_name.is_empty() {
                continue;
            }
            if target_name == *sender_machine {
                // Intra-machine self-send — no cross-machine
                // consistency question.
                continue;
            }
            let Some(receiver_schemas) = machine_to_schemas.get(target_name) else {
                // Target machine is unknown to this build's deploy
                // topology. Either the author named a non-mesh
                // target (e.g. `#http_gateway` resolved through a
                // binding to an external transport) or the deploy
                // declaration is incomplete. Either way, schema
                // validation has no peer to compare against; the
                // existing topology/transport validators are the
                // load-bearing rejection signal for unrouted
                // targets.
                continue;
            };
            let sender_schema = sender_schemas.get(site.event_name);
            let receiver_schema = receiver_schemas.get(site.event_name);
            let mismatch = match (sender_schema, receiver_schema) {
                (None, None) => None,
                (Some(_), None) => Some(crate::mesh::error::EventSchemaMismatchReason::SenderOnly),
                (None, Some(_)) => {
                    Some(crate::mesh::error::EventSchemaMismatchReason::ReceiverOnly)
                }
                // Two revisions of one schema pass, an enum field of each
                // holding two revisions of one enum (the document each
                // side's schema names for the field); anything else is
                // refused with the field the two part on.
                // A schema that holds a list, a record or an optional over
                // either is judged field by field over the whole type, each
                // side's records and unions read in the scope of the document
                // that declares the field, whatever the machine imports itself
                // (docs/adr/0086, section 10). A side whose imports were read
                // with no sibling files holds no such documents, and the two
                // part at the composed field.
                (Some(s), Some(r)) => match (s.entry_schema(), r.entry_schema()) {
                    (Err(composed), _) | (_, Err(composed)) => {
                        use crate::forge::schema_revision::ScopedSchema;
                        let sender = ScopedSchema::imported(scxml, site.event_name);
                        let receiver = machine_to_scxml
                            .get(target_name)
                            .and_then(|receiver| ScopedSchema::imported(receiver, site.event_name));
                        let parted = match (sender, receiver) {
                            (Some(sender), Some(receiver)) => {
                                crate::forge::schema_revision::scoped_divergence(sender, receiver)
                            }
                            _ => Some(crate::forge::schema_revision::composed_parting(
                                s,
                                r,
                                &composed.field,
                            )),
                        };
                        parted.map(|divergence| {
                            crate::mesh::error::EventSchemaMismatchReason::NotOneSchema {
                                sender_revision: s.revision(),
                                receiver_revision: r.revision(),
                                divergence: Box::new(divergence),
                            }
                        })
                    }
                    (Ok(s), Ok(r)) => {
                        let no_enums = BTreeMap::new();
                        let sender_enums = scxml
                            .enum_documents
                            .by_field
                            .get(site.event_name)
                            .unwrap_or(&no_enums);
                        let receiver_enums = machine_to_scxml
                            .get(target_name)
                            .and_then(|receiver| {
                                receiver.enum_documents.by_field.get(site.event_name)
                            })
                            .unwrap_or(&no_enums);
                        let parted = crate::forge::schema_revision::divergence_with_enums(
                            &s,
                            sender_enums,
                            &r,
                            receiver_enums,
                        );
                        parted.map(|divergence| {
                            crate::mesh::error::EventSchemaMismatchReason::NotOneSchema {
                                sender_revision: s.revision(),
                                receiver_revision: r.revision(),
                                divergence: Box::new(divergence),
                            }
                        })
                    }
                },
            };
            if let Some(reason) = mismatch {
                return Err(DeployError::EventSchemaMismatch {
                    event_name: site.event_name.to_string(),
                    sender_machine: sender_machine.to_string(),
                    receiver_machine: target_name.to_string(),
                    reason,
                });
            }
        }
    }
    Ok(())
}

// ── Tests ────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    /// A deployment read from a path is labelled by that path, as given;
    /// one parsed from text alone by the file's conventional name.
    #[test]
    fn a_deployment_is_labelled_by_the_path_it_was_read_from() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let path = dir.path().join("edge-site.yaml");
        std::fs::write(&path, "version: \"1.0\"\n").expect("the deployment is written");
        let read = parse_deploy(&path).expect("the deployment parses");
        assert_eq!(read.label(), path.display().to_string());
        assert_ne!(read.label(), DEPLOY_FILE_NAME);

        let text = parse_deploy_str("version: \"1.0\"\n").expect("the text parses");
        assert_eq!(text.source, None);
        assert_eq!(text.label(), DEPLOY_FILE_NAME);
    }

    /// `source` is the reader's, never a key of the file: a deployment that
    /// writes it is refused as any unknown key is.
    #[test]
    fn source_is_not_a_key_of_the_file() {
        assert!(parse_deploy_str("version: \"1.0\"\nsource: elsewhere.yaml\n").is_err());
    }

    /// Field names declared by `struct <name>` in this very file, in
    /// source order, excluding the flattened `extra` catch-all.
    ///
    /// Reading the source back is the only way to keep
    /// [`BINDING_TYPED_FIELDS`] honest: serde consumes the typed fields
    /// before `extra` sees them, so a field added to the struct and
    /// forgotten here would silently drop out of the legal-key list an
    /// author is shown — the diagnostic would name a key the schema
    /// does accept.
    fn declared_fields(struct_name: &str) -> Vec<String> {
        let src = include_str!("deploy.rs");
        let header = format!("pub struct {struct_name} {{\n");
        let start = src.find(&header).expect("struct declaration") + header.len();
        let body = &src[start..];
        let end = body.find("\n}\n").expect("struct terminator");
        let body = &body[..end];

        assert!(
            !body.contains("#[serde(rename"),
            "{struct_name} gained a serde rename — the wire key no longer \
             matches the Rust field name, so this extractor would report \
             the wrong legal-key list"
        );

        body.lines()
            .filter_map(|l| l.trim().strip_prefix("pub "))
            .filter_map(|l| l.split(':').next())
            .map(str::to_string)
            .filter(|f| f != "extra")
            .collect()
    }

    #[test]
    fn binding_typed_fields_match_the_struct() {
        assert_eq!(declared_fields("BindingConfig"), BINDING_TYPED_FIELDS);
    }

    #[test]
    fn server_typed_fields_match_the_struct() {
        assert_eq!(declared_fields("ServerConfig"), SERVER_TYPED_FIELDS);
    }

    #[test]
    fn supported_version_accepted() {
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml }
"#;
        let cfg = parse_deploy_str(yaml).expect("parse");
        assert_eq!(cfg.version.as_deref(), Some("1.0"));
    }

    #[test]
    fn missing_version_accepted() {
        let yaml = r#"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml }
"#;
        let cfg = parse_deploy_str(yaml).expect("parse");
        assert!(cfg.version.is_none());
    }

    #[test]
    fn unknown_version_rejected() {
        let yaml = r#"
version: "9.9"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml }
"#;
        match parse_deploy_str(yaml) {
            Err(DeployError::UnsupportedVersion { found, supported }) => {
                assert_eq!(found, "9.9");
                assert!(supported.contains(&"1.0"));
            }
            other => panic!("expected UnsupportedVersion, got {other:?}"),
        }
    }

    #[test]
    fn bindings_default_to_empty() {
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      motor: { source: motor.scxml }
"#;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let motor = &cfg.topology["ecu1"].machines["motor"];
        assert_eq!(motor.source_path(), Some("motor.scxml"));
        assert!(motor.invoked_by.is_none());
        assert!(motor.bindings.is_empty());
    }

    #[test]
    fn device_transports_parsed() {
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    transports:
      zenoh_keyexpr:
        mode: peer
        connect:
          - "tcp/192.168.1.1:7447"
        listen:
          - "tcp/0.0.0.0:7447"
    machines:
      brake:
        source: brake.scxml
"#;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let zenoh = cfg.topology["ecu1"]
            .transports
            .zenoh_keyexpr
            .as_ref()
            .expect("zenoh_keyexpr block");
        assert_eq!(zenoh.mode, Some(ZenohMode::Peer));
        assert_eq!(
            zenoh.connect.as_deref(),
            Some(&["tcp/192.168.1.1:7447".to_string()][..])
        );
        assert_eq!(
            zenoh.listen.as_deref(),
            Some(&["tcp/0.0.0.0:7447".to_string()][..])
        );
    }

    #[test]
    fn invalid_zenoh_mode_rejected_at_parse_time() {
        // Typo in mode — must be rejected before any topology validation.
        // serde rejects values outside the lowercase enum variants.
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    transports:
      zenoh_keyexpr:
        mode: pier
    machines:
      brake: { source: brake.scxml }
"#;
        let err = parse_deploy_str(yaml).unwrap_err();
        match err {
            DeployError::Yaml { message: msg, .. } => {
                assert!(msg.to_lowercase().contains("mode"), "msg: {msg}")
            }
            other => panic!("expected Yaml parse error, got {other:?}"),
        }
    }

    #[test]
    fn uppercase_zenoh_mode_rejected() {
        // rename_all = "lowercase" means "Peer" is not accepted.
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    transports:
      zenoh_keyexpr:
        mode: Peer
    machines:
      brake: { source: brake.scxml }
"#;
        assert!(matches!(
            parse_deploy_str(yaml),
            Err(DeployError::Yaml { .. })
        ));
    }

    #[test]
    fn device_without_transports_ok() {
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml }
"#;
        let cfg = parse_deploy_str(yaml).expect("parse");
        assert!(cfg.topology["ecu1"].transports.zenoh_keyexpr.is_none());
    }

    #[test]
    fn device_for_machine_resolves() {
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    platform: linux-x86_64
    machines:
      brake: { source: brake.scxml }
  ecu2:
    platform: qnx-aarch64
    machines:
      motor: { source: motor.scxml }
"#;
        let cfg = parse_deploy_str(yaml).expect("parse");
        assert_eq!(
            cfg.device_for_machine("brake").unwrap().platform.as_deref(),
            Some("linux-x86_64")
        );
        assert_eq!(
            cfg.device_for_machine("motor").unwrap().platform.as_deref(),
            Some("qnx-aarch64")
        );
        assert!(cfg.device_for_machine("unknown").is_none());
    }

    /// A statechart is generated as the machine its parse names where the
    /// deployment declares one by that name, else as the machine whose `source:`
    /// is its file, else under its own name. Red if `machine_key_for` prefers
    /// the source over a declared name, or loses either fallback.
    #[test]
    fn a_document_is_generated_as_the_machine_its_name_or_its_source_names() {
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml }
      motor: { source: motor_someip_multi.scxml }
"#;
        let cfg = parse_deploy_str(yaml).expect("parse");
        assert_eq!(cfg.machine_key_for("brake"), "brake");
        assert_eq!(cfg.machine_key_for("motor_someip_multi"), "motor");
        assert_eq!(cfg.machine_key_for("lone"), "lone");
    }

    // ── deny_unknown_fields ──────────────────────────────────

    #[test]
    fn top_level_unknown_field_rejected() {
        // Typo: `topolgy` instead of `topology`. Must fail at parse time,
        // not silently produce an empty topology.
        let yaml = r#"
version: "1.0"
topolgy:
  ecu1: { machines: { brake: { source: brake.scxml } } }
"#;
        assert!(matches!(
            parse_deploy_str(yaml),
            Err(DeployError::Yaml { .. })
        ));
    }

    #[test]
    fn device_unknown_field_rejected() {
        // Typo: `platfrom` instead of `platform`.
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    platfrom: linux-x86_64
    machines:
      brake: { source: brake.scxml }
"#;
        assert!(matches!(
            parse_deploy_str(yaml),
            Err(DeployError::Yaml { .. })
        ));
    }

    #[test]
    fn machine_unknown_field_rejected() {
        // Typo: `soruce` instead of `source`.
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake: { soruce: brake.scxml }
"#;
        assert!(matches!(
            parse_deploy_str(yaml),
            Err(DeployError::Yaml { .. })
        ));
    }

    #[test]
    fn transports_unknown_transport_name_rejected() {
        // Typo: `zneoh` instead of `zenoh_keyexpr`. Without
        // deny_unknown_fields the entire block would be silently discarded.
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    transports:
      zneoh:
        mode: peer
    machines:
      brake: { source: brake.scxml }
"#;
        assert!(matches!(
            parse_deploy_str(yaml),
            Err(DeployError::Yaml { .. })
        ));
    }

    #[test]
    fn transports_block_key_zenoh_is_an_unknown_name() {
        // The C++ template transport is `zenoh_keyexpr`; the former
        // spelling `zenoh` has no alias, so its device block is refused
        // like any other unknown transport name.
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    transports:
      zenoh:
        mode: peer
    machines:
      brake: { source: brake.scxml }
"#;
        assert!(matches!(
            parse_deploy_str(yaml),
            Err(DeployError::Yaml { .. })
        ));
    }

    #[test]
    fn zenoh_config_unknown_field_rejected() {
        // Typo: `conncet` instead of `connect`.
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    transports:
      zenoh_keyexpr:
        mode: peer
        conncet: ["tcp/host:7447"]
    machines:
      brake: { source: brake.scxml }
"#;
        assert!(matches!(
            parse_deploy_str(yaml),
            Err(DeployError::Yaml { .. })
        ));
    }

    // ── Child sessions (SCE_MESH.md, Child Sessions in Mesh) ──

    /// A deploy with a planner the host starts and the list it invokes,
    /// with `extra` appended under the list's entry and `rest` after the
    /// topology.
    fn with_child(extra: &str, rest: &str) -> String {
        format!(
            r##"
version: "1.0"
topology:
  phone:
    machines:
      planner: {{ source: planner.scxml }}
      alice:
        invoked_by: {{ machine: planner, invoke: list }}
        bindings:
          "#server": {{ transport: zenoh_inbox }}
{extra}
{rest}"##
        )
    }

    #[test]
    fn a_child_session_is_a_machine_entry_with_no_source() {
        let cfg = parse_deploy_str(&with_child("", "")).expect("parse");
        let alice = &cfg.topology["phone"].machines["alice"];
        assert_eq!(alice.source_path(), None);
        assert_eq!(
            alice.invoked_by,
            Some(InvokedBy {
                machine: "planner".into(),
                invoke: "list".into(),
            })
        );
        assert_eq!(cfg.children_of("planner"), vec![("alice", "list")]);
        assert!(cfg.children_of("alice").is_empty());
    }

    #[test]
    fn an_entry_with_neither_source_nor_invoked_by_is_refused() {
        let yaml = r#"
version: "1.0"
topology:
  phone:
    machines:
      planner: {}
"#;
        match parse_deploy_str(yaml) {
            Err(DeployError::ChildEntryShape { machine, fault }) => {
                assert_eq!(machine, "planner");
                assert_eq!(fault, crate::mesh::error::ChildEntryFault::NoOrigin);
            }
            other => panic!("expected ChildEntryShape, got {other:?}"),
        }
    }

    #[test]
    fn an_entry_with_both_source_and_invoked_by_is_refused() {
        let yaml = with_child("        source: alice.scxml", "");
        match parse_deploy_str(&yaml) {
            Err(DeployError::ChildEntryShape { machine, fault }) => {
                assert_eq!(machine, "alice");
                assert_eq!(fault, crate::mesh::error::ChildEntryFault::BothOrigins);
            }
            other => panic!("expected ChildEntryShape, got {other:?}"),
        }
    }

    #[test]
    fn a_child_that_declares_its_parent_process_platform_is_refused() {
        let yaml = with_child("        platform: { class: ap, os: linux }", "");
        match parse_deploy_str(&yaml) {
            Err(DeployError::ChildEntryShape { machine, fault }) => {
                assert_eq!(machine, "alice");
                assert_eq!(
                    fault,
                    crate::mesh::error::ChildEntryFault::ProcessSection("platform")
                );
            }
            other => panic!("expected ChildEntryShape, got {other:?}"),
        }
    }

    #[test]
    fn a_child_whose_parent_is_no_machine_of_its_device_is_refused() {
        let yaml = r#"
version: "1.0"
topology:
  phone:
    machines:
      planner: { source: planner.scxml }
      alice:
        invoked_by: { machine: planer, invoke: list }
  server:
    machines:
      hub: { source: hub.scxml }
      bob:
        invoked_by: { machine: hub, invoke: list }
"#;
        match parse_deploy_str(yaml) {
            Err(DeployError::ChildUnknownParent {
                machine,
                parent,
                chain,
                candidates,
            }) => {
                assert_eq!(machine, "alice");
                assert_eq!(parent, "planer");
                assert!(chain.0.is_empty());
                // The machines of alice's own device, not the server's.
                assert_eq!(candidates, vec!["planner".to_string()]);
            }
            other => panic!("expected ChildUnknownParent, got {other:?}"),
        }
    }

    #[test]
    fn a_child_whose_parent_is_on_another_device_is_refused() {
        let yaml = r#"
version: "1.0"
topology:
  phone:
    machines:
      planner: { source: planner.scxml }
  server:
    machines:
      alice:
        invoked_by: { machine: planner, invoke: list }
"#;
        match parse_deploy_str(yaml) {
            Err(DeployError::ChildUnknownParent {
                machine, parent, ..
            }) => {
                assert_eq!(machine, "alice");
                assert_eq!(parent, "planner");
            }
            other => panic!("expected ChildUnknownParent, got {other:?}"),
        }
    }

    #[test]
    fn children_whose_parents_name_each_other_are_refused() {
        let yaml = r#"
version: "1.0"
topology:
  phone:
    machines:
      alice:
        invoked_by: { machine: bob, invoke: list }
      bob:
        invoked_by: { machine: alice, invoke: list }
"#;
        match parse_deploy_str(yaml) {
            Err(DeployError::ChildUnknownParent {
                machine,
                parent,
                chain,
                ..
            }) => {
                assert_eq!(machine, "alice");
                assert_eq!(parent, "bob");
                assert_eq!(chain.0, vec!["alice", "bob", "alice"]);
            }
            other => panic!("expected ChildUnknownParent, got {other:?}"),
        }
    }

    #[test]
    fn a_grandchild_names_a_child_as_its_parent() {
        let yaml = with_child(
            "      inner:\n        invoked_by: { machine: alice, invoke: nested }",
            "",
        );
        let cfg = parse_deploy_str(&yaml).expect("parse");
        assert_eq!(cfg.children_of("alice"), vec![("inner", "nested")]);
    }

    #[test]
    fn two_entries_for_one_site_are_refused() {
        let yaml = with_child(
            "      bob:\n        invoked_by: { machine: planner, invoke: list }",
            "",
        );
        match parse_deploy_str(&yaml) {
            Err(DeployError::ChildDuplicateSite {
                first,
                second,
                parent,
                invoke,
            }) => {
                assert_eq!((first.as_str(), second.as_str()), ("alice", "bob"));
                assert_eq!((parent.as_str(), invoke.as_str()), ("planner", "list"));
            }
            other => panic!("expected ChildDuplicateSite, got {other:?}"),
        }
    }

    #[test]
    fn a_child_of_a_server_pool_is_refused() {
        let yaml = r#"
version: "1.0"
topology:
  server:
    machines:
      hub:
        source: hub.scxml
        server: { transport: someip, service: hub, instances: [1, 2] }
      list:
        invoked_by: { machine: hub, invoke: list }
"#;
        match parse_deploy_str(yaml) {
            Err(DeployError::ChildPooledParent { machine, parent }) => {
                assert_eq!(machine, "list");
                assert_eq!(parent, "hub");
            }
            other => panic!("expected ChildPooledParent, got {other:?}"),
        }
    }

    /// A keyed pool runs many sessions under its one name, as a server pool
    /// does, so a child of it is refused the same way.
    #[test]
    fn a_child_of_a_keyed_pool_is_refused() {
        let yaml = r#"
version: "1.0"
topology:
  server:
    machines:
      hub:
        source: hub.scxml
        sessions: { key_from: client, idle_ms: 1000 }
      list:
        invoked_by: { machine: hub, invoke: list }
"#;
        match parse_deploy_str(yaml) {
            Err(DeployError::ChildPooledParent { machine, parent }) => {
                assert_eq!(machine, "list");
                assert_eq!(parent, "hub");
            }
            other => panic!("expected ChildPooledParent, got {other:?}"),
        }
    }

    /// A child is a session of its parent's tree, so `sessions:` is its
    /// parent's to declare.
    #[test]
    fn a_child_entry_declares_no_sessions() {
        let yaml = r#"
version: "1.0"
topology:
  phone:
    machines:
      planner: { source: planner.scxml }
      alice:
        invoked_by: { machine: planner, invoke: list }
        sessions: { key_from: client, idle_ms: 1000 }
"#;
        match parse_deploy_str(yaml) {
            Err(DeployError::ChildEntryShape { machine, fault }) => {
                assert_eq!(machine, "alice");
                assert_eq!(
                    fault,
                    crate::mesh::error::ChildEntryFault::ProcessSection("sessions")
                );
            }
            other => panic!("expected ChildEntryShape, got {other:?}"),
        }
    }

    /// The machine `rooms` served as a keyed pool by `sessions`, bound to
    /// `#client` over `wss` with `binding` added to the binding's keys, and
    /// `lines` added to its entry.
    fn keyed(sessions: &str, binding: &str, lines: &str) -> String {
        format!(
            r##"
version: "1.0"
topology:
  cloud:
    machines:
      rooms:
        source: rooms.scxml
        sessions: {sessions}
        bindings:
          "#client": {{ transport: wss{binding} }}
{lines}"##
        )
    }

    #[test]
    fn a_keyed_pool_names_where_its_key_is_read() {
        let cfg = parse_deploy_str(&keyed("{ key_from: data.room, idle_ms: 60000 }", "", ""))
            .expect("parse");
        let sessions = cfg.topology["cloud"].machines["rooms"]
            .sessions
            .clone()
            .expect("declared");
        assert_eq!(
            sessions.key_source(),
            Ok(SessionKeySource::Field("room".to_string()))
        );
        assert_eq!(sessions.idle_ms, 60_000);
        // docs/adr/0109, D1: the bounds on what a pool holds in memory have
        // their defaults when the section sets none, and are read when it does.
        assert_eq!(sessions.max_live, DEFAULT_SESSIONS_MAX_LIVE);
        assert_eq!(sessions.max_inbox, DEFAULT_SESSIONS_MAX_INBOX);
        assert_eq!(
            (DEFAULT_SESSIONS_MAX_LIVE, DEFAULT_SESSIONS_MAX_INBOX),
            (100_000, 64)
        );
        // docs/adr/0109, D15: a commit waits for nothing unless the section says so.
        assert_eq!(sessions.commit_delay_us, 0);
        let cfg = parse_deploy_str(&keyed(
            "{ key_from: client, idle_ms: 1, max_live: 3, max_inbox: 2, commit_delay_us: 100000 }",
            "",
            "",
        ))
        .expect("parse");
        let sessions = cfg.topology["cloud"].machines["rooms"]
            .sessions
            .clone()
            .expect("declared");
        assert_eq!((sessions.max_live, sessions.max_inbox), (3, 2));
        assert_eq!(sessions.commit_delay_us, MAX_COMMIT_DELAY_US);

        let cfg =
            parse_deploy_str(&keyed("{ key_from: client, idle_ms: 0 }", "", "")).expect("parse");
        let sessions = cfg.topology["cloud"].machines["rooms"]
            .sessions
            .clone()
            .expect("declared");
        assert_eq!(sessions.key_source(), Ok(SessionKeySource::Client));

        // docs/adr/0114, D4: `none` reads no key, and the pool keeps one session.
        let cfg =
            parse_deploy_str(&keyed("{ key_from: none, idle_ms: 1000 }", "", "")).expect("parse");
        let sessions = cfg.topology["cloud"].machines["rooms"]
            .sessions
            .clone()
            .expect("declared");
        assert_eq!(sessions.key_source(), Ok(SessionKeySource::One));
        assert_eq!(sessions.tables, None);
    }

    /// docs/adr/0249, D1: `tables: rows` is the one word the key takes, and a session is kept whole
    /// where it is not written. Red if another word is read as a wish the build does not grant.
    #[test]
    fn a_keyed_pool_says_that_its_tables_are_kept_by_their_rows() {
        let by = |tables: &str| {
            parse_deploy_str(&keyed(
                &format!("{{ key_from: none, idle_ms: 1000, tables: {tables} }}"),
                "",
                "",
            ))
        };
        let cfg = by("rows").expect("parse");
        assert_eq!(
            cfg.topology["cloud"].machines["rooms"]
                .sessions
                .as_ref()
                .expect("declared")
                .tables,
            Some(SessionTables::Rows)
        );
        for other in ["whole", "[people]", "true"] {
            let refused = match by(other) {
                Err(refused @ DeployError::Yaml { .. }) => refused.to_string(),
                answer => panic!("`tables: {other}`: expected a refusal, got {answer:?}"),
            };
            assert!(refused.contains("tables"), "{refused}");
        }
        let refused = by("whole").expect_err("no such word").to_string();
        assert!(refused.contains("`rows`"), "{refused}");
    }

    /// A `sessions:` section is refused when its key source or idle time is
    /// not one a pool reads, and when it sits beside a `server:` block, an
    /// ordered binding or a causal one; a key it does not know is refused by
    /// its schema.
    #[test]
    fn a_keyed_pool_that_cannot_be_served_is_refused() {
        let client = "{ key_from: client, idle_ms: 1 }";
        for (sessions, binding, lines, said) in [
            (
                "{ key_from: room, idle_ms: 1 }",
                "",
                "",
                "none of `client`, `none`",
            ),
            (
                "{ key_from: data., idle_ms: 1 }",
                "",
                "",
                "none of `client`, `none`",
            ),
            (
                "{ key_from: data.1x, idle_ms: 1 }",
                "",
                "",
                "none of `client`, `none`",
            ),
            (
                "{ key_from: data.a.b, idle_ms: 1 }",
                "",
                "",
                "none of `client`, `none`",
            ),
            (
                "{ key_from: client, idle_ms: 9223372036854775808 }",
                "",
                "",
                "exceeds",
            ),
            (
                "{ key_from: client, idle_ms: 1, max_live: 0 }",
                "",
                "",
                "`max_live` is 0",
            ),
            (
                "{ key_from: client, idle_ms: 1, max_inbox: 0 }",
                "",
                "",
                "`max_inbox` is 0",
            ),
            (
                "{ key_from: client, idle_ms: 1, commit_delay_us: 100001 }",
                "",
                "",
                "`commit_delay_us` (100001) exceeds 100000",
            ),
            (
                client,
                "",
                "        server: { transport: zenoh_keyexpr, key: \"rooms\" }\n",
                "`server:` block",
            ),
            (client, ", ordering: required", "", "`ordering: required`"),
            (
                client,
                ", delivery: causal, group: { name: people, view: [cloud/rooms, phone/client] }",
                "",
                "`delivery: causal`",
            ),
            (
                client,
                ", receipt: durable",
                "",
                "a keyed pool keeps only on an `https` binding it accepts",
            ),
        ] {
            match parse_deploy_str(&keyed(sessions, binding, lines)) {
                Err(DeployError::InvalidSessions { machine, reason }) => {
                    assert_eq!(machine, "rooms");
                    assert!(reason.contains(said), "{sessions} {binding}: {reason}");
                }
                other => {
                    panic!("{sessions} {binding} {lines}: expected InvalidSessions, got {other:?}")
                }
            }
        }
        assert!(matches!(
            parse_deploy_str(&keyed(
                "{ key_from: client, idle_ms: 1, ttl_ms: 3 }",
                "",
                ""
            )),
            Err(DeployError::Yaml { .. })
        ));
    }

    /// A deployment of two keyed pools of one device, each binding the other over the store
    /// (docs/adr/0182, D1). `rooms` and `guest` are the lines of the two machines' bindings,
    /// `edge` the machines of a second device.
    fn stored(rooms: &str, guest: &str, guest_sessions: bool, edge: &str) -> String {
        let sessions = if guest_sessions {
            "\n        sessions: { key_from: data.room, idle_ms: 60000 }"
        } else {
            ""
        };
        format!(
            r##"
version: "1.0"
topology:
  cloud:
    machines:
      rooms:
        source: rooms.scxml
        sessions: {{ key_from: data.room, idle_ms: 60000 }}
        bindings:
{rooms}
      guest:
        source: guest.scxml{sessions}
        bindings:
{guest}
{edge}"##
        )
    }

    const ROOMS_TO_GUEST: &str = "          \"#guest\": { transport: store, window: 8 }";
    const GUEST_TO_ROOMS: &str = "          \"#rooms\": { transport: store }";

    /// docs/adr/0182, D1: two keyed pools of one device that bind each other over the store
    /// parse, the window kept among the binding's keys and no receipt written. Red if
    /// `validate_store_bindings` refuses the deployment it exists to keep.
    #[test]
    fn two_keyed_pools_of_one_device_bind_each_other_over_the_store() {
        let cfg = parse_deploy_str(&stored(ROOMS_TO_GUEST, GUEST_TO_ROOMS, true, ""))
            .expect("a store binding both ends declare");
        let rooms = &cfg.topology["cloud"].machines["rooms"];
        let binding = rooms.bindings.values().next().expect("the binding");
        assert_eq!(binding.transport, "store");
        assert_eq!(
            binding.extra.get("window").and_then(|v| v.as_u64()),
            Some(8)
        );
        assert_eq!(binding.receipt, None);
        assert_eq!(binding.receipt(), ReceiptMode::Transport);
    }

    /// docs/adr/0182, D1: a store binding is refused, by the key it stands on when it stands on
    /// one, where it writes a key it does not read, where an end is no keyed pool, where its
    /// target is no machine or one of another device, and where the other end does not bind it
    /// back over the store. Red if any check of `validate_store_bindings` is removed: the
    /// deployment it refuses parses, or is refused by a later check with another error.
    #[test]
    fn a_store_binding_that_cannot_join_its_two_machines_is_refused() {
        let edge = "  edge:\n    machines:\n      guest:\n        source: guest.scxml\n        \
                    sessions: { key_from: data.room, idle_ms: 60000 }\n        bindings:\n          \
                    \"#rooms\": { transport: store }\n";
        let unbound = "          \"#elsewhere\": { transport: wss }";
        let cases: [(String, &str, &str, Option<&str>, &str); 7] = [
            (
                stored(
                    "          \"#guest\": { transport: store, receipt: durable }",
                    GUEST_TO_ROOMS,
                    true,
                    "",
                ),
                "rooms",
                "#guest",
                Some("receipt"),
                "`receipt:` is not read on a store binding",
            ),
            (
                stored(ROOMS_TO_GUEST, GUEST_TO_ROOMS, false, ""),
                "guest",
                "#rooms",
                None,
                "machine 'guest' is no keyed pool",
            ),
            (
                stored(
                    &format!("{ROOMS_TO_GUEST}\n          \"#nobody\": {{ transport: store }}"),
                    GUEST_TO_ROOMS,
                    true,
                    "",
                ),
                "rooms",
                "#nobody",
                None,
                "it names 'nobody', no machine of the deployment",
            ),
            (
                stored(ROOMS_TO_GUEST, unbound, true, ""),
                "rooms",
                "#guest",
                None,
                "machine 'guest' declares no binding to '#rooms'",
            ),
            (
                stored(
                    ROOMS_TO_GUEST,
                    "          \"#rooms\": { transport: wss }",
                    true,
                    "",
                ),
                "rooms",
                "#guest",
                None,
                "machine 'guest' binds '#rooms' over transport 'wss'",
            ),
            (
                stored(
                    "          \"#elsewhere\": { transport: wss }",
                    "          \"#rooms\": { transport: store, retry: { max_retries: 2 } }",
                    true,
                    "",
                ),
                "guest",
                "#rooms",
                Some("retry"),
                "`retry:` is not read on a store binding",
            ),
            (
                format!(
                    "{}{edge}",
                    stored(
                        "          \"#client\": { transport: wss }",
                        unbound,
                        true,
                        ""
                    )
                    .replace("      guest:\n", "      host:\n")
                    .replace("guest.scxml", "host.scxml")
                ),
                "guest",
                "#rooms",
                None,
                "machine 'rooms' runs on device 'cloud' and this one on device 'edge'",
            ),
        ];
        for (yaml, want_machine, want_target, want_key, said) in cases {
            match parse_deploy_str(&yaml) {
                Err(DeployError::InvalidStoreBinding {
                    machine,
                    target,
                    key,
                    reason,
                }) => {
                    assert_eq!(
                        (machine.as_str(), target.as_str(), key),
                        (want_machine, want_target, want_key),
                        "{said}"
                    );
                    assert!(reason.contains(said), "{said}: {reason}");
                }
                other => panic!("{said}: expected InvalidStoreBinding, got {other:?}"),
            }
        }
    }

    /// docs/adr/0182, D5: `deadline_ms:` on a binding that carries one-way sends bounds no request,
    /// so it is refused over the store and over the route of a causal group alike, at the key, with
    /// the setting that makes the binding one-way and the repair; on a binding that holds a request
    /// it is read. Red if `validate_one_way_deadlines` is not called (the first two parse), if
    /// `BindingConfig::one_way` leaves one of the two out (that one parses), or if it names every
    /// binding (the last is refused).
    #[test]
    fn a_deadline_on_a_binding_that_carries_one_way_sends_is_refused() {
        let deadline = "            deadline_ms: 100\n";
        let over_the_store = stored(
            "          \"#guest\":\n            transport: store\n            deadline_ms: 100",
            GUEST_TO_ROOMS,
            true,
            "",
        );
        let over_a_group = causal_deploy(deadline, "");
        for (yaml, want_machine, want_target, one_way, setting, repair) in [
            (
                &over_the_store,
                "rooms",
                "#guest",
                OneWayBinding::Store,
                "(transport: store)",
                "Remove `deadline_ms:` from it, or bind '#guest' over a transport that carries a \
                 request.",
            ),
            (
                &over_a_group,
                "phone_list",
                "#people",
                OneWayBinding::CausalGroup,
                "(delivery: causal)",
                "Remove `deadline_ms:` from it, or bind '#people' without `delivery: causal`, as \
                 the one machine that answers.",
            ),
        ] {
            let err = parse_deploy_str(yaml).expect_err("the key bounds no request");
            let DeployError::DeadlineOnOneWayBinding {
                machine,
                target,
                binding,
            } = &err
            else {
                panic!("{setting}: expected DeadlineOnOneWayBinding, got {err:?}");
            };
            assert_eq!(
                (machine.as_str(), target.as_str(), *binding),
                (want_machine, want_target, one_way)
            );
            let said = err.to_string();
            assert!(said.contains("declares `deadline_ms:`"), "{said}");
            assert!(said.contains(setting), "{said}");
            assert!(said.contains("holds none: "), "{said}");
            assert!(said.ends_with(repair), "{said}");
            let row = yaml
                .lines()
                .position(|line| line.trim_start().starts_with("deadline_ms:"))
                .expect("the row of the key");
            assert_eq!(
                err.mark_in(yaml).map(|mark| mark.line as usize),
                Some(row + 1),
                "{setting}: the refusal stands at the key"
            );
        }

        let plain = "          \"#cloud\":\n            transport: wss\n            \
                     url: wss://cloud.example\n";
        let cfg = parse_deploy_str(&causal_deploy(&format!("{plain}{deadline}"), ""))
            .expect("a deadline on a binding that holds a request");
        let phone = &cfg.topology["phone"].machines["phone_list"];
        assert_eq!(
            phone.bindings[&TargetId::new("#cloud").unwrap()].deadline_ms,
            Some(100)
        );
    }

    /// docs/adr/0116, D5: `sessions.position_from` names the field of a request's data that
    /// carries a position of the journals the pool follows; absent, it names none. It is refused
    /// when it is no `data.<field>`, when it names the key's field, and on a machine that follows
    /// no journal, whose reader would never pass a position.
    #[test]
    fn a_followers_position_field_is_read_and_refused_where_it_cannot_be_kept() {
        let follower = |sessions: &str| {
            format!(
                r#"
version: "1.0"
topology:
  cloud:
    machines:
      rooms:
        source: rooms.scxml
        sessions: {{ key_from: data.room, idle_ms: 1000 }}
        journal: true
      view:
        source: view.scxml
        sessions: {sessions}
        follows: [rooms]
"#
            )
        };
        let position_of = |sessions: &str| {
            parse_deploy_str(&follower(sessions))
                .expect("parse")
                .topology["cloud"]
                .machines["view"]
                .sessions
                .clone()
                .expect("declared")
                .position_field()
        };
        assert_eq!(
            position_of("{ key_from: data.room, idle_ms: 1000, position_from: data.after }"),
            Ok(Some("after".to_string()))
        );
        assert_eq!(
            position_of("{ key_from: data.room, idle_ms: 1000 }"),
            Ok(None)
        );
        for (yaml, said) in [
            (
                follower("{ key_from: data.room, idle_ms: 1000, position_from: after }"),
                "which is not `data.<field>`",
            ),
            (
                follower("{ key_from: data.room, idle_ms: 1000, position_from: data.room }"),
                "which `key_from` names too",
            ),
            (
                keyed(
                    "{ key_from: data.room, idle_ms: 1000, position_from: data.after }",
                    "",
                    "",
                ),
                "the machine follows none",
            ),
        ] {
            match parse_deploy_str(&yaml) {
                Err(DeployError::InvalidSessions { reason, .. }) => {
                    assert!(reason.contains(said), "{said}: {reason}");
                }
                other => panic!("expected InvalidSessions for `{said}`, got {other:?}"),
            }
        }
    }

    /// A server `rooms` and its client `phone` joined over `https`, each with
    /// `extra` lines in its machine entry (indented as its keys are) and
    /// `binding` after its binding's keys.
    fn joined(
        rooms_extra: &str,
        rooms_binding: &str,
        phone_extra: &str,
        phone_binding: &str,
    ) -> String {
        format!(
            r##"
version: "1.0"
topology:
  cloud:
    machines:
      rooms:
        source: rooms.scxml
{rooms_extra}        bindings:
          "#phone": {{ transport: https, listen: "127.0.0.1:9443", authenticator: install{rooms_binding} }}
  handset:
    machines:
      phone:
        source: phone.scxml
{phone_extra}        bindings:
          "#rooms": {{ transport: https, url: "https://rooms.example", authenticator: install{phone_binding} }}
"##
        )
    }

    /// docs/adr/0109, D10 (SCE_MESH.md section 10.11): `persistence:` and
    /// `receipt:` are read, on the machine and on the binding, with their
    /// defaults: a binding is `transport` unless it says `durable`, and a
    /// machine's `receipt:` block is read when it is given.
    #[test]
    fn persistence_and_receipt_are_read_with_their_defaults() {
        let cfg = parse_deploy_str(&joined(
            "        persistence: checkpoint\n        receipt: { window: 8, retry_ms: 500 }\n",
            ", receipt: durable",
            "        persistence: checkpoint\n",
            ", receipt: durable",
        ))
        .expect("a durable pair of checkpointed machines");
        let rooms = &cfg.topology["cloud"].machines["rooms"];
        assert_eq!(rooms.persistence, Some(Persistence::Checkpoint));
        assert_eq!(
            rooms.receipt,
            Some(ReceiptConfig {
                window: 8,
                retry_ms: 500
            })
        );
        let durable = rooms.bindings.values().next().expect("the binding");
        assert_eq!(durable.receipt(), ReceiptMode::Durable);

        let plain = parse_deploy_str(&joined("", "", "", "")).expect("a pair with no receipt");
        let phone = &plain.topology["handset"].machines["phone"];
        assert_eq!(phone.persistence, None);
        assert_eq!(phone.receipt, None);
        assert_eq!(
            phone
                .bindings
                .values()
                .next()
                .expect("the binding")
                .receipt(),
            ReceiptMode::Transport
        );
        assert!(
            matches!(
                parse_deploy_str(&joined("", ", receipt: maybe", "", "")),
                Err(DeployError::Yaml { .. })
            ),
            "a receipt that is neither `transport` nor `durable`"
        );
    }

    /// docs/adr/0109, D10: a durable binding needs both machines it joins
    /// checkpointed, a keyed pool counting as checkpointed; the end that is
    /// not is named (`mesh/deploy-receipt-without-persistence`).
    #[test]
    fn a_durable_binding_between_machines_not_both_checkpointed_is_refused() {
        let pool = "        sessions: { key_from: client, idle_ms: 1000 }\n";
        let checkpoint = "        persistence: checkpoint\n";
        assert!(
            parse_deploy_str(&joined(pool, ", receipt: durable", checkpoint, "")).is_ok(),
            "a keyed pool is checkpointed"
        );
        for (rooms_extra, rooms_binding, phone_extra, phone_binding, machine, missing) in [
            ("", ", receipt: durable", checkpoint, "", "rooms", "rooms"),
            (pool, ", receipt: durable", "", "", "rooms", "phone"),
            (checkpoint, "", "", ", receipt: durable", "phone", "phone"),
        ] {
            match parse_deploy_str(&joined(
                rooms_extra,
                rooms_binding,
                phone_extra,
                phone_binding,
            )) {
                Err(DeployError::ReceiptWithoutPersistence {
                    machine: refused,
                    target,
                    missing: lacking,
                }) => {
                    assert_eq!(refused, machine);
                    assert_eq!(
                        target,
                        if machine == "rooms" {
                            "#phone"
                        } else {
                            "#rooms"
                        }
                    );
                    assert_eq!(lacking, missing);
                }
                other => panic!(
                    "{rooms_extra}{rooms_binding}{phone_extra}{phone_binding}: expected \
                     ReceiptWithoutPersistence, got {other:?}"
                ),
            }
        }
    }

    /// docs/adr/0109, D10 (SCE_MESH.md sections 10.11 and 14.4): a keyed pool keeps durable
    /// receipt only on an `https` binding it accepts, where the store numbers each client's
    /// outbox whatever session wrote to it and the server acknowledges by the exchange. A durable
    /// binding the pool dials, whichever of its two machines declares it, is refused naming the
    /// pool (`mesh/deploy-invalid-sessions`): each session would number its own stream under the
    /// machine's one name, and the other end drop one session's envelopes as repeats of another's.
    /// Red if the refusal is lost, or if it refuses the side the pool accepts.
    #[test]
    fn a_keyed_pool_keeps_durable_receipt_only_on_an_https_binding_it_accepts() {
        let pool = "        sessions: { key_from: client, idle_ms: 1000 }\n";
        let checkpoint = "        persistence: checkpoint\n";
        for (rooms_binding, phone_binding) in [
            (", receipt: durable", ""),
            ("", ", receipt: durable"),
            (", receipt: durable", ", receipt: durable"),
        ] {
            assert!(
                parse_deploy_str(&joined(pool, rooms_binding, checkpoint, phone_binding)).is_ok(),
                "the pool `rooms` accepts the link: {rooms_binding} / {phone_binding}"
            );
        }
        for (rooms_binding, phone_binding, named) in [
            (
                "",
                ", receipt: durable",
                "binding '#rooms' of machine 'phone'",
            ),
            (
                ", receipt: durable",
                "",
                "binding '#phone' of machine 'rooms'",
            ),
        ] {
            match parse_deploy_str(&joined(checkpoint, rooms_binding, pool, phone_binding)) {
                Err(DeployError::InvalidSessions { machine, reason }) => {
                    assert_eq!(machine, "phone", "the pool, which dials, is named");
                    assert!(reason.contains(named), "{reason}");
                    assert!(reason.contains("on transport 'https'"), "{reason}");
                }
                other => panic!(
                    "{rooms_binding} / {phone_binding}: expected InvalidSessions, got {other:?}"
                ),
            }
        }
    }

    /// docs/adr/0109, D10: a machine's `receipt:` block with a field of 0, or
    /// on a machine with no durable binding, is refused
    /// (`mesh/deploy-invalid-receipt`).
    #[test]
    fn a_receipt_block_that_cannot_be_kept_is_refused() {
        let checkpoint = "        persistence: checkpoint\n";
        for (block, durable, said) in [
            (
                "{ window: 0, retry_ms: 1000 }",
                ", receipt: durable",
                "`window` is 0",
            ),
            (
                "{ window: 4, retry_ms: 0 }",
                ", receipt: durable",
                "`retry_ms` is 0",
            ),
            (
                "{ window: 4, retry_ms: 1000 }",
                "",
                "no binding of the machine",
            ),
        ] {
            let rooms = format!("{checkpoint}        receipt: {block}\n");
            match parse_deploy_str(&joined(&rooms, durable, checkpoint, "")) {
                Err(DeployError::InvalidReceipt { machine, reason }) => {
                    assert_eq!(machine, "rooms");
                    assert!(reason.contains(said), "{block}: {reason}");
                }
                other => panic!("{block}: expected InvalidReceipt, got {other:?}"),
            }
        }
        assert!(
            matches!(
                parse_deploy_str(&joined(
                    "        receipt: { window: 4 }\n",
                    ", receipt: durable",
                    checkpoint,
                    ""
                )),
                Err(DeployError::Yaml { .. })
            ),
            "both fields are required"
        );
    }

    /// docs/adr/0113, D1: a machine is open by the one value of `instances:`,
    /// and every other machine is one. Red if the key is not read, or another
    /// value is taken for it.
    #[test]
    fn an_open_machine_is_declared_by_its_one_value() {
        let open = "        instances: open\n        members: { lease_ms: 60000, provisional_ms: 1000, max_instances: 4 }\n";
        let cfg = parse_deploy_str(&joined("", "", open, "")).expect("an open client of a server");
        assert!(cfg.topology["handset"].machines["phone"].is_open());
        assert!(cfg.is_open_machine("phone"));
        assert!(!cfg.is_open_machine("rooms"));
        assert!(!cfg.is_open_machine("elsewhere"), "no machine of it");
        assert_eq!(cfg.first_open_machine(), Some("phone"));

        let closed = parse_deploy_str(&joined("", "", "", "")).expect("a closed pair");
        assert!(!closed.is_open_machine("phone"));
        assert_eq!(closed.first_open_machine(), None);

        for value in ["closed", "many", "3", "[open]"] {
            let written = format!("        instances: {value}\n");
            assert!(
                matches!(
                    parse_deploy_str(&joined("", "", &written, "")),
                    Err(DeployError::Yaml { .. })
                ),
                "`instances: {value}`"
            );
        }
    }

    /// docs/adr/0113, D4 and D6: an open machine's terms of membership are
    /// read as written, none defaulted, and handed out by its name. Red if the
    /// section is not read or not handed out.
    #[test]
    fn an_open_machines_members_are_read_and_handed_out_by_its_name() {
        let cfg = parse_deploy_str(&open_phone(
            "        members: { lease_ms: 60000, provisional_ms: 1000, max_instances: 4 }\n",
        ))
        .expect("an open machine with its terms");
        let terms = MembersConfig {
            lease_ms: 60_000,
            provisional_ms: 1_000,
            max_instances: 4,
            max_subscriptions: None,
            person: None,
        };
        assert_eq!(
            cfg.topology["handset"].machines["phone"].members,
            Some(terms)
        );
        assert_eq!(
            cfg.open_members().into_iter().collect::<Vec<_>>(),
            vec![("phone".to_string(), terms)]
        );
        let closed = parse_deploy_str(&joined("", "", "", "")).expect("a closed pair");
        assert!(closed.open_members().is_empty());
    }

    /// docs/adr/0113, D4: an open machine without its terms is refused at its
    /// `instances:` key, since none of the three has a default. Red if a
    /// default is taken.
    #[test]
    fn an_open_machine_without_its_members_is_refused() {
        let reason = open_refusal(&open_phone(""));
        assert!(reason.contains("declares no `members:"), "{reason}");
    }

    /// docs/adr/0113, D4 and D6: terms that cannot be kept are refused as
    /// `mesh/deploy-invalid-members`, at the `members:` key: a field below 1,
    /// a provisional lease longer than the lease, and the section on a machine
    /// that runs once. Red if any of them is taken.
    #[test]
    fn members_that_cannot_be_kept_are_refused() {
        let refusal = |yaml: &str| match parse_deploy_str(yaml) {
            Err(DeployError::InvalidMembers {
                machine,
                field,
                reason,
            }) => {
                assert_eq!(machine, "phone");
                (field, reason)
            }
            other => panic!("{yaml}: expected InvalidMembers, got {other:?}"),
        };
        for (members, at, said) in [
            (
                "lease_ms: 0, provisional_ms: 0, max_instances: 4",
                "lease_ms",
                "`lease_ms` is 0",
            ),
            (
                "lease_ms: 9, provisional_ms: 0, max_instances: 4",
                "provisional_ms",
                "`provisional_ms` is 0",
            ),
            (
                "lease_ms: 9, provisional_ms: 1, max_instances: 0",
                "max_instances",
                "`max_instances` is 0",
            ),
            (
                "lease_ms: 9, provisional_ms: 1, max_instances: 4, max_subscriptions: 0",
                "max_subscriptions",
                "`max_subscriptions` is 0",
            ),
            (
                "lease_ms: 9, provisional_ms: 1, max_instances: 4, \
                 person: { login_ms: 0, proof: accepted }",
                "person",
                "`login_ms` is 0",
            ),
            (
                "lease_ms: 60000, provisional_ms: 90000, max_instances: 4",
                "provisional_ms",
                "`provisional_ms` (90000) is longer than `lease_ms` (60000)",
            ),
        ] {
            let (field, reason) =
                refusal(&open_phone(&format!("        members: {{ {members} }}\n")));
            assert_eq!(field, Some(at), "{members}");
            assert!(reason.contains(said), "{members}: {reason}");
        }
        // A field at fault is where the refusal stands.
        let block = open_phone(
            "        members:\n          lease_ms: 9\n          provisional_ms: 1\n          \
             max_instances: 0\n",
        );
        let refused = parse_deploy_str(&block).expect_err("refused");
        let mark = refused.mark_in(&block).expect("a key of the deployment");
        let line = block
            .lines()
            .position(|line| line.trim_start().starts_with("max_instances:"))
            .expect("written");
        assert_eq!(usize::try_from(mark.line).expect("a line"), line + 1);
        let once = joined(
            "",
            "",
            "        members: { lease_ms: 9, provisional_ms: 1, max_instances: 4 }\n",
            "",
        );
        let (field, reason) = refusal(&once);
        assert_eq!(field, None, "the section itself is at fault");
        assert!(reason.contains("runs once"), "{reason}");
        let refused = parse_deploy_str(&once).expect_err("refused");
        let mark = refused.mark_in(&once).expect("a key of the deployment");
        let line = once
            .lines()
            .position(|line| line.trim_start().starts_with("members:"))
            .expect("written");
        assert_eq!(usize::try_from(mark.line).expect("a line"), line + 1);
    }

    /// The reason `yaml` is refused for what its open machine `phone` cannot
    /// stand beside ([`DeployError::InvalidInstances`]).
    fn open_refusal(yaml: &str) -> String {
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidInstances { machine, reason }) => {
                assert_eq!(machine, "phone");
                reason
            }
            other => panic!("{yaml}: expected InvalidInstances, got {other:?}"),
        }
    }

    /// [`joined`] whose `phone` is open, with `lines` beside it.
    fn open_phone(lines: &str) -> String {
        joined("", "", &format!("        instances: open\n{lines}"), "")
    }

    /// docs/adr/0117, D4: a server holds a request of an instance under the
    /// `key` authenticator to a freshness step, which has no default: its
    /// binding of an open machine names `fresh_ms`, and is refused without
    /// it. Red if `validate_instances` takes the binding without one.
    #[test]
    fn an_open_machines_key_binding_names_its_freshness_step() {
        let deployment = |fresh: &str| {
            format!(
                r##"
version: "1.0"
topology:
  cloud:
    machines:
      rooms:
        source: rooms.scxml
        bindings:
          "#phone": {{ transport: https, listen: "127.0.0.1:9443", authenticator: key{fresh} }}
  handset:
    machines:
      phone:
        source: phone.scxml
        instances: open
        members: {{ lease_ms: 60000, provisional_ms: 1000, max_instances: 4 }}
        bindings:
          "#rooms": {{ transport: https, url: "https://rooms.example", authenticator: key }}
"##
            )
        };
        let reason = open_refusal(&deployment(""));
        assert!(reason.contains("`fresh_ms:`"), "{reason}");
        assert!(
            reason.contains("binding '#phone' of machine 'rooms'"),
            "{reason}"
        );
        let cfg =
            parse_deploy_str(&deployment(", fresh_ms: 60000")).expect("the binding names its step");
        assert!(cfg.is_open_machine("phone"));
    }

    /// docs/adr/0113, D7: a pool of open machines is several masters of one key.
    #[test]
    fn an_open_machine_is_no_keyed_pool() {
        let reason = open_refusal(&open_phone(
            "        sessions: { key_from: client, idle_ms: 1000 }\n",
        ));
        assert!(reason.contains("`sessions:`"), "{reason}");
    }

    /// docs/adr/0113, D7: a `server:` block's instances are the ones it lists.
    #[test]
    fn an_open_machine_has_no_server_block() {
        let reason = open_refusal(&open_phone(
            "        server: { transport: zenoh_keyexpr, key: \"phone\" }\n",
        ));
        assert!(reason.contains("`server:`"), "{reason}");
    }

    /// docs/adr/0113, D7: a child session is one endpoint under one name.
    #[test]
    fn an_open_machine_is_no_child_session() {
        let reason = open_refusal(
            r#"
version: "1.0"
topology:
  handset:
    machines:
      planner: { source: planner.scxml }
      phone:
        invoked_by: { machine: planner, invoke: list }
        instances: open
"#,
        );
        assert!(reason.contains("`invoked_by:`"), "{reason}");
    }

    /// A child of an open machine would be many under its one name, with no
    /// instance on what it sends. Red if only the open machine's own entry is
    /// read.
    #[test]
    fn an_open_machine_has_no_child_session() {
        let reason = open_refusal(
            r#"
version: "1.0"
topology:
  handset:
    machines:
      phone: { source: phone.scxml, instances: open }
      list:
        invoked_by: { machine: phone, invoke: list }
"#,
        );
        assert!(
            reason.contains("machine 'list' is a child session"),
            "{reason}"
        );
    }

    /// docs/adr/0113, D7: a partition splits one copy of a machine, whether it
    /// lists the machine or holds a unit of it.
    #[test]
    fn a_partition_places_no_open_machine() {
        for partition in [
            "machines: [phone]\n    contains:\n      invokes:\n        - { machine: phone, invoke: list }\n",
            "machines: [rooms]\n    contains:\n      invokes:\n        - { machine: phone, invoke: list }\n",
            "machines: [rooms]\n    contains:\n      parallel_regions:\n        - { machine: phone, region: left }\n",
        ] {
            let yaml = format!(
                "{}partitions:\n  worker:\n    {partition}",
                open_phone("")
            );
            let reason = open_refusal(&yaml);
            assert!(reason.contains("partition 'worker'"), "{reason}");
        }
    }

    /// docs/adr/0113, D7: a causal binding's identity is the replica's,
    /// whichever side of the link declares it.
    #[test]
    fn an_open_machine_has_no_causal_binding() {
        let open = "        instances: open\n";
        let causal =
            ", delivery: causal, group: { name: people, view: [cloud/rooms, handset/phone] }";
        for yaml in [joined("", causal, open, ""), joined("", "", open, causal)] {
            let reason = open_refusal(&yaml);
            assert!(reason.contains("`delivery: causal`"), "{reason}");
        }
    }

    /// docs/adr/0113, D7: a binding of an open machine, or to one, is on a
    /// transport that serves it, and the refusal names the binding, the
    /// transport and the ones that do. Red if one side of the link is not
    /// read, or a transport is named here and not asked of the registry.
    #[test]
    fn an_open_machine_is_bound_only_over_a_transport_that_serves_it() {
        for transport in crate::mesh::transport::known_names() {
            let served = crate::mesh::transport::lookup(transport)
                .expect("known")
                .serves_open_instances;
            if served {
                continue;
            }
            let own = format!(
                r##"
version: "1.0"
topology:
  handset:
    machines:
      phone:
        source: phone.scxml
        instances: open
        bindings:
          "#rooms": {{ transport: {transport} }}
      rooms: {{ source: rooms.scxml }}
"##
            );
            let to_it = format!(
                r##"
version: "1.0"
topology:
  handset:
    machines:
      phone: {{ source: phone.scxml, instances: open }}
      rooms:
        source: rooms.scxml
        bindings:
          "#phone": {{ transport: {transport} }}
"##
            );
            for (yaml, binding) in [
                (own, "binding '#rooms' of machine 'phone'"),
                (to_it, "binding '#phone' of machine 'rooms'"),
            ] {
                let reason = open_refusal(&yaml);
                assert!(
                    reason.contains(binding)
                        && reason.contains(&format!("transport '{transport}'"))
                        && reason.contains("the transports that do: 'https'"),
                    "{reason}"
                );
            }
        }
    }

    /// docs/adr/0113, D7: an instance is named by the link it dials, so an open
    /// machine accepts no binding and no machine dials one.
    #[test]
    fn an_open_machine_dials_every_binding_of_it() {
        let accepts = r##"
version: "1.0"
topology:
  handset:
    machines:
      phone:
        source: phone.scxml
        instances: open
        bindings:
          "#rooms": { transport: https, listen: "127.0.0.1:9443", authenticator: install }
      rooms: { source: rooms.scxml }
"##;
        let dialed = r##"
version: "1.0"
topology:
  handset:
    machines:
      phone: { source: phone.scxml, instances: open }
      rooms:
        source: rooms.scxml
        bindings:
          "#phone": { transport: https, url: "https://phone.example", authenticator: install }
"##;
        for (yaml, said) in [
            (accepts, "declares `listen:`, so the machine accepts"),
            (dialed, "declares `url:`, so another machine dials it"),
        ] {
            let reason = open_refusal(yaml);
            assert!(reason.contains(said), "{reason}");
        }
    }

    /// A refusal of an open machine stands on its `instances:` key.
    #[test]
    fn a_refusal_of_an_open_machine_is_placed_at_its_key() {
        let yaml = open_phone("        sessions: { key_from: client, idle_ms: 1000 }\n");
        let refusal = parse_deploy_str(&yaml).expect_err("refused");
        let mark = refusal.mark_in(&yaml).expect("a key of the deployment");
        let line = yaml
            .lines()
            .position(|line| line.trim_start().starts_with("instances:"))
            .expect("written");
        assert_eq!(usize::try_from(mark.line).expect("a line"), line + 1);
    }

    /// A deployment of two keyed pools on the device `cloud`, `rooms` and
    /// `view`, each keyed by the field `room`, with `rooms_lines` and
    /// `view_lines` added to their entries and `tail` after the topology.
    fn journaled(rooms_lines: &str, view_lines: &str, tail: &str) -> String {
        format!(
            r##"
version: "1.0"
topology:
  cloud:
    machines:
      rooms:
        source: rooms.scxml
        sessions: {{ key_from: data.room, idle_ms: 1000 }}
{rooms_lines}      view:
        source: view.scxml
        sessions: {{ key_from: data.room, idle_ms: 1000 }}
{view_lines}{tail}"##
        )
    }

    /// The declaration and the reason `yaml` is refused by
    /// ([`DeployError::InvalidJournal`]).
    fn journal_refusal(yaml: &str) -> (JournalDeclaration, String) {
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidJournal { at, reason }) => (at, reason),
            other => panic!("{yaml}: expected InvalidJournal, got {other:?}"),
        }
    }

    const DIRECTORY: &str = "streams:\n  directory:\n    schemas: [schemas/joined.scxml]\n";

    /// docs/adr/0114, D1, D4 and D6: a journal, what a machine follows and
    /// an observed stream are read, and a machine that declares none keeps
    /// none. Red if a key is not read.
    #[test]
    fn a_journal_its_followers_and_a_stream_are_read() {
        let cfg = parse_deploy_str(&journaled(
            "        journal: true\n",
            "        follows: [rooms, directory]\n",
            DIRECTORY,
        ))
        .expect("a journal, its follower and a stream");
        let machines = &cfg.topology["cloud"].machines;
        assert!(machines["rooms"].journal);
        assert!(machines["rooms"].follows.is_empty());
        assert!(!machines["view"].journal);
        assert_eq!(machines["view"].follows, ["rooms", "directory"]);
        assert!(machines["rooms"].has_journal() && machines["view"].has_journal());
        assert_eq!(cfg.streams["directory"].schemas, ["schemas/joined.scxml"]);

        let plain = parse_deploy_str(&journaled("", "", "")).expect("two pools");
        assert!(!plain.topology["cloud"].machines["rooms"].has_journal());
        assert!(plain.streams.is_empty());
    }

    /// docs/adr/0114, D1 and D2: an entry is appended by the write that keeps a
    /// keyed session's checkpoint, so a machine that is no keyed pool keeps no
    /// journal.
    #[test]
    fn a_journal_is_kept_by_a_keyed_pool_alone() {
        let yaml = r#"
version: "1.0"
topology:
  cloud:
    machines:
      rooms:
        source: rooms.scxml
        journal: true
"#;
        let (at, reason) = journal_refusal(yaml);
        assert_eq!(
            at,
            JournalDeclaration::Journal {
                machine: "rooms".into()
            }
        );
        assert!(reason.contains("declares no `sessions:`"), "{reason}");
    }

    /// docs/adr/0114, D4: a followed entry goes to the session the field of
    /// its data keys, or to the pool's one session, so a follower is a keyed
    /// pool keyed by a field or keeping one session, never by the client whose
    /// link an input came on.
    #[test]
    fn a_follower_is_a_keyed_pool_keyed_by_a_field() {
        let unpooled = r#"
version: "1.0"
topology:
  cloud:
    machines:
      rooms:
        source: rooms.scxml
        sessions: { key_from: data.room, idle_ms: 1000 }
        journal: true
      view:
        source: view.scxml
        follows: [rooms]
"#;
        let (at, reason) = journal_refusal(unpooled);
        assert_eq!(
            at,
            JournalDeclaration::Follows {
                machine: "view".into(),
                followed: None,
            }
        );
        assert!(reason.contains("declares no `sessions:`"), "{reason}");

        let by_client = journaled("        journal: true\n", "        follows: [rooms]\n", "")
            .replace(
                "view.scxml\n        sessions: { key_from: data.room",
                "view.scxml\n        sessions: { key_from: client",
            );
        let (_, reason) = journal_refusal(&by_client);
        assert!(
            reason.contains("`sessions.key_from` is `client`"),
            "{reason}"
        );
    }

    /// docs/adr/0114, D4 (amended 2026-11-28): a follower whose `key_from` is
    /// `none` keeps one session, which takes every entry of each journal and
    /// observed stream it follows, so it reads no field of their data and is
    /// accepted where one keyed by its clients' names is refused. Red if the
    /// deployment refuses a follower that keeps one session.
    #[test]
    fn a_follower_that_keeps_one_session_is_accepted() {
        let yaml = journaled(
            "        journal: true\n",
            "        follows: [rooms, directory]\n",
            DIRECTORY,
        )
        .replace(
            "view.scxml\n        sessions: { key_from: data.room",
            "view.scxml\n        sessions: { key_from: none",
        );
        assert!(
            yaml.contains("sessions: { key_from: none"),
            "the follower keeps one session:\n{yaml}"
        );
        let cfg = parse_deploy_str(&yaml).expect("a follower that keeps one session");
        let view = &cfg.topology["cloud"].machines["view"];
        assert_eq!(view.follows, ["rooms", "directory"]);
        assert_eq!(
            view.sessions.as_ref().map(SessionsConfig::key_source),
            Some(Ok(SessionKeySource::One))
        );
    }

    /// docs/adr/0114, D4: a machine's own entries were taken in as they were
    /// said, so following itself would take each twice.
    #[test]
    fn a_machine_does_not_follow_itself() {
        let (at, reason) = journal_refusal(&journaled(
            "        journal: true\n        follows: [rooms]\n",
            "",
            "",
        ));
        assert_eq!(
            at,
            JournalDeclaration::Follows {
                machine: "rooms".into(),
                followed: Some("rooms".into()),
            }
        );
        assert!(reason.contains("follows itself"), "{reason}");
    }

    /// docs/adr/0114, D4: what a machine follows is a machine that keeps a
    /// journal or a stream of the deployment, each named once. Red if a name
    /// is taken without being looked up.
    #[test]
    fn a_follower_names_what_keeps_a_journal_once() {
        for (rooms, view, tail, followed, said) in [
            (
                "",
                "        follows: [rooms]\n",
                "",
                "rooms",
                "keeps no journal",
            ),
            (
                "        journal: true\n",
                "        follows: [lobby]\n",
                "",
                "lobby",
                "neither a machine of the deployment nor a stream",
            ),
            (
                "        journal: true\n",
                "        follows: [rooms, rooms]\n",
                "",
                "rooms",
                "names 'rooms' twice",
            ),
            (
                "",
                "        follows: [directory, directory]\n",
                DIRECTORY,
                "directory",
                "names 'directory' twice",
            ),
        ] {
            let (at, reason) = journal_refusal(&journaled(rooms, view, tail));
            assert_eq!(
                at,
                JournalDeclaration::Follows {
                    machine: "view".into(),
                    followed: Some(followed.into()),
                }
            );
            assert!(reason.contains(said), "{reason}");
        }
    }

    /// A journal is read from the store its writer keeps, which a process of
    /// another device does not open (docs/adr/0114, "Not in scope").
    #[test]
    fn a_follower_reads_a_journal_of_its_own_device() {
        let yaml = r#"
version: "1.0"
topology:
  cloud:
    machines:
      rooms:
        source: rooms.scxml
        sessions: { key_from: data.room, idle_ms: 1000 }
        journal: true
  edge:
    machines:
      view:
        source: view.scxml
        sessions: { key_from: data.room, idle_ms: 1000 }
        follows: [rooms]
"#;
        let (_, reason) = journal_refusal(yaml);
        assert!(
            reason.contains("runs on device 'cloud' and this one on 'edge'"),
            "{reason}"
        );
    }

    /// docs/adr/0114, D4 and D6: a stream is named apart from every machine and
    /// as one segment of its origin, and names each of its schemas once, by a
    /// path relative to deploy.yaml.
    #[test]
    fn a_stream_is_named_apart_and_names_its_schemas() {
        for (streams, stream, said) in [
            (
                "streams:\n  rooms:\n    schemas: [a.scxml]\n",
                "rooms",
                "a machine of the deployment has the same name",
            ),
            (
                "streams:\n  1x:\n    schemas: [a.scxml]\n",
                "1x",
                "a letter, then letters",
            ),
            (
                "streams:\n  a/b:\n    schemas: [a.scxml]\n",
                "a/b",
                "a letter, then letters",
            ),
            (
                "streams:\n  directory:\n    schemas: []\n",
                "directory",
                "names no schema",
            ),
            (
                "streams:\n  directory:\n    schemas: [a.scxml, a.scxml]\n",
                "directory",
                "names the schema 'a.scxml' twice",
            ),
            (
                "streams:\n  directory:\n    schemas: [/abs/a.scxml]\n",
                "directory",
                "not the path of a document relative to deploy.yaml",
            ),
        ] {
            let (at, reason) = journal_refusal(&journaled("", "", streams));
            assert_eq!(
                at,
                JournalDeclaration::Stream {
                    stream: stream.into()
                }
            );
            assert!(reason.contains(said), "{streams}: {reason}");
        }
        assert!(
            matches!(
                parse_deploy_str(&journaled(
                    "",
                    "",
                    "streams:\n  directory:\n    schema: [a.scxml]\n"
                )),
                Err(DeployError::Yaml { .. })
            ),
            "a stream takes `schemas:` and no other key"
        );
    }

    /// docs/adr/0243, D2: `pull:` names the keyed pool whose sessions pull into
    /// the stream, and one that names no machine of the deployment is refused
    /// on the stream. Red if `pull:` is not read, or names a machine unjudged.
    #[test]
    fn a_pulled_stream_names_a_machine_of_the_deployment() {
        let cfg = parse_deploy_str(&journaled(
            "",
            "",
            "streams:\n  directory:\n    schemas: [a.scxml]\n    pull: view\n",
        ))
        .expect("a stream the view pulls into");
        assert_eq!(cfg.streams["directory"].pull.as_deref(), Some("view"));
        assert_eq!(
            parse_deploy_str(&journaled("", "", DIRECTORY))
                .expect("a stream no machine pulls into")
                .streams["directory"]
                .pull,
            None
        );
        let (at, reason) = journal_refusal(&journaled(
            "",
            "",
            "streams:\n  directory:\n    schemas: [a.scxml]\n    pull: nobody\n",
        ));
        assert_eq!(
            at,
            JournalDeclaration::Stream {
                stream: "directory".into()
            }
        );
        assert!(
            reason.contains("'nobody', which is no machine of the deployment"),
            "{reason}"
        );
    }

    /// docs/adr/0238, step 8: `inbound:` names the keyed pool whose sessions say
    /// the stream's entries, by the requests its HTTP API takes. Red if `inbound:`
    /// is not read, or names a machine unjudged, one that serves no HTTP API, or
    /// one of two streams or beside `pull:`, where an observation would have two
    /// streams to be an entry of, or a stream two writers.
    #[test]
    fn a_stream_said_inbound_names_the_one_machine_that_says_it() {
        const SAID: &str = "streams:\n  directory:\n    schemas: [a.scxml]\n    inbound: view\n";
        const SERVED: &str = "        bindings:\n          \"#requester\": { transport: http_api, \
                              listen: \"127.0.0.1:9080\", path: /api, authenticator: bearer }\n";
        let cfg = parse_deploy_str(&journaled("", SERVED, SAID)).expect("a stream the view says");
        assert_eq!(cfg.streams["directory"].inbound.as_deref(), Some("view"));
        assert_eq!(cfg.streams["directory"].pull, None);
        let (_, reason) = journal_refusal(&journaled("", "", SAID));
        assert!(
            reason.contains(
                "its `inbound:` names 'view', which declares no binding on `transport: http_api`"
            ),
            "{reason}"
        );
        for (streams, stream, said) in [
            (
                "streams:\n  directory:\n    schemas: [a.scxml]\n    inbound: nobody\n",
                "directory",
                "its `inbound:` names 'nobody', which is no machine of the deployment",
            ),
            (
                "streams:\n  directory:\n    schemas: [a.scxml]\n    pull: view\n    \
                 inbound: view\n",
                "directory",
                "has both `pull:` and `inbound:`",
            ),
            (
                "streams:\n  accounts:\n    schemas: [a.scxml]\n    inbound: view\n  \
                 groups:\n    schemas: [b.scxml]\n    inbound: view\n",
                "groups",
                "which is the `inbound` of the stream 'accounts' already",
            ),
        ] {
            let (at, reason) = journal_refusal(&journaled("", SERVED, streams));
            assert_eq!(
                at,
                JournalDeclaration::Stream {
                    stream: stream.into()
                }
            );
            assert!(reason.contains(said), "{streams}: {reason}");
        }
    }

    /// docs/adr/0243, D2 and docs/adr/0238, step 8: the sessions that write a
    /// stream are a keyed pool's, whose write of a checkpoint appends what they
    /// pulled or said. Red if either key takes a machine that keeps no
    /// checkpoint of a session.
    #[test]
    fn the_machine_that_writes_a_stream_is_a_keyed_pool() {
        for key in ["pull", "inbound"] {
            let yaml = format!(
                r#"
version: "1.0"
topology:
  cloud:
    machines:
      single: {{ source: single.scxml }}
streams:
  directory:
    schemas: [a.scxml]
    {key}: single
"#
            );
            let (_, reason) = journal_refusal(&yaml);
            assert!(
                reason.contains(&format!(
                    "its `{key}:` names 'single', which declares no `sessions:`"
                )),
                "{reason}"
            );
        }
    }

    /// A refusal of a journal stands on the key it refuses: a machine's
    /// `follows:`, or the stream's entry under `streams:`.
    #[test]
    fn a_refusal_of_a_journal_is_placed_at_its_key() {
        for (yaml, key) in [
            (
                journaled("        journal: true\n        follows: [rooms]\n", "", ""),
                "follows:",
            ),
            (
                journaled("", "", "streams:\n  rooms:\n    schemas: [a.scxml]\n"),
                "rooms:",
            ),
        ] {
            let refusal = parse_deploy_str(&yaml).expect_err("refused");
            let mark = refusal.mark_in(&yaml).expect("a key of the deployment");
            let line = yaml
                .lines()
                .collect::<Vec<_>>()
                .iter()
                .rposition(|line| line.trim_start().starts_with(key))
                .expect("written");
            assert_eq!(
                usize::try_from(mark.line).expect("a line"),
                line + 1,
                "{key}"
            );
        }
    }

    #[test]
    fn a_partition_that_places_a_child_is_refused() {
        let yaml = with_child(
            "",
            r#"partitions:
  worker:
    machines: [planner]
    contains:
      invokes:
        - { machine: planner, invoke: list }
"#,
        );
        match parse_deploy_str(&yaml) {
            Err(DeployError::ChildPartitioned { machine, partition }) => {
                assert_eq!(machine, "alice");
                assert_eq!(partition, "worker");
            }
            other => panic!("expected ChildPartitioned, got {other:?}"),
        }
    }

    // ── Machine name uniqueness ──────────────────────────────

    #[test]
    fn duplicate_machine_across_devices_rejected() {
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml }
  ecu2:
    machines:
      brake: { source: other_brake.scxml }
"#;
        match parse_deploy_str(yaml) {
            Err(DeployError::DuplicateMachine { machine, devices }) => {
                assert_eq!(machine, "brake");
                // Sorted for determinism
                assert_eq!(devices, vec!["ecu1".to_string(), "ecu2".to_string()]);
            }
            other => panic!("expected DuplicateMachine, got {other:?}"),
        }
    }

    #[test]
    fn duplicate_machine_reports_alphabetically_first() {
        // Both "brake" and "motor" are duplicated. The error must report
        // the alphabetically first name (deterministic).
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml }
      motor: { source: motor.scxml }
  ecu2:
    machines:
      brake: { source: other_brake.scxml }
      motor: { source: other_motor.scxml }
"#;
        match parse_deploy_str(yaml) {
            Err(DeployError::DuplicateMachine { machine, .. }) => {
                assert_eq!(machine, "brake"); // < "motor" alphabetically
            }
            other => panic!("expected DuplicateMachine, got {other:?}"),
        }
    }

    #[test]
    fn same_machine_name_within_same_device_takes_last_wins() {
        // Known limitation: serde_yaml_ng silently keeps the last value for
        // duplicate keys within the same mapping (YAML 1.2 does not mandate
        // rejection). The resulting HashMap has one entry. Detecting this
        // would require a custom deserializer that intercepts each mapping
        // and records seen keys before they are folded into the HashMap.
        //
        // This test pins the current behavior so a future library upgrade
        // or custom deserializer that changes semantics is caught.
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: a.scxml }
      brake: { source: b.scxml }
"#;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let ecu1 = &cfg.topology["ecu1"];
        assert_eq!(ecu1.machines.len(), 1);
        assert_eq!(ecu1.machines["brake"].source_path(), Some("b.scxml"));
    }

    #[test]
    fn unique_machines_across_devices_accepted() {
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml }
  ecu2:
    machines:
      motor: { source: motor.scxml }
"#;
        parse_deploy_str(yaml).expect("parse");
    }

    #[test]
    fn machine_subscriptions_parsed() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        subscriptions:
          - event: event.notification.vehicle_speed
            source: "#chassis"
          - event: event.notification.brake_pressure
            source: "#sensor"
      chassis: { source: chassis.scxml }
      sensor: { source: sensor.scxml }
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let brake = &cfg.topology["ecu1"].machines["brake"];
        assert_eq!(brake.subscriptions.len(), 2);
        assert_eq!(
            brake.subscriptions[0].event,
            "event.notification.vehicle_speed"
        );
        assert_eq!(brake.subscriptions[0].source, "#chassis");
        assert_eq!(
            brake.subscriptions[1].event,
            "event.notification.brake_pressure"
        );
        assert_eq!(brake.subscriptions[1].source, "#sensor");
    }

    // ── custom_tcp transport config ──────────────────────────

    #[test]
    fn custom_tcp_listen_parsed() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      custom_tcp:
        listen: "127.0.0.1:9000"
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: custom_tcp
            connect: "127.0.0.1:9001"
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let tcp = cfg.topology["ecu1"]
            .transports
            .custom_tcp
            .as_ref()
            .expect("custom_tcp block");
        assert_eq!(tcp.listen.as_deref(), Some("127.0.0.1:9000"));
        // Per-binding `connect:` lands in BindingConfig.extra (serde flatten).
        let brake = &cfg.topology["ecu1"].machines["brake"];
        let motor_binding = &brake.bindings[&TargetId::new("#motor").unwrap()];
        assert_eq!(
            motor_binding.extra.get("connect").and_then(|v| v.as_str()),
            Some("127.0.0.1:9001")
        );
    }

    #[test]
    fn custom_tcp_listen_optional() {
        // Pure-client device omits listen.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: custom_tcp
            connect: "127.0.0.1:9001"
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        assert!(cfg.topology["ecu1"].transports.custom_tcp.is_none());
    }

    #[test]
    fn custom_tcp_unknown_session_field_rejected() {
        // Typo: `lsten` instead of `listen`.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      custom_tcp:
        lsten: "127.0.0.1:9000"
    machines:
      brake: { source: brake.scxml }
"##;
        assert!(matches!(
            parse_deploy_str(yaml),
            Err(DeployError::Yaml { .. })
        ));
    }

    // ── ordering (SCE_MESH.md §mesh-10.6) ──────────────────────────

    #[test]
    fn binding_ordering_required_parsed() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: zenoh_keyexpr
            key: motor/cmd
            ordering: required
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let brake = &cfg.topology["ecu1"].machines["brake"];
        let motor = &brake.bindings[&TargetId::new("#motor").unwrap()];
        assert_eq!(motor.ordering, OrderingRequirement::Required);
    }

    #[test]
    fn binding_ordering_absent_defaults_to_none() {
        // Same fixture as binding_ordering_required_parsed but without
        // the ordering key — must default to None, not fail parse.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: zenoh_keyexpr
            key: motor/cmd
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let brake = &cfg.topology["ecu1"].machines["brake"];
        let motor = &brake.bindings[&TargetId::new("#motor").unwrap()];
        assert_eq!(motor.ordering, OrderingRequirement::None);
        assert!(motor.ordering.is_none());
    }

    #[test]
    fn binding_ordering_typo_rejected() {
        // `required` is the only non-default variant; a typo must fail
        // at parse time rather than silently falling through to the
        // `extra` map.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: zenoh_keyexpr
            key: motor/cmd
            ordering: reqired
"##;
        let err = parse_deploy_str(yaml).unwrap_err();
        match err {
            DeployError::Yaml { message: msg, .. } => {
                assert!(
                    msg.to_lowercase().contains("ordering")
                        || msg.to_lowercase().contains("variant")
                        || msg.to_lowercase().contains("required"),
                    "expected OrderingRequirement unknown-variant message, got: {msg}"
                );
            }
            other => panic!("expected DeployError::Yaml, got {other:?}"),
        }
    }

    #[test]
    fn machine_subscriptions_default_empty() {
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml }
"#;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let brake = &cfg.topology["ecu1"].machines["brake"];
        assert!(brake.subscriptions.is_empty());
    }

    // ── ordering timings (SCE_MESH.md §mesh-10.6.1) ────────────────

    #[test]
    fn ordering_timings_absent_section_resolves_to_defaults() {
        // Machine without an `ordering:` section ⇒ defaults from the
        // single source (DEFAULT_GAP_TIMEOUT_MS / DEFAULT_TICK_PERIOD_MS).
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake: { source: brake.scxml }
"#;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let brake = &cfg.topology["ecu1"].machines["brake"];
        assert!(brake.ordering.is_none());
        let resolved = brake.resolved_ordering_timings();
        assert_eq!(resolved.gap_timeout_ms, DEFAULT_GAP_TIMEOUT_MS);
        assert_eq!(resolved.tick_period_ms, DEFAULT_TICK_PERIOD_MS);
    }

    #[test]
    fn ordering_timings_full_section_overrides_defaults() {
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        ordering:
          gap_timeout_ms: 250
          tick_period_ms: 80
"#;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let brake = &cfg.topology["ecu1"].machines["brake"];
        let timings = brake.ordering.expect("section present");
        assert_eq!(timings.gap_timeout_ms, 250);
        assert_eq!(timings.tick_period_ms, 80);
        // resolved_ordering_timings echoes the explicit value, not the
        // module default.
        let resolved = brake.resolved_ordering_timings();
        assert_eq!(resolved, timings);
    }

    #[test]
    fn ordering_timings_partial_section_rejected() {
        // Only `gap_timeout_ms:` is set — the schema requires both
        // because partial overrides leave the relationship between the
        // two values implicit.
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        ordering:
          gap_timeout_ms: 250
"#;
        let err = parse_deploy_str(yaml).unwrap_err();
        match err {
            DeployError::Yaml { message: msg, .. } => assert!(
                msg.to_lowercase().contains("tick_period_ms")
                    || msg.to_lowercase().contains("missing field"),
                "expected missing-field message about tick_period_ms; got: {msg}"
            ),
            other => panic!("expected DeployError::Yaml, got {other:?}"),
        }
    }

    #[test]
    fn ordering_timings_unknown_field_rejected() {
        // Typo: `tcik_period_ms` — deny_unknown_fields must fire.
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        ordering:
          gap_timeout_ms: 250
          tcik_period_ms: 80
"#;
        let err = parse_deploy_str(yaml).unwrap_err();
        assert!(matches!(err, DeployError::Yaml { .. }));
    }

    #[test]
    fn ordering_timings_zero_gap_rejected() {
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        ordering:
          gap_timeout_ms: 0
          tick_period_ms: 1
"#;
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidOrderingTimings { machine, reason }) => {
                assert_eq!(machine, "brake");
                assert!(reason.contains("gap_timeout_ms"), "reason: {reason}");
            }
            other => panic!("expected InvalidOrderingTimings, got {other:?}"),
        }
    }

    #[test]
    fn ordering_timings_zero_tick_rejected() {
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        ordering:
          gap_timeout_ms: 100
          tick_period_ms: 0
"#;
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidOrderingTimings { machine, reason }) => {
                assert_eq!(machine, "brake");
                assert!(reason.contains("tick_period_ms"), "reason: {reason}");
            }
            other => panic!("expected InvalidOrderingTimings, got {other:?}"),
        }
    }

    #[test]
    fn liveliness_section_absent_is_default_none() {
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
"#;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let machine = &cfg.topology["ecu1"].machines["brake"];
        assert!(
            machine.liveliness.is_none(),
            "absent section must deserialize as None (opt-in gate)"
        );
    }

    #[test]
    fn liveliness_section_present_parses() {
        // A Zenoh binding is required by `validate_liveliness` transport-
        // compat check — the template emits liveliness code only when
        // `"zenoh_keyexpr" in transport_types`, so a machine without any Zenoh
        // binding/server cannot observe the signal it opts into.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: zenoh_keyexpr
            key: "sce/brake/motor/ping"
        liveliness:
          lease_ms: 2000
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let machine = &cfg.topology["ecu1"].machines["brake"];
        assert_eq!(
            machine.liveliness.unwrap().lease_ms,
            2000,
            "explicit section must propagate the lease_ms value"
        );
    }

    #[test]
    fn liveliness_someip_only_machine_accepted_under_fx4() {
        // RFC F.X-4 D4-shape-1: SomeIP-only machine + `liveliness:` is
        // accepted because every SOMEIP `liveliness:` opt-in implicitly
        // enables row 8 machine-level emission (vsomeip
        // `register_availability_handler` on the F.X-4 machine-level
        // service ID in [0x8280, 0x82FF]). The silent-broken window from
        // F.X-3's deferral state is closed; partition count is irrelevant
        // for row-8 coverage. The pre-F.X-4 rejection branch ("SomeIP +
        // liveliness needs Zenoh") is gone.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      someip:
        config: vsomeip.json
        application_name: brake_app
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: someip
            service: motor_control
            method: activate
        liveliness:
          lease_ms: 200
"##;
        let cfg = parse_deploy_str(yaml).expect("F.X-4 D4-shape-1 accepts SomeIP + liveliness");
        // Machine-level liveness allocator must include `brake` in the
        // F.X-4 sub-range [0x8280, 0x82FF] — the load-bearing positive
        // assertion that distinguishes "accepted" from "silently no-op".
        let machine_ids =
            assign_someip_machine_liveness_service_ids(&cfg).expect("assigner must succeed");
        let brake_id = *machine_ids
            .get("brake")
            .expect("brake must be a machine-liveness participant under F.X-4 D4-shape-1");
        assert!(
            (0x8280..=0x82FF).contains(&brake_id),
            "brake machine-liveness ID must land in F.X-4 sub-range: got {brake_id:#06x}"
        );
    }

    #[test]
    fn liveliness_zenoh_server_accepted() {
        // Server-side Zenoh registration satisfies the transport-compat
        // check — the generated router hosts a liveliness token through
        // the device's Zenoh session regardless of whether the binding
        // axis (client) or the server axis selected Zenoh.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      zenoh_keyexpr:
        mode: peer
        listen: ["tcp/127.0.0.1:17460"]
    machines:
      brake:
        source: brake.scxml
        server:
          transport: zenoh_keyexpr
          key: "sce/brake/rpc"
        liveliness:
          lease_ms: 200
"##;
        let cfg =
            parse_deploy_str(yaml).expect("zenoh server must satisfy liveliness transport-compat");
        let machine = &cfg.topology["ecu1"].machines["brake"];
        assert!(
            machine.liveliness.is_some(),
            "liveliness section must propagate when zenoh server is declared"
        );
    }

    #[test]
    fn liveliness_machine_without_bindings_rejected() {
        // Edge case: a machine that declares `liveliness:` but has
        // neither bindings nor a server has no transport surface at all,
        // so the template emits zero liveliness code. The same
        // silent-broken shape as SomeIP-only — reject with the same
        // error variant to keep the diagnostic uniform.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        liveliness:
          lease_ms: 200
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidLiveliness { machine, reason }) => {
                assert_eq!(machine, "brake");
                assert!(
                    reason.contains("Zenoh"),
                    "binding-less machine rejection must cite Zenoh requirement: {reason}"
                );
            }
            other => panic!("expected InvalidLiveliness (no bindings), got {other:?}"),
        }
    }

    #[test]
    fn liveliness_lease_below_floor_rejected() {
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        liveliness:
          lease_ms: 50
"#;
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidLiveliness { machine, reason }) => {
                assert_eq!(machine, "brake");
                assert!(reason.contains("lease_ms"), "reason: {reason}");
                assert!(
                    reason.contains("100"),
                    "reason must cite the floor: {reason}"
                );
            }
            other => panic!("expected InvalidLiveliness, got {other:?}"),
        }
    }

    // ── §mesh-16.4 SomeIP region-liveness validator (RFC F.X-3) ─────────────

    #[test]
    fn liveliness_someip_with_two_partitions_accepted() {
        // RFC F.X-3 D6 acceptance shape: SomeIP transport + machine
        // appears across ≥2 sibling partitions + `liveliness:` opt-in.
        // The validator must accept; the F.X-3 codegen branch will
        // emit `register_availability_handler` for the sibling.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      someip:
        config: vsomeip.json
        application_name: brake_app
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: someip
            service: motor_control
            method: activate
        liveliness:
          lease_ms: 200
partitions:
  brake_left:
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: r_left }
  brake_right:
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: r_right }
"##;
        parse_deploy_str(yaml)
            .expect("SomeIP + ≥2 sibling partitions of same machine must satisfy F.X-3 D6");
    }

    #[test]
    fn liveliness_someip_with_single_partition_accepted_under_fx4() {
        // RFC F.X-4 D4-shape-1: SomeIP + single partition + liveliness
        // is now valid because row 8 machine-level emission covers the
        // single-process case. F.X-3's "≥2 sibling partitions required"
        // branch only applied to row 13 (region-liveness); row 8 has no
        // such requirement under F.X-4.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      someip:
        config: vsomeip.json
        application_name: brake_app
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: someip
            service: motor_control
            method: activate
        liveliness:
          lease_ms: 200
partitions:
  brake_only:
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: r_left }
"##;
        let cfg = parse_deploy_str(yaml).expect("F.X-4 D4-shape-1 accepts single-partition SOMEIP");
        // The F.X-4 machine-level allocator includes `brake` regardless
        // of partition count.
        let machine_ids =
            assign_someip_machine_liveness_service_ids(&cfg).expect("assigner must succeed");
        assert!(
            machine_ids.contains_key("brake"),
            "single-partition SOMEIP machine must still be a row-8 participant"
        );
        // Region-liveness allocator filters by partition count under
        // F.X-3's existing semantics: with only 1 partition, there is
        // no row-13 participant.
        let region_ids = assign_someip_liveness_service_ids(&cfg).expect("assigner must succeed");
        assert!(
            region_ids.is_empty(),
            "single-partition machine must not generate row-13 region-liveness participants: {region_ids:?}"
        );
    }

    #[test]
    fn liveliness_someip_partitions_assign_partition_keyed_service_ids() {
        // RFC F.X-3 D2: participant key shape `<machine>__P__<partition>`.
        // The assigner output must use that exact key form so codegen
        // and downstream consumers see consistent identifiers.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      someip:
        config: vsomeip.json
        application_name: brake_app
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: someip
            service: motor_control
            method: activate
        liveliness:
          lease_ms: 200
partitions:
  brake_left:
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: r_left }
  brake_right:
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: r_right }
"##;
        let cfg = parse_deploy_str(yaml).expect("setup must parse");
        let map = assign_someip_liveness_service_ids(&cfg)
            .expect("assigner must succeed for accepted shape");
        assert_eq!(map.len(), 2, "two partitions = two participants");
        assert!(map.contains_key("brake__P__brake_left"));
        assert!(map.contains_key("brake__P__brake_right"));
        // Auto-assigned IDs land at the liveness sub-range base in lex
        // order (brake_left < brake_right).
        assert_eq!(map["brake__P__brake_left"], 0x8180);
        assert_eq!(map["brake__P__brake_right"], 0x8181);
    }

    #[test]
    fn liveliness_someip_partition_pin_collision_surfaces_deploy_error() {
        // RFC F.X-3 D6: pin-vs-pin collision across partitions must
        // surface as a typed DeployError variant (not generic
        // InvalidLiveliness), so operators can distinguish allocator
        // failures from acceptance-shape rejections.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      someip:
        config: vsomeip.json
        application_name: brake_app
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: someip
            service: motor_control
            method: activate
        liveliness:
          lease_ms: 200
partitions:
  brake_left:
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: r_left }
    someip_liveness_service_id: "0x8185"
  brake_right:
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: r_right }
    someip_liveness_service_id: "0x8185"
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::SomeipLivenessServiceIdPinCollision {
                partition_keys,
                pinned_id,
            }) => {
                assert_eq!(pinned_id, 0x8185);
                assert!(partition_keys.contains(&"brake__P__brake_left".to_string()));
                assert!(partition_keys.contains(&"brake__P__brake_right".to_string()));
            }
            other => panic!("expected SomeipLivenessServiceIdPinCollision, got {other:?}"),
        }
    }

    #[test]
    fn liveliness_someip_partition_pin_out_of_range_surfaces_deploy_error() {
        // RFC F.X-3 D6: pin below F.X-3 sub-range (0x817F = highest
        // F.X-1 invoke slot) must surface a typed PinOutOfRange.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      someip:
        config: vsomeip.json
        application_name: brake_app
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: someip
            service: motor_control
            method: activate
        liveliness:
          lease_ms: 200
partitions:
  brake_left:
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: r_left }
    someip_liveness_service_id: "0x817F"
  brake_right:
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: r_right }
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::SomeipLivenessServiceIdPinOutOfRange {
                partition_key,
                pinned_id,
                range_lo,
                range_hi,
            }) => {
                assert_eq!(partition_key, "brake__P__brake_left");
                assert_eq!(pinned_id, 0x817F);
                assert_eq!(range_lo, 0x8180);
                assert_eq!(range_hi, 0x81FF);
            }
            other => panic!("expected SomeipLivenessServiceIdPinOutOfRange, got {other:?}"),
        }
    }

    #[test]
    fn liveliness_someip_no_partitions_accepted_under_fx4() {
        // RFC F.X-4 D4-shape-1: SomeIP + no `partitions:` block at all
        // is accepted because row 8 machine-level emission covers
        // non-partitioned machines. The F.X-3 "no partitions" rejection
        // branch is gone — the silent-broken window stays closed
        // because handler-gate (`reject_liveliness_without_handler`)
        // requires `error.communication`, and machine-level emission
        // ensures it fires.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      someip:
        config: vsomeip.json
        application_name: brake_app
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: someip
            service: motor_control
            method: activate
        liveliness:
          lease_ms: 200
"##;
        let cfg = parse_deploy_str(yaml).expect("F.X-4 D4-shape-1 accepts no-partitions SOMEIP");
        let machine_ids =
            assign_someip_machine_liveness_service_ids(&cfg).expect("assigner must succeed");
        assert!(
            machine_ids.contains_key("brake"),
            "no-partitions SOMEIP machine must be a row-8 participant"
        );
    }

    #[test]
    fn liveliness_unknown_field_rejected() {
        // Typo: `leese_ms` — deny_unknown_fields must fire.
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        liveliness:
          leese_ms: 2000
"#;
        let err = parse_deploy_str(yaml).unwrap_err();
        assert!(matches!(err, DeployError::Yaml { .. }));
    }

    #[test]
    fn outbound_buffer_section_absent_is_default_none() {
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
"#;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let machine = &cfg.topology["ecu1"].machines["brake"];
        assert!(
            machine.outbound_buffer.is_none(),
            "absent section must deserialize as None (opt-in gate — §10.10)"
        );
    }

    #[test]
    fn outbound_buffer_section_present_parses() {
        // The zenoh binding is load-bearing, not scenery: §10.10
        // buffering is per-target, so a machine with no binding the
        // buffer instruments is rejected by
        // `validate_outbound_buffer`. Without it this test asserted the
        // field propagated on a machine that could never use it.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      zenoh_keyexpr:
        mode: peer
    machines:
      brake:
        source: brake.scxml
        outbound_buffer:
          max_pending_per_target: 64
        bindings:
          "#motor":
            transport: zenoh_keyexpr
            key: "sce/brake/motor"
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let machine = &cfg.topology["ecu1"].machines["brake"];
        assert_eq!(
            machine.outbound_buffer.unwrap().max_pending_per_target,
            64,
            "explicit section must propagate the max_pending_per_target value"
        );
    }

    #[test]
    fn outbound_buffer_on_a_machine_that_buffers_nothing_rejected() {
        // §10.10 buffering is per-target and exists only for transports
        // that report when a peer becomes reachable. On a DDS-only
        // machine the generated router emits the `OutboundBuffer.h`
        // include and not one buffer member, so the author opted into
        // readiness gating and silently got the opt-out path.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      dds:
        domain_id: 42
    machines:
      brake:
        source: brake.scxml
        outbound_buffer:
          max_pending_per_target: 8
        bindings:
          "#sink":
            transport: dds
            topic: "SceProbe/Sink"
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidOutboundBuffer { machine, reason }) => {
                assert_eq!(machine, "brake");
                assert!(
                    reason.contains("buffers outbound"),
                    "reason must say the machine has no buffered binding: {reason}"
                );
                // The repair names the transports that do buffer, and it
                // is derived from the registry rather than spelled out.
                assert!(
                    reason.contains("someip") && reason.contains("zenoh_keyexpr"),
                    "reason must list the transports whose registry entry buffers: {reason}"
                );
            }
            other => panic!("expected InvalidOutboundBuffer, got {other:?}"),
        }
    }

    #[test]
    fn outbound_buffer_with_one_buffered_binding_among_many_accepted() {
        // The gate is "at least one binding the buffer instruments", not
        // "every binding". A machine that buffers its SOME/IP target and
        // also talks DDS is a deployment the generator honours in full,
        // and rejecting it would lock out a legal topology to make the
        // diagnostic simpler.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      dds:
        domain_id: 42
      someip:
        config: vsomeip.json
        application_name: brake_app
    machines:
      brake:
        source: brake.scxml
        outbound_buffer:
          max_pending_per_target: 8
        bindings:
          "#sink":
            transport: dds
            topic: "SceProbe/Sink"
          "#motor":
            transport: someip
            service: motor_service
            method: activate
"##;
        assert!(
            parse_deploy_str(yaml).is_ok(),
            "one buffered binding is enough to make the section meaningful"
        );
    }

    #[test]
    fn retry_section_absent_is_none() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: zenoh_keyexpr
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let machine = &cfg.topology["ecu1"].machines["brake"];
        let binding = machine
            .bindings
            .get(&TargetId::new("#motor").unwrap())
            .unwrap();
        assert!(
            binding.retry.is_none(),
            "absent retry section must deserialize as None (opt-in gate — §16.7 row 3)"
        );
    }

    #[test]
    fn retry_section_present_parses_with_defaults() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: zenoh_keyexpr
            retry:
              max_retries: 3
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let machine = &cfg.topology["ecu1"].machines["brake"];
        let binding = machine
            .bindings
            .get(&TargetId::new("#motor").unwrap())
            .unwrap();
        let r = binding.retry.expect("retry must be Some");
        assert_eq!(r.max_retries, 3);
        // Defaults must populate from the per-field serde defaults.
        assert_eq!(r.initial_backoff_ms, 100);
        assert!((r.backoff_multiplier - 2.0).abs() < 1e-9);
        assert_eq!(r.max_backoff_ms, 5000);
        assert_eq!(r.backoff_jitter_pct, 10);
    }

    #[test]
    fn retry_section_full_override_parses() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: someip
            retry:
              max_retries: 5
              initial_backoff_ms: 50
              backoff_multiplier: 1.5
              max_backoff_ms: 2000
              backoff_jitter_pct: 25
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let machine = &cfg.topology["ecu1"].machines["brake"];
        let binding = machine
            .bindings
            .get(&TargetId::new("#motor").unwrap())
            .unwrap();
        let r = binding.retry.expect("retry must be Some");
        assert_eq!(r.max_retries, 5);
        assert_eq!(r.initial_backoff_ms, 50);
        assert!((r.backoff_multiplier - 1.5).abs() < 1e-9);
        assert_eq!(r.max_backoff_ms, 2000);
        assert_eq!(r.backoff_jitter_pct, 25);
    }

    #[test]
    fn retry_zero_max_retries_rejected() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: zenoh_keyexpr
            retry:
              max_retries: 0
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidRetryPolicy {
                machine,
                target,
                reason,
            }) => {
                assert_eq!(machine, "brake");
                assert_eq!(target, "#motor");
                assert!(
                    reason.contains("max_retries"),
                    "reason must cite the rejected knob: {reason}",
                );
            }
            other => panic!("expected InvalidRetryPolicy, got {other:?}"),
        }
    }

    #[test]
    fn retry_sub_unit_multiplier_rejected() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: zenoh_keyexpr
            retry:
              max_retries: 2
              backoff_multiplier: 0.5
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidRetryPolicy { reason, .. }) => {
                assert!(
                    reason.contains("backoff_multiplier"),
                    "reason must cite the rejected knob: {reason}",
                );
            }
            other => panic!("expected InvalidRetryPolicy, got {other:?}"),
        }
    }

    #[test]
    fn a_timing_no_core_can_count_is_rejected() {
        // Every core counts signed 64-bit milliseconds; one past that
        // parses as a u64 and reaches no core as the same value.
        let past = MAX_MESH_MILLIS + 1;
        let retry = format!(
            "version: \"1.0\"\ntopology:\n  ecu1:\n    machines:\n      brake:\n        \
             source: brake.scxml\n        bindings:\n          \"#motor\":\n            \
             transport: zenoh_keyexpr\n            retry:\n              max_retries: 2\n              \
             max_backoff_ms: {past}\n"
        );
        match parse_deploy_str(&retry) {
            Err(DeployError::InvalidRetryPolicy { reason, .. }) => {
                assert!(reason.contains("max_backoff_ms"), "{reason}");
            }
            other => panic!("expected InvalidRetryPolicy, got {other:?}"),
        }
        let buffer = format!(
            "version: \"1.0\"\ntopology:\n  ecu1:\n    machines:\n      brake:\n        \
             source: brake.scxml\n        outbound_buffer:\n          max_pending_per_target: 8\n          \
             max_age_ms: {past}\n        bindings:\n          \"#motor\":\n            \
             transport: zenoh_keyexpr\n            key: \"vehicle/motor\"\n"
        );
        match parse_deploy_str(&buffer) {
            Err(DeployError::InvalidOutboundBuffer { reason, .. }) => {
                assert!(reason.contains("max_age_ms"), "{reason}");
            }
            other => panic!("expected InvalidOutboundBuffer, got {other:?}"),
        }
        // The bound itself is a value every core holds.
        let at = buffer.replace(&past.to_string(), &MAX_MESH_MILLIS.to_string());
        parse_deploy_str(&at).expect("the largest representable bound is accepted");

        let ordering = format!(
            "version: \"1.0\"\ntopology:\n  ecu1:\n    machines:\n      brake:\n        \
             source: brake.scxml\n        ordering:\n          gap_timeout_ms: {past}\n          \
             tick_period_ms: 10\n"
        );
        match parse_deploy_str(&ordering) {
            Err(DeployError::InvalidOrderingTimings { reason, .. }) => {
                assert!(reason.contains("gap_timeout_ms"), "{reason}");
            }
            other => panic!("expected InvalidOrderingTimings, got {other:?}"),
        }
    }

    #[test]
    fn a_dedup_window_no_core_can_be_handed_is_rejected() {
        // `dedup_admit` takes the window as a uint32 on every core.
        let over = u64::from(u32::MAX) + 1;
        let yaml = format!(
            "version: \"1.0\"\ntopology:\n  ecu1:\n    machines:\n      brake:\n        \
             source: brake.scxml\n        dedup:\n          window_size: {over}\n"
        );
        match parse_deploy_str(&yaml) {
            Err(DeployError::InvalidDedupWindow { reason, .. }) => {
                assert!(reason.contains("uint32"), "{reason}");
            }
            other => panic!("expected InvalidDedupWindow, got {other:?}"),
        }
        let at = yaml.replace(&over.to_string(), &u32::MAX.to_string());
        parse_deploy_str(&at).expect("the largest window a core can hold is accepted");
    }

    // ── delivery: causal (docs/adr/0085, section 3.2) ───────────────

    /// The view of `causal_deploy`'s group: each copy of the list as the
    /// instance `<device>/<machine>` it is.
    const CAUSAL_VIEW: &str = "[phone/phone_list, laptop/laptop_list, tablet/tablet_list]";

    /// Three copies of one list document, one machine of each device, each
    /// bound to the group route `#people`. A machine name is one entry of the
    /// deploy (`validate_machine_name_uniqueness`), so each copy is a machine
    /// of its own, `<device>_list`, started from the one `list.scxml`;
    /// `extra` is spliced under the phone's binding and `machine_extra` under
    /// the phone's machine.
    fn causal_deploy(extra: &str, machine_extra: &str) -> String {
        let mut yaml = String::from("version: \"1.0\"\ntopology:\n");
        for device in ["phone", "laptop", "tablet"] {
            yaml.push_str(&format!(
                "  {device}:\n    machines:\n      {device}_list:\n        source: list.scxml\n"
            ));
            if device == "phone" {
                yaml.push_str(machine_extra);
            }
            yaml.push_str(&format!(
                "        bindings:\n          \"#people\":\n            transport: wss\n            \
                 delivery: causal\n            group:\n              name: people\n              \
                 view: {CAUSAL_VIEW}\n"
            ));
            if device == "phone" {
                yaml.push_str(extra);
            }
        }
        yaml
    }

    /// The target and the reason of the delivery conflict `yaml` is refused
    /// with, which names the machine `machine`.
    fn delivery_conflict(yaml: &str, machine: &str) -> (String, String) {
        match parse_deploy_str(yaml) {
            Err(DeployError::DeliveryConflict {
                machine: refused,
                target,
                reason,
            }) => {
                assert_eq!(refused, machine);
                (target, reason)
            }
            other => panic!("expected DeliveryConflict, got {other:?}"),
        }
    }

    #[test]
    fn copies_of_one_list_are_machines_of_their_own_and_not_one_machine_placed_thrice() {
        // A machine name is global (the receiver lookup, `#X`, the generated
        // namespace), so a group's copies are named apart, and a deploy that
        // places one machine on each device is refused before its group is
        // read. Red if the causal fixtures lean on a weakened uniqueness check.
        let shared = causal_deploy("", "")
            .replace("phone_list:", "list:")
            .replace("laptop_list:", "list:")
            .replace("tablet_list:", "list:");
        match parse_deploy_str(&shared) {
            Err(DeployError::DuplicateMachine { machine, devices }) => {
                assert_eq!(machine, "list");
                assert_eq!(devices, ["laptop", "phone", "tablet"]);
            }
            other => panic!("expected DuplicateMachine, got {other:?}"),
        }
    }

    /// Two machines of one device bound to each other over shm by one causal
    /// group, the motor's binding with `arena` as its `shm_arena_bytes`.
    fn causal_shm_pair(arena: u32) -> String {
        format!(
            "version: \"1.0\"\ntopology:\n  ecu:\n    machines:\n      brake:\n        \
             source: brake.scxml\n        bindings:\n          \"#motor\":\n            \
             transport: shm\n            shm_arena_bytes: 65536\n            \
             delivery: causal\n            group: {{ name: pair, view: [ecu/brake, ecu/motor] }}\n      \
             motor:\n        source: motor.scxml\n        bindings:\n          \"#brake\":\n            \
             transport: shm\n            shm_arena_bytes: {arena}\n            \
             delivery: causal\n            group: {{ name: pair, view: [ecu/brake, ecu/motor] }}\n"
        )
    }

    #[test]
    fn the_two_ends_of_a_causal_shm_route_declare_one_channel_layout() {
        // docs/adr/0085, section 3.2: each end drains the channel the other
        // creates, opened with its own binding's layout. Red if the check is
        // removed: the brake then maps the motor's larger arena at its own
        // size, and the motor reads past the brake's.
        parse_deploy_str(&causal_shm_pair(65536)).expect("one layout on both ends");
        match parse_deploy_str(&causal_shm_pair(131072)) {
            Err(DeployError::DeliveryConflict {
                machine,
                target,
                reason,
            }) => {
                assert_eq!(machine, "brake");
                assert_eq!(target, "#motor");
                assert!(reason.contains("`shm_arena_bytes`"), "{reason}");
            }
            other => panic!("expected DeliveryConflict, got {other:?}"),
        }
    }

    /// The brake's causal SOME/IP pool binding to the motor, whose machine on
    /// ecu2 serves `server` (a YAML value or nothing).
    fn causal_someip_pool(server: &str) -> String {
        format!(
            "version: \"1.0\"\ntopology:\n  ecu1:\n    machines:\n      brake:\n        \
             source: brake.scxml\n        bindings:\n          \"#motor\":\n            \
             transport: someip\n            service: motor_control\n            \
             instances: [1, 2]\n            instance_from: unit\n            \
             delivery: causal\n            group: {{ name: pair, view: [ecu1/brake, ecu2/motor] }}\n  \
             ecu2:\n    machines:\n      motor:\n        source: motor.scxml\n{server}"
        )
    }

    #[test]
    fn a_causal_someip_pool_binding_places_each_member_on_its_instance() {
        // docs/adr/0085, sections 3.2 and 3.3: the route's vector goes to the
        // instance of every view member the pool reaches, which is the one
        // instance the member's machine serves. Red if a member serving
        // several instances, or none, is placed anyway, or if a member is
        // placed on another instance than the one it serves.
        let one = causal_someip_pool(
            "        server: { transport: someip, service: motor_control, instances: [2] }\n",
        );
        let cfg = parse_deploy_str(&one).expect("a member serving one pool instance");
        let binding =
            &cfg.topology["ecu1"].machines["brake"].bindings[&TargetId::new("#motor").unwrap()];
        assert_eq!(
            causal_pool_members(&cfg, "#motor", binding),
            Ok(vec![CausalPoolMember {
                member: "ecu2/motor".to_string(),
                machine: "motor".to_string(),
                instance: 2,
            }])
        );
        for (server, says) in [
            (
                "        server: { transport: someip, service: motor_control, instances: [1, 2] }\n",
                "cannot tell which one is the member",
            ),
            ("", "declares no SOME/IP `server:`"),
            (
                "        server: { transport: someip, service: motor_control, instances: [7] }\n",
                "which the pool does not hold",
            ),
        ] {
            match parse_deploy_str(&causal_someip_pool(server)) {
                Err(DeployError::DeliveryConflict {
                    machine,
                    target,
                    reason,
                }) => {
                    assert_eq!(machine, "brake");
                    assert_eq!(target, "#motor");
                    assert!(reason.contains(says), "{reason}");
                }
                other => panic!("expected DeliveryConflict for {server:?}, got {other:?}"),
            }
        }
    }

    #[test]
    fn a_causal_binding_is_parsed_with_its_group_and_view() {
        let cfg = parse_deploy_str(&causal_deploy("", "")).expect("parse");
        let binding = &cfg.topology["laptop"].machines["laptop_list"].bindings
            [&TargetId::new("#people").unwrap()];
        assert_eq!(binding.delivery, Some(DeliveryMode::Causal));
        let group = binding
            .group
            .as_ref()
            .expect("a causal binding names its group");
        assert_eq!(group.name, "people");
        assert_eq!(
            group.view,
            [
                "phone/phone_list",
                "laptop/laptop_list",
                "tablet/tablet_list"
            ]
        );
    }

    #[test]
    fn ordering_beside_causal_delivery_is_a_delivery_conflict() {
        let (target, reason) = delivery_conflict(
            &causal_deploy("            ordering: required\n", ""),
            "phone_list",
        );
        assert_eq!(target, "#people");
        assert!(reason.contains("`ordering: required`"), "{reason}");
        // `ordering: none` is the default spelled out, not a second rule.
        parse_deploy_str(&causal_deploy("            ordering: none\n", ""))
            .expect("the default ordering is no conflict");
    }

    #[test]
    fn a_dedup_section_that_reaches_only_causal_bindings_is_a_delivery_conflict() {
        let dedup = "        dedup:\n          window_size: 64\n";
        let (target, reason) = delivery_conflict(&causal_deploy("", dedup), "phone_list");
        assert_eq!(target, "");
        assert!(reason.contains("`dedup:`"), "{reason}");
        // A binding the window does reach keeps the section meaningful.
        let plain = "          \"#cloud\":\n            transport: wss\n            \
                     url: wss://cloud.example\n";
        parse_deploy_str(&causal_deploy(plain, dedup))
            .expect("a dedup section that reaches a plain binding is accepted");
    }

    #[test]
    fn a_causal_binding_without_its_group_and_a_group_without_causal_are_refused() {
        let yaml = causal_deploy("", "");
        // The phone's binding is the first in the text, so each edit is its.
        let without_group = yaml.replacen(
            &format!(
                "            group:\n              name: people\n              \
                 view: {CAUSAL_VIEW}\n"
            ),
            "",
            1,
        );
        let (_, reason) = delivery_conflict(&without_group, "phone_list");
        assert!(reason.contains("without `group:`"), "{reason}");
        let without_causal = yaml.replacen("            delivery: causal\n", "", 1);
        let (_, reason) = delivery_conflict(&without_causal, "phone_list");
        assert!(reason.contains("without `delivery: causal`"), "{reason}");
    }

    #[test]
    fn a_view_must_name_declared_instances_once_and_this_one() {
        // Each bad view is the phone's, the first in the text.
        let yaml = causal_deploy("", "");
        for (bad, says) in [
            (
                "[phone/phone_list, laptop/laptop_list, phone/phone_list]",
                "twice",
            ),
            (
                "[phone/phone_list, laptop/laptop_list, watch/watch_list]",
                "no instance",
            ),
            (
                "[phone/phone_list, laptop/laptop_list, tablet]",
                "no instance",
            ),
            // A machine the deploy declares, named on a device it is not on.
            (
                "[phone/phone_list, laptop/laptop_list, tablet/laptop_list]",
                "no instance",
            ),
            ("[laptop/laptop_list, tablet/tablet_list]", "does not name"),
            ("[]", "1 to 64"),
        ] {
            let (_, reason) = delivery_conflict(&yaml.replacen(CAUSAL_VIEW, bad, 1), "phone_list");
            assert!(reason.contains(says), "{bad}: {reason}");
        }
    }

    #[test]
    fn every_binding_of_a_group_declares_one_view() {
        // The phone and the laptop reorder the view; the tablet keeps it, and
        // is held to the laptop's (the first in sorted device order): a
        // reordered view is another view.
        let yaml = causal_deploy("", "");
        let reordered = yaml.replacen(
            CAUSAL_VIEW,
            "[laptop/laptop_list, phone/phone_list, tablet/tablet_list]",
            2,
        );
        let (_, reason) = delivery_conflict(&reordered, "tablet_list");
        assert!(reason.contains("one view"), "{reason}");
    }

    #[test]
    fn retry_jitter_over_100_rejected() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: zenoh_keyexpr
            retry:
              max_retries: 2
              backoff_jitter_pct: 150
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidRetryPolicy { reason, .. }) => {
                assert!(
                    reason.contains("backoff_jitter_pct"),
                    "reason must cite the rejected knob: {reason}",
                );
            }
            other => panic!("expected InvalidRetryPolicy, got {other:?}"),
        }
    }

    #[test]
    fn retry_max_below_initial_rejected() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: zenoh_keyexpr
            retry:
              max_retries: 2
              initial_backoff_ms: 500
              max_backoff_ms: 100
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidRetryPolicy { reason, .. }) => {
                assert!(
                    reason.contains("max_backoff_ms"),
                    "reason must cite the rejected knob: {reason}",
                );
            }
            other => panic!("expected InvalidRetryPolicy, got {other:?}"),
        }
    }

    // ── §mesh-16.7 row 10 auth-policy parser tests ─────────────────────

    #[test]
    fn auth_section_absent_is_none() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: zenoh_keyexpr
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let machine = &cfg.topology["ecu1"].machines["brake"];
        let binding = machine
            .bindings
            .get(&TargetId::new("#motor").unwrap())
            .unwrap();
        assert!(
            binding.auth.is_none(),
            "absent auth section must deserialize as None (opt-in gate — §16.7 row 10)"
        );
    }

    #[test]
    fn auth_zenoh_with_valid_fingerprint_parses() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: zenoh_keyexpr
            auth:
              required: true
              peer_fingerprint: "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let machine = &cfg.topology["ecu1"].machines["brake"];
        let binding = machine
            .bindings
            .get(&TargetId::new("#motor").unwrap())
            .unwrap();
        let a = binding.auth.as_ref().expect("auth must be Some");
        assert!(a.required);
        assert_eq!(
            a.peer_fingerprint.as_deref(),
            Some("sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"),
        );
        assert!(a.sd_denied_classifies_as_unauthorized.is_none());
    }

    #[test]
    fn auth_someip_with_sd_denied_flag_parses() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: someip
            auth:
              required: true
              sd_denied_classifies_as_unauthorized: true
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let machine = &cfg.topology["ecu1"].machines["brake"];
        let binding = machine
            .bindings
            .get(&TargetId::new("#motor").unwrap())
            .unwrap();
        let a = binding.auth.as_ref().expect("auth must be Some");
        assert!(a.required);
        assert_eq!(a.sd_denied_classifies_as_unauthorized, Some(true));
        assert!(a.peer_fingerprint.is_none());
    }

    #[test]
    fn auth_zenoh_required_without_fingerprint_rejected() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: zenoh_keyexpr
            auth:
              required: true
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidAuthPolicy { reason, .. }) => {
                assert!(
                    reason.contains("peer_fingerprint"),
                    "reason must cite the missing knob: {reason}",
                );
            }
            other => panic!("expected InvalidAuthPolicy, got {other:?}"),
        }
    }

    #[test]
    fn auth_zenoh_malformed_fingerprint_rejected() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: zenoh_keyexpr
            auth:
              required: true
              peer_fingerprint: "sha256:NOTHEX"
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidAuthPolicy { reason, .. }) => {
                assert!(
                    reason.contains("hex"),
                    "reason must cite the malformed hex: {reason}",
                );
            }
            other => panic!("expected InvalidAuthPolicy, got {other:?}"),
        }
    }

    #[test]
    fn auth_someip_required_without_flag_rejected() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: someip
            auth:
              required: true
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidAuthPolicy { reason, .. }) => {
                assert!(
                    reason.contains("sd_denied_classifies_as_unauthorized"),
                    "reason must cite the missing flag: {reason}",
                );
            }
            other => panic!("expected InvalidAuthPolicy, got {other:?}"),
        }
    }

    #[test]
    fn auth_custom_tcp_rejected() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: custom_tcp
            auth:
              required: true
              peer_fingerprint: "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidAuthPolicy { reason, .. }) => {
                assert!(
                    reason.contains("custom_tcp") && reason.contains("row 10"),
                    "reason must cite the transport rejection: {reason}",
                );
            }
            other => panic!("expected InvalidAuthPolicy, got {other:?}"),
        }
    }

    #[test]
    fn auth_zenoh_fingerprint_with_required_false_rejected() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: zenoh_keyexpr
            auth:
              required: false
              peer_fingerprint: "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidAuthPolicy { reason, .. }) => {
                assert!(
                    reason.contains("required: false"),
                    "reason must cite the ignored field placement: {reason}",
                );
            }
            other => panic!("expected InvalidAuthPolicy, got {other:?}"),
        }
    }

    #[test]
    fn outbound_buffer_zero_capacity_rejected() {
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        outbound_buffer:
          max_pending_per_target: 0
"#;
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidOutboundBuffer { machine, reason }) => {
                assert_eq!(machine, "brake");
                assert!(
                    reason.contains("max_pending_per_target"),
                    "reason: {reason}",
                );
                assert!(
                    reason.contains("1"),
                    "reason must cite the floor MIN_OUTBOUND_BUFFER_MAX_PENDING = 1: {reason}",
                );
            }
            other => panic!("expected InvalidOutboundBuffer, got {other:?}"),
        }
    }

    // ── SCE_MESH.md §mesh-14.6 responder set ────────────────────────
    //
    // Every arm below builds the same two-machine topology and varies
    // only the `reply_from:` value, so a failure names the rule that
    // broke rather than a fixture difference.
    fn reply_from_yaml(transport: &str, reply_from_clause: &str) -> String {
        format!(
            r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#alpha":
            transport: {transport}
            service: alpha_svc
{reply_from_clause}
      alpha:
        source: alpha.scxml
      broker:
        source: broker.scxml
"##
        )
    }

    #[test]
    fn reply_from_absent_keeps_the_same_target_default() {
        // The safe default must not require an opt-out.
        parse_deploy_str(&reply_from_yaml("someip", "")).expect("absent reply_from must parse");
    }

    #[test]
    fn reply_from_naming_only_its_own_target_is_accepted_everywhere() {
        // Writing the default out explicitly does not widen the set, so
        // it stays legal even on a transport that cannot cross targets.
        parse_deploy_str(&reply_from_yaml(
            "zenoh_keyexpr",
            "            reply_from: [\"#alpha\"]",
        ))
        .expect("self-only reply_from must parse on any transport");
    }

    #[test]
    fn reply_from_empty_list_rejected() {
        match parse_deploy_str(&reply_from_yaml("someip", "            reply_from: []")) {
            Err(DeployError::InvalidReplyFrom {
                machine,
                binding,
                reason,
            }) => {
                assert_eq!(machine, "brake");
                assert_eq!(binding, "#alpha");
                assert!(reason.contains("empty"), "reason: {reason}");
            }
            other => panic!("expected InvalidReplyFrom, got {other:?}"),
        }
    }

    #[test]
    fn reply_from_unknown_machine_rejected() {
        match parse_deploy_str(&reply_from_yaml(
            "someip",
            "            reply_from: [\"#alpha\", \"#ghost\"]",
        )) {
            Err(DeployError::InvalidReplyFrom { reason, .. }) => {
                assert!(
                    reason.contains("ghost"),
                    "reason must name the miss: {reason}"
                );
            }
            other => panic!("expected InvalidReplyFrom, got {other:?}"),
        }
    }

    #[test]
    fn reply_from_member_without_hash_rejected() {
        // `alpha` and `#alpha` must not both be accepted: the gate
        // compares against the binding key, which always carries `#`.
        match parse_deploy_str(&reply_from_yaml(
            "someip",
            "            reply_from: [\"alpha\"]",
        )) {
            Err(DeployError::InvalidReplyFrom { reason, .. }) => {
                assert!(
                    reason.contains("#alpha"),
                    "reason must show the fix: {reason}"
                );
            }
            other => panic!("expected InvalidReplyFrom, got {other:?}"),
        }
    }

    #[test]
    fn reply_from_wider_set_accepted_on_someip() {
        parse_deploy_str(&reply_from_yaml(
            "someip",
            "            reply_from: [\"#alpha\", \"#broker\"]",
        ))
        .expect("someip correlates through pending_rpcs_, so a wider set is realisable");
    }

    #[test]
    fn reply_from_wider_set_rejected_on_zenoh() {
        // `session.get` binds the reply closure to one target's KeyExpr,
        // so a wider set could never be exercised — reject at parse time
        // rather than generating a router that silently ignores it.
        match parse_deploy_str(&reply_from_yaml(
            "zenoh_keyexpr",
            "            reply_from: [\"#alpha\", \"#broker\"]",
        )) {
            Err(DeployError::CrossTargetReplyNotSupported {
                machine,
                binding,
                transport,
            }) => {
                assert_eq!(machine, "brake");
                assert_eq!(binding, "#alpha");
                assert_eq!(transport, "zenoh_keyexpr");
            }
            other => panic!("expected CrossTargetReplyNotSupported, got {other:?}"),
        }
    }

    #[test]
    fn discovery_block_absent_is_ok() {
        // No `discovery:` key — validator must pass.
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
"#;
        parse_deploy_str(yaml).expect("parse");
    }

    #[test]
    fn discovery_block_with_keys_rejected() {
        // Authored §mesh-4.3 example-shaped block — rejected per §mesh-3.3 and
        // §mesh-13 rejection of `discovery.mode: static | dynamic`.
        let yaml = r#"
version: "1.0"
discovery:
  mode: dynamic
  resolution:
    strategy: priority
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
"#;
        match parse_deploy_str(yaml) {
            Err(DeployError::DiscoveryNotSupported { content_kind }) => {
                assert_eq!(
                    content_kind, "object with keys [mode, resolution]",
                    "content_kind must enumerate observed top-level keys",
                );
            }
            other => panic!("expected DiscoveryNotSupported, got {other:?}"),
        }
    }

    #[test]
    fn discovery_empty_map_rejected() {
        // An empty `discovery: {}` map is still Some(Value::Mapping(_)); §mesh-3.3
        // rejects the existence of the block, not its contents, so the
        // validator fires here too. Covers the "author sketched the key
        // but did not fill it in" shape.
        let yaml = r#"
version: "1.0"
discovery: {}
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
"#;
        match parse_deploy_str(yaml) {
            Err(DeployError::DiscoveryNotSupported { content_kind }) => {
                assert_eq!(content_kind, "empty object");
            }
            other => panic!("expected DiscoveryNotSupported, got {other:?}"),
        }
    }

    #[test]
    fn discovery_null_treated_as_absent() {
        // `discovery: null` deserialises to `Option::None`, so the
        // validator leaves it alone. This is intentional — `null` is
        // indistinguishable from absence at the YAML level, and
        // rejecting both under one diagnostic would force authors to
        // delete the key in every downstream template they copy from.
        let yaml = r#"
version: "1.0"
discovery: ~
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
"#;
        parse_deploy_str(yaml).expect("null discovery must parse");
    }

    #[test]
    fn outbound_buffer_unknown_field_rejected() {
        // Typo: `max_pendng_per_target` — deny_unknown_fields must fire.
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        outbound_buffer:
          max_pendng_per_target: 64
"#;
        let err = parse_deploy_str(yaml).unwrap_err();
        assert!(matches!(err, DeployError::Yaml { .. }));
    }

    #[test]
    fn server_response_deadline_absent_is_default_none() {
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      motor:
        source: motor.scxml
        server:
          transport: zenoh_keyexpr
          key: "sce/motor"
"#;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let machine = &cfg.topology["ecu1"].machines["motor"];
        let server = machine.server.as_ref().expect("server");
        assert!(
            server.response_deadline_ms.is_none(),
            "absent knob must deserialize as None (opt-in gate)"
        );
    }

    #[test]
    fn server_response_deadline_on_zenoh_parses() {
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      motor:
        source: motor.scxml
        server:
          transport: zenoh_keyexpr
          key: "sce/motor"
          response_deadline_ms: 500
"#;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let machine = &cfg.topology["ecu1"].machines["motor"];
        let server = machine.server.as_ref().expect("server");
        assert_eq!(
            server.response_deadline_ms,
            Some(500),
            "explicit knob must propagate the value verbatim"
        );
    }

    #[test]
    fn server_response_deadline_on_someip_parses() {
        // The knob is transport-neutral: SOME/IP parks inbound requests
        // in `pending_server_requests_` exactly as zenoh parks queries
        // in `pending_server_queries_`, and both leak when the engine
        // never emits the paired response. What differs is the notice
        // on expiry (MT_ERROR / E_TIMEOUT here, a silent drop there),
        // which the transport registry records — not whether the
        // deadline can be armed at all.
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      motor:
        source: motor.scxml
        server:
          transport: someip
          service: motor_control
          response_deadline_ms: 500
"#;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let machine = &cfg.topology["ecu1"].machines["motor"];
        let server = machine.server.as_ref().expect("server");
        assert_eq!(
            server.response_deadline_ms,
            Some(500),
            "someip must accept the knob — its server arm realises the deadline"
        );
    }

    #[test]
    fn server_response_deadline_on_unrealised_transport_rejected() {
        // `local` dispatches in-process: the reply leg runs on the
        // caller's own stack, so there is no parked request handle for a
        // deadline to release. The registry dimension says
        // `Unsupported`, and the validator reads it rather than
        // hardcoding a transport name.
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      motor:
        source: motor.scxml
        server:
          transport: local
          response_deadline_ms: 500
"#;
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidServerResponseDeadline { machine, reason }) => {
                assert_eq!(machine, "motor");
                assert!(
                    reason.contains("local"),
                    "reason must cite the declared transport: {reason}"
                );
                // The alternatives are enumerated from the registry, so
                // every arm that realises the knob is named — a prose
                // list that had drifted would fail here rather than ship
                // a diagnostic pointing at the wrong set.
                for realised in ["someip", "zenoh_keyexpr", "custom_tcp", "dds"] {
                    assert!(
                        reason.contains(realised),
                        "reason must name `{realised}`, which DOES realise the knob: {reason}"
                    );
                }
            }
            other => panic!("expected InvalidServerResponseDeadline, got {other:?}"),
        }
    }

    #[test]
    fn server_response_deadline_accepted_on_custom_tcp_and_dds() {
        // The acceptance half of the rejection above. Without it, a
        // regression that flipped either registry entry back to
        // `Unsupported` would still leave the negative test green — it
        // only ever asserts that *some* transport is refused.
        for (transport, extra) in [("custom_tcp", ""), ("dds", "\n          topic: SceMotor")] {
            let yaml = format!(
                r#"
version: "1.0"
topology:
  ecu1:
    machines:
      motor:
        source: motor.scxml
        server:
          transport: {transport}
          response_deadline_ms: 500{extra}
"#
            );
            let parsed = parse_deploy_str(&yaml)
                .unwrap_or_else(|e| panic!("{transport} must accept the knob: {e:?}"));
            let server = parsed.topology["ecu1"].machines["motor"]
                .server
                .as_ref()
                .expect("server section");
            assert_eq!(
                server.response_deadline_ms,
                Some(500),
                "{transport}: the declared value must survive parsing"
            );
        }
    }

    #[test]
    fn server_response_deadline_below_floor_rejected() {
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      motor:
        source: motor.scxml
        server:
          transport: zenoh_keyexpr
          key: "sce/motor"
          response_deadline_ms: 5
"#;
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidServerResponseDeadline { machine, reason }) => {
                assert_eq!(machine, "motor");
                assert!(
                    reason.contains("response_deadline_ms"),
                    "reason must cite the knob: {reason}"
                );
                assert!(
                    reason.contains("10"),
                    "reason must cite the floor: {reason}"
                );
            }
            other => panic!("expected InvalidServerResponseDeadline, got {other:?}"),
        }
    }

    #[test]
    fn server_response_deadline_floor_applies_to_someip_too() {
        // The floor is a property of engine macrostep latency, not of a
        // transport. Both rejection paths must reach a someip server —
        // otherwise widening the transport arm would have quietly
        // widened the value arm as well.
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      motor:
        source: motor.scxml
        server:
          transport: someip
          service: motor_control
          response_deadline_ms: 5
"#;
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidServerResponseDeadline { machine, reason }) => {
                assert_eq!(machine, "motor");
                assert!(
                    reason.contains("10"),
                    "reason must cite the floor: {reason}"
                );
            }
            other => panic!("expected InvalidServerResponseDeadline, got {other:?}"),
        }
    }

    #[test]
    fn ordering_timings_nyquist_violation_rejected() {
        // tick_period_ms == gap_timeout_ms — the buffer can drift up to
        // an entire window before tick observes the gap. Rejected so the
        // recovery latency bound `gap_timeout + tick_period` always
        // implies tick fires at least once during a single gap.
        let yaml = r#"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        ordering:
          gap_timeout_ms: 100
          tick_period_ms: 100
"#;
        match parse_deploy_str(yaml) {
            Err(DeployError::InvalidOrderingTimings { reason, .. }) => {
                assert!(reason.contains("strictly less"), "reason: {reason}");
            }
            other => panic!("expected InvalidOrderingTimings, got {other:?}"),
        }
    }

    // ── SCE Mesh §mesh-14.4 binding pool ──────────────────────────

    #[test]
    fn pool_placeholder_grammar_unbalanced_brace_rejected() {
        let reason = extract_placeholders("sce/player/{id").unwrap_err();
        assert!(reason.contains("unbalanced '{'"), "reason: {reason}");
    }

    #[test]
    fn pool_placeholder_grammar_empty_name_rejected() {
        let reason = extract_placeholders("sce/player/{}").unwrap_err();
        assert!(reason.contains("empty placeholder"), "reason: {reason}");
    }

    #[test]
    fn pool_placeholder_grammar_extracts_name_list() {
        let names = extract_placeholders("sce/{room}/{id}/chat").unwrap();
        assert_eq!(names, vec!["room".to_string(), "id".to_string()]);
    }

    #[test]
    fn pool_placeholder_on_shm_rejected() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#logger":
            transport: shm
            shm_channel: "ch-{id}"
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PoolNotSupportedByTransport {
                machine,
                binding,
                transport,
                realised_transports,
            }) => {
                assert_eq!(machine, "brake");
                assert_eq!(binding, "#logger");
                assert_eq!(transport, "shm");
                // Registry-derived repair advice: the rejected transport
                // can never appear in its own alternatives, which is the
                // failure mode a hand-maintained prose list has.
                assert_eq!(
                    realised_transports,
                    crate::mesh::transport::pool_alternatives()
                );
                assert!(!realised_transports.contains("'shm'"));
            }
            other => panic!("expected PoolNotSupportedByTransport, got {other:?}"),
        }
    }

    #[test]
    fn pool_someip_instance_from_without_instances_rejected() {
        // `instance_from:` requested a pool but the matching
        // `instances:` list is missing; vsomeip cannot enumerate.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#player":
            transport: someip
            service: player_service
            method: handle_request
            instance_from: id
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PoolMissingMemberList {
                machine,
                binding,
                transport,
                expected_field,
            }) => {
                assert_eq!(machine, "brake");
                assert_eq!(binding, "#player");
                assert_eq!(transport, "someip");
                // Carrier-derived: SOME/IP members are typed instance
                // ids, so the key demanded here is `instances:` — the
                // same rejection on DDS demands `members:`.
                assert_eq!(expected_field, "instances");
            }
            other => panic!("expected PoolMissingMemberList, got {other:?}"),
        }
    }

    #[test]
    fn pool_someip_empty_instances_list_rejected() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#player":
            transport: someip
            service: player_service
            method: handle_request
            instance_from: id
            instances: []
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PoolEmptyMemberList {
                machine,
                binding,
                declared_field,
            }) => {
                assert_eq!(machine, "brake");
                assert_eq!(binding, "#player");
                assert_eq!(declared_field, "instances");
            }
            other => panic!("expected PoolEmptyMemberList, got {other:?}"),
        }
    }

    #[test]
    fn pool_someip_with_brace_placeholder_rejected() {
        // SOME/IP bindings express runtime instance selection via
        // `instance_from:`, not `{name}` placeholders — the
        // instance_id is a typed uint16_t, not a string carrier.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#player":
            transport: someip
            service: player_service
            method: handle_request
            instances: [1, 2, 3]
            key: "unused-{id}"
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PoolBindingFieldNotSupported {
                machine,
                binding,
                transport,
                declared_field,
                expected_mechanism,
            }) => {
                assert_eq!(machine, "brake");
                assert_eq!(binding, "#player");
                assert_eq!(transport, "someip");
                // A `{name}` embed is a declaration too — written inside
                // the address rather than as its own key, but the same
                // mistake as `instances:` on a string carrier. One code
                // covers the whole carrier-mismatch axis so the four
                // shapes of it cannot drift apart in their advice.
                assert_eq!(declared_field, "{name} placeholder");
                assert!(
                    expected_mechanism
                        .as_deref()
                        .is_some_and(|m| m.contains("instance_from") && m.contains("instances")),
                    "the repair must steer the author to the typed-instance carrier's syntax"
                );
            }
            other => panic!("expected PoolBindingFieldNotSupported, got {other:?}"),
        }
    }

    #[test]
    fn pool_instance_from_on_string_carrier_rejected() {
        // `instance_from:` is the typed-instance carrier's selector; a
        // transport whose members are string segments has no
        // `set_instance` argument to pass it to.
        //
        // The rejection is `PoolBindingFieldNotSupported`, not
        // `PoolNotSupportedByTransport`: Zenoh *does* support pools, and
        // a code that says otherwise sends the author to change
        // transport when the actual repair is to write the other
        // carrier's syntax. The message names that syntax by asking the
        // registry, so a carrier landing moves this advice with it.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      zenoh_keyexpr:
        mode: peer
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#player":
            transport: zenoh_keyexpr
            key: "sce/player/x"
            instance_from: id
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PoolBindingFieldNotSupported {
                machine,
                binding,
                transport,
                declared_field,
                expected_mechanism,
            }) => {
                assert_eq!(machine, "brake");
                assert_eq!(binding, "#player");
                assert_eq!(transport, "zenoh_keyexpr");
                assert_eq!(declared_field, "instance_from");
                // Present, not absent: the repair is a rewrite on this
                // transport, not a move to another one.
                assert_eq!(
                    expected_mechanism.as_deref(),
                    crate::mesh::transport::lookup("zenoh_keyexpr")
                        .unwrap()
                        .pool_member_carrier
                        .selection_mechanism()
                );
            }
            other => panic!("expected PoolBindingFieldNotSupported, got {other:?}"),
        }
    }

    #[test]
    fn pool_dds_bounded_string_accepted() {
        // The canonical DDS pool shape, and the one that makes the two
        // registry axes provably independent: it shares a shape with
        // SOME/IP (Bounded) and a carrier with Zenoh (StringSegment), so
        // a validator that folded the axes into one would have to reject
        // it. Accepting it is the positive half of that claim; the
        // rejections below are the negative half.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      dds:
        domain_id: 42
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#sensor":
            transport: dds
            topic: "SceSensors/{corner}/Data"
            members: [front_left, rear]
"##;
        let cfg = parse_deploy_str(yaml).expect("dds bounded pool must parse");
        let binding = cfg.topology["ecu1"].machines["brake"]
            .bindings
            .get(&TargetId::new("#sensor").expect("non-empty target id"))
            .expect("#sensor binding");
        assert_eq!(
            binding.members.as_ref().map(|m| m.len()),
            Some(2),
            "the declared member set must reach the config"
        );
        assert!(
            binding.instances.is_none(),
            "a string-segment carrier must not populate the typed-instance field"
        );
    }

    #[test]
    fn pool_dds_without_members_rejected() {
        // Bounded means the set is known at build time. Without it,
        // codegen would have to create an endpoint at invoke time —
        // exactly the writer whose first sample a VOLATILE writer drops
        // with no error.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      dds:
        domain_id: 42
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#sensor":
            transport: dds
            topic: "SceSensors/{corner}/Data"
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PoolMissingMemberList {
                machine,
                binding,
                transport,
                expected_field,
            }) => {
                assert_eq!(machine, "brake");
                assert_eq!(binding, "#sensor");
                assert_eq!(transport, "dds");
                // The carrier decides the key: `members:` here, where
                // the same rejection on SOME/IP demands `instances:`.
                // A shared code that named one key for both would be
                // wrong for one of them.
                assert_eq!(expected_field, "members");
            }
            other => panic!("expected PoolMissingMemberList, got {other:?}"),
        }
    }

    #[test]
    fn pool_dds_multi_placeholder_rejected() {
        // A bounded member list enumerates the values of ONE
        // placeholder. Two would make the member set a cartesian
        // product the list cannot express, and codegen would have to
        // guess which factor it holds.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      dds:
        domain_id: 42
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#sensor":
            transport: dds
            topic: "Sce/{axle}/{corner}/Data"
            members: [front_left, rear]
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PoolInvalidPlaceholder { reason, .. }) => {
                assert!(
                    reason.contains("axle") && reason.contains("corner"),
                    "the rejection must name the placeholders it found, got: {reason}"
                );
            }
            other => panic!("expected PoolInvalidPlaceholder, got {other:?}"),
        }
    }

    #[test]
    fn stray_instances_on_string_carrier_rejected() {
        // Found by measurement, not by review: before the carrier axis
        // landed, `instances: [1, 2]` on a Zenoh binding parsed, was
        // stored on the config, and reached no consumer at all. Nothing
        // read it and nothing said so, which is indistinguishable from
        // a pool that took effect — the author would have shipped
        // believing the binding was bounded.
        //
        // Zenoh, not shm, on purpose: this transport HAS a pool, so the
        // rejection is about the carrier's key rather than about pool
        // support, and a gate that only checked "does this transport
        // pool at all" would let it through.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      zenoh_keyexpr:
        mode: peer
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#player":
            transport: zenoh_keyexpr
            key: "sce/player"
            instances: [1, 2]
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PoolBindingFieldNotSupported {
                machine,
                binding,
                transport,
                declared_field,
                expected_mechanism,
            }) => {
                assert_eq!(machine, "brake");
                assert_eq!(binding, "#player");
                assert_eq!(transport, "zenoh_keyexpr");
                assert_eq!(declared_field, "instances");
                assert!(
                    expected_mechanism
                        .as_deref()
                        .is_some_and(|m| m.contains("members")),
                    "the repair must name the key this carrier does read"
                );
            }
            other => panic!("expected PoolBindingFieldNotSupported, got {other:?}"),
        }
    }

    #[test]
    fn stray_members_on_typed_instance_carrier_rejected() {
        // The mirror image, so the gate is not one-directional: a
        // SOME/IP binding enumerating string members is the same
        // mistake written the other way round.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#player":
            transport: someip
            service: player_service
            method: handle_request
            members: [front_left]
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PoolBindingFieldNotSupported {
                declared_field,
                expected_mechanism,
                ..
            }) => {
                assert_eq!(declared_field, "members");
                assert!(
                    expected_mechanism
                        .as_deref()
                        .is_some_and(|m| m.contains("instances")),
                    "the repair must name the typed-instance carrier's key"
                );
            }
            other => panic!("expected PoolBindingFieldNotSupported, got {other:?}"),
        }
    }

    #[test]
    fn stray_member_list_on_poolless_transport_rejected() {
        // A transport with no pool at all gets the other repair: there
        // is no key to rewrite to, so `expected_mechanism` is absent and
        // the prose says "move the binding".
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#logger":
            transport: shm
            shm_channel: "ch"
            members: [a, b]
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PoolBindingFieldNotSupported {
                transport,
                declared_field,
                expected_mechanism,
                ..
            }) => {
                assert_eq!(transport, "shm");
                assert_eq!(declared_field, "members");
                assert!(
                    expected_mechanism.is_none(),
                    "a transport with no pool has no alternative key to offer"
                );
            }
            other => panic!("expected PoolBindingFieldNotSupported, got {other:?}"),
        }
    }

    #[test]
    fn pool_with_outbound_buffer_rejected() {
        // §14.4 + §10.10. Before this gate the pair parsed and codegen
        // emitted `declare_publisher(zenoh::KeyExpr("sce/player/{id}"))`
        // — a publisher pinned to the UNSUBSTITUTED address, whose
        // matching status therefore never fires, so every send buffered
        // until it aged out. The author sees two features that both
        // parsed.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      zenoh_keyexpr:
        mode: peer
    machines:
      brake:
        source: brake.scxml
        outbound_buffer:
          max_pending_per_target: 8
        bindings:
          "#player":
            transport: zenoh_keyexpr
            key: "sce/player/{id}"
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PoolDispatchWithoutMember {
                binding,
                transport,
                feature,
                ..
            }) => {
                assert_eq!(binding, "#player");
                assert_eq!(transport, "zenoh_keyexpr");
                assert_eq!(feature, "outbound_buffer");
            }
            other => panic!("expected PoolDispatchWithoutMember, got {other:?}"),
        }
    }

    #[test]
    fn pool_on_unbuffered_transport_keeps_outbound_buffer() {
        // The gate is registry-driven, not "any pool anywhere on the
        // machine". DDS declares `buffers_outbound: false` — the
        // template emits no buffer members for it — so a DDS pool
        // alongside a buffered SOME/IP binding is a deployment the
        // generator can honour in full, and rejecting it would lock out
        // a legal topology to make the diagnostic simpler.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      dds:
        domain_id: 42
      someip:
        config: vsomeip.json
        application_name: brake_app
    machines:
      brake:
        source: brake.scxml
        outbound_buffer:
          max_pending_per_target: 8
        bindings:
          "#sensor":
            transport: dds
            topic: "SceSensors/{corner}/Data"
            members: [front_left, rear]
          "#motor":
            transport: someip
            service: motor_service
            method: activate
"##;
        assert!(
            parse_deploy_str(yaml).is_ok(),
            "a pool on a transport the buffer does not instrument must stay legal"
        );
    }

    #[test]
    fn pool_with_machine_lifetime_subscription_rejected() {
        // A pool binding named as the source of a machine-lifetime
        // subscription. The init()-time subscribe is built by the
        // router, not by an author `<send>`, so it carries no `<param>`
        // and no member can be resolved. Before this gate it reached
        // `route_send` with the unresolved binding address and attached
        // a reader to it.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      zenoh_keyexpr:
        mode: peer
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#player":
            transport: zenoh_keyexpr
            key: "sce/player/{id}"
        subscriptions:
          - event: event.notification.status
            source: "#player"
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PoolDispatchWithoutMember {
                binding, feature, ..
            }) => {
                assert_eq!(binding, "#player");
                assert_eq!(feature, "subscriptions");
            }
            other => panic!("expected PoolDispatchWithoutMember, got {other:?}"),
        }
    }

    #[test]
    fn subscription_on_a_sibling_binding_leaves_the_pool_alone() {
        // The subscription conflict is matched per binding, not per
        // machine: a pool on `#player` says nothing about a subscription
        // whose source is the non-pool `#chassis`. A machine-wide test
        // would reject this, which is a legal deployment.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      zenoh_keyexpr:
        mode: peer
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#player":
            transport: zenoh_keyexpr
            key: "sce/player/{id}"
          "#chassis":
            transport: zenoh_keyexpr
            key: "sce/chassis/state"
        subscriptions:
          - event: event.notification.status
            source: "#chassis"
"##;
        assert!(
            parse_deploy_str(yaml).is_ok(),
            "a subscription on a sibling non-pool binding must stay legal"
        );
    }

    #[test]
    fn pool_dds_empty_members_rejected() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      dds:
        domain_id: 42
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#sensor":
            transport: dds
            topic: "SceSensors/{corner}/Data"
            members: []
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PoolEmptyMemberList { declared_field, .. }) => {
                assert_eq!(declared_field, "members");
            }
            other => panic!("expected PoolEmptyMemberList, got {other:?}"),
        }
    }

    #[test]
    fn pool_someip_with_instance_from_and_instances_accepted() {
        // The canonical SOME/IP client pool shape: `instance_from:`
        // names the <param>, `instances:` pre-declares the finite set.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#player":
            transport: someip
            service: player_service
            method: handle_request
            instance_from: id
            instances: [1, 2, 3, 100, 101]
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let binding = cfg.topology["ecu1"].machines["brake"]
            .bindings
            .iter()
            .find(|(k, _)| k.as_str() == "#player")
            .expect("binding")
            .1;
        assert_eq!(binding.instance_from.as_deref(), Some("id"));
        assert_eq!(binding.instances.as_ref().unwrap().len(), 5);
    }

    #[test]
    fn server_pool_accepted_on_someip() {
        // SCE_MESH.md §mesh-14.4 (Gap 7): SOME/IP is the
        // sole transport whose native routing distinguishes inbound by
        // peer identity (instance_id in vsomeip's message header), so
        // it is the only transport for which multi-instance server pool
        // has a well-defined inbound dispatch shape. The parse layer
        // accepts `server.instances:` when the registry flag
        // `supports_multi_instance_server` is `true`; downstream stages
        // (topology carry + codegen per-instance emit) consume the list.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      someip:
        config: vsomeip.json
        application_name: motor_app
    machines:
      motor:
        source: motor.scxml
        server:
          transport: someip
          service: motor_service
          instances: [1, 2]
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let server = cfg.topology["ecu1"].machines["motor"]
            .server
            .as_ref()
            .expect("server");
        assert_eq!(server.instances.as_ref().map(|v| v.len()), Some(2));
    }

    #[test]
    fn server_pool_rejected_on_zenoh() {
        // `supports_multi_instance_server` is `false` for Zenoh — a
        // KeyExpr is not a peer identity, so multi-instance server
        // hosting has no transport-layer distinguisher. Diagnostic
        // names the offending transport so authors can read the
        // per-transport policy without consulting the spec.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      zenoh_keyexpr:
        mode: peer
    machines:
      motor:
        source: motor.scxml
        server:
          transport: zenoh_keyexpr
          key: "sce/motor"
          instances: [1, 2]
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::ServerPoolNotSupported { machine, transport }) => {
                assert_eq!(machine, "motor");
                assert_eq!(transport, "zenoh_keyexpr");
            }
            other => panic!(
                "expected ServerPoolNotSupported with transport=zenoh_keyexpr, got {other:?}"
            ),
        }
    }

    #[test]
    fn pool_zenoh_placeholder_accepted_at_parse_time() {
        // Zenoh `{id}` placeholder is accepted; the codegen-time
        // substitution threads through TargetContext.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      zenoh_keyexpr:
        mode: peer
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#player":
            transport: zenoh_keyexpr
            key: "sce/player/{id}"
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let brake = &cfg.topology["ecu1"].machines["brake"];
        let binding = brake
            .bindings
            .iter()
            .find(|(k, _)| k.as_str() == "#player")
            .expect("binding")
            .1;
        assert_eq!(binding.transport, "zenoh_keyexpr");
    }

    #[test]
    fn pool_without_placeholder_unchanged_behaviour() {
        // A deploy.yaml without placeholders is accepted exactly as before
        // — the placeholder machinery is purely additive.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      zenoh_keyexpr:
        mode: peer
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: zenoh_keyexpr
            key: "sce/motor"
"##;
        parse_deploy_str(yaml).expect("parse");
    }

    // SCE_MESH.md §mesh-14 rules 6-10 — partitions schema coverage. Each
    // test pins one rejection shape via its structured DeployError
    // variant so golden snapshots do not drift on message tweaks.

    #[test]
    fn partitions_happy_path_two_regions_one_device() {
        // Positive fixture: one machine, two parallel regions, two
        // partitions. No SCXML is consulted — rules 7-10 operate on
        // the deploy.yaml structure alone, so this exercises the happy
        // path for the schema without requiring an analyzer phase.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings: {}

partitions:
  brake_main:
    device: ecu1
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: watchdog }
  brake_worker:
    device: ecu1
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: executor }
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let parts = cfg.partitions.expect("partitions present");
        assert_eq!(parts.len(), 2);
        assert!(parts.get("brake_main").is_some());
        assert!(parts.get("brake_worker").is_some());
    }

    #[test]
    fn reject_duplicate_partition_name_rule6() {
        // Rule 6 — two `partitions.<name>:` entries with the same
        // name. BTreeMap typed parse would silently dedupe; the
        // custom PartitionMap visitor rejects via a sentinel-tagged
        // error that parse_deploy_str lifts to a structured diagnostic.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings: {}

partitions:
  brake_main:
    device: ecu1
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: watchdog }
  brake_main:
    device: ecu1
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: executor }
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PartitionDuplicateName { name }) => {
                assert_eq!(name, "brake_main");
            }
            other => panic!("expected PartitionDuplicateName, got {other:?}"),
        }
    }

    #[test]
    fn reject_multi_device_partition_rule7() {
        // Rule 7 — the partition's `machines:` list spans more than
        // one device. A partition is one process on one device.
        let yaml = r##"
version: "1.0"
topology:
  ecu_a:
    machines:
      brake:
        source: brake.scxml
        bindings: {}
  ecu_b:
    machines:
      motor:
        source: motor.scxml
        bindings: {}

partitions:
  cross_part:
    machines: [brake, motor]
    contains:
      parallel_regions:
        - { machine: brake, region: watchdog }
        - { machine: motor, region: drive }
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PartitionMultiDevice { partition, devices }) => {
                assert_eq!(partition, "cross_part");
                let mut ds = devices;
                ds.sort();
                assert_eq!(ds, vec!["ecu_a".to_string(), "ecu_b".to_string()]);
            }
            other => panic!("expected PartitionMultiDevice, got {other:?}"),
        }
    }

    #[test]
    fn reject_unit_in_two_partitions_rule8() {
        // Rule 8 — one `(machine, region)` unit listed under two
        // partitions. Each orthogonal unit belongs to exactly one
        // partition; analyzer never silently picks.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings: {}

partitions:
  part_a:
    device: ecu1
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: shared }
  part_b:
    device: ecu1
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: shared }
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PartitionUnitDuplicate { unit, partitions }) => {
                assert_eq!(unit, "parallel_region:brake/shared");
                let mut ps = partitions;
                ps.sort();
                assert_eq!(ps, vec!["part_a".to_string(), "part_b".to_string()]);
            }
            other => panic!("expected PartitionUnitDuplicate, got {other:?}"),
        }
    }

    #[test]
    fn reject_contains_references_unlisted_machine_rule9() {
        // Rule 9 — `contains:` entry references a machine that the
        // partition's `machines:` does not list. A partition cannot
        // reach into another partition's address space.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings: {}
      motor:
        source: motor.scxml
        bindings: {}

partitions:
  brake_only:
    device: ecu1
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: motor, region: drive }
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PartitionMachineNotListed { partition, machine }) => {
                assert_eq!(partition, "brake_only");
                assert_eq!(machine, "motor");
            }
            other => panic!("expected PartitionMachineNotListed, got {other:?}"),
        }
    }

    #[test]
    fn reject_empty_partition_rule10() {
        // Rule 10 — empty `contains:` block. An empty partition has
        // no runtime purpose and usually indicates a copy-paste error.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings: {}

partitions:
  empty_part:
    device: ecu1
    machines: [brake]
    contains:
      parallel_regions: []
      invokes: []
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PartitionEmpty { partition }) => {
                assert_eq!(partition, "empty_part");
            }
            other => panic!("expected PartitionEmpty, got {other:?}"),
        }
    }

    #[test]
    fn reject_pool_machine_listed_in_partition() {
        // SCE_MESH.md §mesh-14.4 × §mesh-14 — a SOME/IP pool machine declares
        // `server.instances:` (pool = one router, N sessions, one
        // process). The moment any partition's `machines:` lists the
        // pool, the author is requesting a per-partition split that
        // deploy.yaml does not define. The fixture pairs a pooled
        // `motor` (instances: [1, 2]) with a partition that both
        // lists and owns a unit from it; the parser must reject.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      someip:
        config: vsomeip.json
    machines:
      motor:
        source: motor.scxml
        bindings: {}
        server:
          transport: someip
          service: motor_svc
          instances: [1, 2]

partitions:
  motor_region_a:
    device: ecu1
    machines: [motor]
    contains:
      parallel_regions:
        - { machine: motor, region: drive }
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PartitionPoolMachine { machine, partition }) => {
                assert_eq!(machine, "motor");
                assert_eq!(partition, "motor_region_a");
            }
            other => panic!("expected PartitionPoolMachine, got {other:?}"),
        }
    }

    #[test]
    fn pool_machine_without_partition_listing_passes() {
        // Regression guard — a SOME/IP pool machine that appears in no
        // partition must parse (§mesh-14.4 pool + absent partitioning is
        // the canonical single-process pool shape).
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    transports:
      someip:
        config: vsomeip.json
    machines:
      motor:
        source: motor.scxml
        bindings: {}
        server:
          transport: someip
          service: motor_svc
          instances: [1, 2]
      brake:
        source: brake.scxml
        bindings: {}

partitions:
  brake_default:
    device: ecu1
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: monitor }
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        assert!(cfg.partitions.is_some());
        let motor = &cfg.topology["ecu1"].machines["motor"];
        assert!(
            motor
                .server
                .as_ref()
                .and_then(|s| s.instances.as_ref())
                .is_some(),
            "motor must retain its pool declaration",
        );
    }

    #[test]
    fn non_pool_machine_in_partition_passes() {
        // Regression guard — a non-pool machine listed in a partition
        // must parse under the partition baseline rules alone; the Gap I
        // check is load-bearing only for pool machines.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings: {}

partitions:
  brake_part:
    device: ecu1
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: monitor }
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        assert!(cfg.partitions.is_some());
    }

    #[test]
    fn accept_partition_transport_binding_shm() {
        // §mesh-14 L2729-2730 — `shm` is the canonical same-machine IPC
        // transport. Schema must accept it end-to-end without
        // diagnostic noise.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings: {}

partitions:
  brake_main:
    device: ecu1
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: watchdog }
    transport_binding: shm
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let part = cfg.partitions.expect("partitions present");
        assert_eq!(
            part.get("brake_main").unwrap().transport_binding.as_deref(),
            Some("shm")
        );
    }

    #[test]
    fn accept_partition_transport_binding_custom_tcp() {
        // §mesh-14 L2730 "kind tcp/shm" — the `tcp` half is `custom_tcp`
        // (§mesh-16.8.3 reference transport).
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings: {}

partitions:
  brake_main:
    device: ecu1
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: watchdog }
    transport_binding: custom_tcp
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let part = cfg.partitions.expect("partitions present");
        assert_eq!(
            part.get("brake_main").unwrap().transport_binding.as_deref(),
            Some("custom_tcp")
        );
    }

    #[test]
    fn reject_partition_transport_binding_unknown() {
        // Unknown transport name — `iceoryx2` is not in the registry.
        // §mesh-14 L2729-2730 accepts only registry-known transports whose
        // `supports_inter_partition_ipc` is true.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings: {}

partitions:
  brake_main:
    device: ecu1
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: watchdog }
    transport_binding: iceoryx2
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PartitionTransportBindingUnsupported {
                partition,
                transport,
                failure,
            }) => {
                assert_eq!(partition, "brake_main");
                assert_eq!(transport, "iceoryx2");
                // Structural assertion: the unknown-name path must
                // carry the registry list so the message template can
                // interpolate it without a back-reference.
                match failure {
                    PartitionTransportBindingFailure::Unknown { known_names } => {
                        assert!(
                            !known_names.is_empty(),
                            "known_names must carry the registry list"
                        );
                    }
                    PartitionTransportBindingFailure::Incapable { .. } => {
                        panic!("unknown transport must take the Unknown arm, not Incapable");
                    }
                }
            }
            other => panic!("expected PartitionTransportBindingUnsupported, got {other:?}"),
        }
    }

    #[test]
    fn reject_partition_transport_binding_local() {
        // `local` is intra-process direct dispatch; it cannot cross
        // the OS process boundary `partitions:` defines. §mesh-14 L2729
        // requires same-machine IPC, not intra-process dispatch.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings: {}

partitions:
  brake_main:
    device: ecu1
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: watchdog }
    transport_binding: local
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PartitionTransportBindingUnsupported {
                partition,
                transport,
                failure,
            }) => {
                assert_eq!(partition, "brake_main");
                assert_eq!(transport, "local");
                // Structural assertion: the incapable-transport path
                // carries the same transport name the outer variant
                // holds, kept for Display byte-equivalence.
                match failure {
                    PartitionTransportBindingFailure::Incapable { transport: t } => {
                        assert_eq!(t, "local");
                    }
                    PartitionTransportBindingFailure::Unknown { .. } => {
                        panic!("registered-but-incapable transport must take the Incapable arm");
                    }
                }
            }
            other => panic!("expected PartitionTransportBindingUnsupported, got {other:?}"),
        }
    }

    #[test]
    fn reject_partition_transport_binding_someip() {
        // SOME/IP is inter-machine middleware routed through the
        // vsomeip daemon; not the direct same-machine IPC channel
        // §mesh-14 L2729 intends.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings: {}

partitions:
  brake_main:
    device: ecu1
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: watchdog }
    transport_binding: someip
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PartitionTransportBindingUnsupported {
                partition,
                transport,
                ..
            }) => {
                assert_eq!(partition, "brake_main");
                assert_eq!(transport, "someip");
            }
            other => panic!("expected PartitionTransportBindingUnsupported, got {other:?}"),
        }
    }

    #[test]
    fn reject_partition_transport_binding_zenoh() {
        // Zenoh is an inter-machine routing fabric; not the direct
        // same-machine IPC channel §mesh-14 L2729 intends.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings: {}

partitions:
  brake_main:
    device: ecu1
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: watchdog }
    transport_binding: zenoh_keyexpr
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PartitionTransportBindingUnsupported {
                partition,
                transport,
                ..
            }) => {
                assert_eq!(partition, "brake_main");
                assert_eq!(transport, "zenoh_keyexpr");
            }
            other => panic!("expected PartitionTransportBindingUnsupported, got {other:?}"),
        }
    }

    #[test]
    fn accept_partition_barrier_timeout_positive() {
        // §mesh-14 L2731-2732 — finite positive values are accepted; the
        // runtime consumer (§mesh-16.5) interprets them against the
        // partition's <parallel> root hosting status.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings: {}

partitions:
  brake_main:
    device: ecu1
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: watchdog }
    barrier_timeout_ms: 5000
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let part = cfg.partitions.expect("partitions present");
        assert_eq!(
            part.get("brake_main").unwrap().barrier_timeout_ms,
            Some(5000)
        );
    }

    #[test]
    fn accept_partition_barrier_timeout_absent_is_infinity() {
        // Field omission ⇒ None ⇒ W3C normative default (infinity)
        // per §mesh-14 L2732. Regression guard: the knob must stay
        // optional, and absent must deserialize as None (not 0).
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings: {}

partitions:
  brake_main:
    device: ecu1
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: watchdog }
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let part = cfg.partitions.expect("partitions present");
        assert_eq!(part.get("brake_main").unwrap().barrier_timeout_ms, None);
    }

    #[test]
    fn reject_partition_barrier_timeout_zero() {
        // §mesh-16.5 barrier timeout: zero would fire before the first
        // region can report `ParallelRegionDone`, unconditionally
        // raising `error.communication / PARALLEL_BARRIER_TIMEOUT`.
        // The knob exists to bound hangs, not to convert every
        // barrier into an error.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings: {}

partitions:
  brake_main:
    device: ecu1
    machines: [brake]
    contains:
      parallel_regions:
        - { machine: brake, region: watchdog }
    barrier_timeout_ms: 0
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PartitionBarrierTimeoutInvalid {
                partition,
                value,
                reason,
            }) => {
                assert_eq!(partition, "brake_main");
                assert_eq!(value, 0);
                assert!(reason.contains("§16.5"));
            }
            other => panic!("expected PartitionBarrierTimeoutInvalid, got {other:?}"),
        }
    }

    #[test]
    fn partitions_absent_is_normal_monolith() {
        // Regression guard — the absence of `partitions:` must parse
        // identically to every in-tree deploy.yaml. No validator is
        // allowed to fire on `None`.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings: {}
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        assert!(cfg.partitions.is_none());
    }

    // ── §mesh-9.6.6 rule 3 explicit override carve-out ─────────────

    /// Author overrides a synth machine's partition by adding it to
    /// `topology.*.machines` with a source that matches the parser's
    /// sibling emission. Because the bare stem before
    /// `__sce_synth_invoke__` is an actually-declared parent machine,
    /// `validate_synth_invoke_infix` treats the entry as an explicit
    /// override and admits the deploy.
    #[test]
    fn synth_infix_admitted_when_parent_is_declared() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      parent:
        source: parent.scxml
      parent__sce_synth_invoke__inv0:
        source: parent__sce_synth_invoke__inv0.scxml
"##;
        let cfg = parse_deploy_str(yaml).expect("explicit override must parse");
        assert!(cfg
            .topology
            .get("ecu1")
            .unwrap()
            .machines
            .contains_key("parent__sce_synth_invoke__inv0"));
    }

    /// Infix-bearing id with no matching parent is still a typo —
    /// rejection preserved so authors cannot accidentally shadow a
    /// future synth with a hand-authored name.
    #[test]
    fn synth_infix_rejected_when_no_matching_parent() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      typo__sce_synth_invoke__orphan:
        source: typo__sce_synth_invoke__orphan.scxml
"##;
        let err = parse_deploy_str(yaml).expect_err("infix without parent must reject");
        match err {
            crate::mesh::error::DeployError::PartitionSynthInfixCollision { machine } => {
                assert_eq!(machine, "typo__sce_synth_invoke__orphan");
            }
            other => panic!("expected PartitionSynthInfixCollision, got {other:?}"),
        }
    }

    // ── §mesh-9.6 Session 4c legacy validator tests removed under RFC F.X-1.
    //    The counter scheme is collision-free by construction; the
    //    `someip_service_id_*` tests below cover the F.X-1 rejection
    //    shapes (overflow / pin-out-of-range / pin-vs-pin collision).

    /// The 4-machine fixture set used across `tests/mesh` (parent /
    /// worker / motor / brake) must accept under the F.X-1 hybrid
    /// allocator: lex-sorted counter assigns brake=0x8100, motor=0x8101,
    /// parent=0x8102, worker=0x8103 (all distinct, well under the
    /// 128-slot ceiling). Accept regardless of which machine declares
    /// the outbound binding to whom — the §mesh-9.6 participant union is
    /// `{parent, worker, motor, brake}` and the counter assignment is
    /// collision-free by construction.
    #[test]
    fn someip_collision_free_set_accepted() {
        let yaml = r##"
version: "1.0"
topology:
  ecu_a:
    machines:
      parent:
        source: parent.scxml
        bindings:
          "#worker":
            transport: someip
  ecu_b:
    machines:
      worker:
        source: worker.scxml
        bindings:
          "#motor":
            transport: someip
  ecu_c:
    machines:
      motor:
        source: motor.scxml
        bindings:
          "#brake":
            transport: someip
  ecu_d:
    machines:
      brake:
        source: brake.scxml
"##;
        let cfg = parse_deploy_str(yaml).expect("collision-free 4-machine set must accept");
        // Sanity: the participant set is exactly the four declared machines.
        assert_eq!(cfg.topology.len(), 4);
    }

    /// Single §mesh-9.6 someip participant (one machine references one peer)
    /// has participant-set size 2, so the validator does run; but the
    /// two pinned names parent/worker hash to distinct service IDs. To
    /// exercise the literal "single-participant short-circuit", we use
    /// a deploy with no someip bindings at all: the participant set is
    /// empty, the validator's `< 2` early return fires, and the
    /// deployment is accepted.
    #[test]
    fn no_someip_bindings_short_circuits_collision_check() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: zenoh_keyexpr
      motor:
        source: motor.scxml
"##;
        parse_deploy_str(yaml)
            .expect("zero §9.6 someip participants must short-circuit collision check");
    }

    // ── RFC F.X-1: hybrid (counter + author-pin) service ID validator ──

    #[test]
    fn someip_service_id_pin_yaml_string_form_parses() {
        // Quoted hex string form: explicit, YAML-version-independent.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        someip_service_id: "0x8105"
        bindings:
          "#worker":
            transport: someip
      worker:
        source: worker.scxml
"##;
        let cfg = parse_deploy_str(yaml).expect("string-form pin must parse");
        let machine = &cfg.topology["ecu1"].machines["brake"];
        assert_eq!(machine.someip_service_id, Some(0x8105));
    }

    #[test]
    fn someip_service_id_pin_yaml_int_form_parses() {
        // Raw decimal integer — equivalent to the string form, accepted
        // for ergonomics where authors prefer numeric YAML values.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        someip_service_id: 33029
        bindings:
          "#worker":
            transport: someip
      worker:
        source: worker.scxml
"##;
        let cfg = parse_deploy_str(yaml).expect("int-form pin must parse");
        let machine = &cfg.topology["ecu1"].machines["brake"];
        assert_eq!(machine.someip_service_id, Some(33029)); // 0x8105
    }

    #[test]
    fn someip_service_id_pin_yaml_bare_decimal_string_rejected() {
        // `"8105"` is ambiguous (could be intended as 8105 decimal or
        // 0x8105 hex). The deserializer rejects bare hex strings — author
        // must either use the integer form or the explicit `0x` prefix.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        someip_service_id: "8105"
        bindings:
          "#worker":
            transport: someip
      worker:
        source: worker.scxml
"##;
        let result = parse_deploy_str(yaml);
        match result {
            Err(DeployError::Yaml {
                message: reason, ..
            }) => {
                assert!(
                    reason.contains("must start with `0x`"),
                    "bare-string rejection must explain the prefix requirement: {reason}"
                );
            }
            other => panic!("expected Yaml error, got {other:?}"),
        }
    }

    #[test]
    fn someip_service_id_pin_in_range_accepted() {
        // Pin inside [0x8100, 0x817F] — must round-trip through the
        // hybrid validator without rejection.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        someip_service_id: "0x817F"
        bindings:
          "#worker":
            transport: someip
      worker:
        source: worker.scxml
"##;
        parse_deploy_str(yaml).expect("ceiling-edge pin must be accepted");
    }

    #[test]
    fn someip_service_id_pin_above_range_rejected() {
        // 0x8180 is the F.X-3 region-liveness range floor — out-of-range
        // for invoke pins.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        someip_service_id: "0x8180"
        bindings:
          "#worker":
            transport: someip
      worker:
        source: worker.scxml
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::SomeipScxmlInvokeServiceIdPinOutOfRange {
                machine,
                pinned_id,
                range_lo,
                range_hi,
            }) => {
                assert_eq!(machine, "brake");
                assert_eq!(pinned_id, 0x8180);
                assert_eq!(range_lo, 0x8100);
                assert_eq!(range_hi, 0x817F);
            }
            other => panic!("expected SomeipScxmlInvokeServiceIdPinOutOfRange, got {other:?}"),
        }
    }

    #[test]
    fn someip_service_id_pin_below_range_rejected() {
        // 0x80FF is one below the SCE-reserved range floor — collides
        // with OEM-owned [0x0000, 0x80FF] space.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        someip_service_id: "0x80FF"
        bindings:
          "#worker":
            transport: someip
      worker:
        source: worker.scxml
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::SomeipScxmlInvokeServiceIdPinOutOfRange {
                machine,
                pinned_id,
                ..
            }) => {
                assert_eq!(machine, "brake");
                assert_eq!(pinned_id, 0x80FF);
            }
            other => panic!("expected SomeipScxmlInvokeServiceIdPinOutOfRange, got {other:?}"),
        }
    }

    #[test]
    fn someip_service_id_pin_collision_rejected() {
        // Two participating machines pin the same value — author error,
        // operator must repick one pin.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        someip_service_id: "0x8105"
        bindings:
          "#worker":
            transport: someip
      worker:
        source: worker.scxml
        someip_service_id: "0x8105"
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::SomeipScxmlInvokeServiceIdPinCollision {
                machines,
                pinned_id,
            }) => {
                assert_eq!(pinned_id, 0x8105);
                // BTreeMap lex order: brake < worker.
                assert_eq!(machines, vec!["brake".to_string(), "worker".to_string()]);
            }
            other => panic!("expected SomeipScxmlInvokeServiceIdPinCollision, got {other:?}"),
        }
    }

    #[test]
    fn someip_service_id_pin_on_non_participant_silently_ignored() {
        // A machine with `someip_service_id:` but no SOMEIP binding is not
        // a §mesh-9.6 invoke participant. The pin carries no meaning and the
        // validator silently ignores it — matching the participant
        // projection of the legacy collision validator. The participant
        // projection (zero participants here) keeps the validator from
        // surfacing a "pin on non-participant" rejection that would
        // duplicate upstream binding-shape checks.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        someip_service_id: "0x8180"
"##;
        // 0x8180 would be out-of-range for an invoke participant, but
        // brake is not a participant (no SOMEIP binding). Accept.
        parse_deploy_str(yaml).expect("non-participant pin must be silently ignored");
    }

    // ── §mesh-14 / RFC §synth-5-K item A2 — per-machine platform/scheduler/memory ──

    #[test]
    fn platform_mcu_with_baremetal_parses() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      mcu_node:
        source: mcu.scxml
        platform:
          class: mcu
          os: bare_metal
          has_dcache: true
          dcache_line_size: 32
          has_speculative_prefetch: false
          core_count: 1
"##;
        let cfg = parse_deploy_str(yaml).expect("mcu+bare_metal must parse");
        let machine = cfg
            .topology
            .get("ecu1")
            .and_then(|d| d.machines.get("mcu_node"))
            .expect("machine present");
        let platform = machine.platform.as_ref().expect("platform parsed");
        assert_eq!(platform.class, PlatformClass::Mcu);
        assert_eq!(platform.os, OsKind::BareMetal);
        assert_eq!(platform.has_dcache, Some(true));
        assert_eq!(platform.dcache_line_size, Some(32));
        assert_eq!(platform.has_speculative_prefetch, Some(false));
        assert_eq!(platform.core_count, Some(1));
    }

    #[test]
    fn platform_ap_with_linux_parses() {
        let yaml = r##"
version: "1.0"
topology:
  host:
    machines:
      ap_node:
        source: ap.scxml
        platform:
          class: ap
          os: linux
"##;
        let cfg = parse_deploy_str(yaml).expect("ap+linux must parse");
        let platform = cfg
            .topology
            .get("host")
            .and_then(|d| d.machines.get("ap_node"))
            .and_then(|m| m.platform.as_ref())
            .expect("platform parsed");
        assert_eq!(platform.class, PlatformClass::Ap);
        assert_eq!(platform.os, OsKind::Linux);
    }

    /// docs/adr/0166, D6: a deployment holds the names the generator makes up
    /// to C11's limit where a machine of it says
    /// `platform.strict_c99_identifiers: true`, and only there.
    #[test]
    fn a_machine_that_asks_for_strict_identifiers_holds_the_deployment_to_them() {
        let strict = r##"
version: "1.0"
topology:
  host:
    machines:
      ap_node:
        source: ap.scxml
        platform:
          class: ap
          os: linux
          strict_c99_identifiers: true
"##;
        let held = |yaml: &str| {
            parse_deploy_str(yaml)
                .expect("the deployment parses")
                .holds_strict_identifiers()
        };
        assert!(held(strict));
        assert!(!held(&strict.replace(
            "strict_c99_identifiers: true",
            "strict_c99_identifiers: false"
        )));
        assert!(!held(
            &strict.replace("          strict_c99_identifiers: true\n", "")
        ));
    }

    /// docs/adr/0086, section 16.11: a build script that names no class builds
    /// for the class of Cargo's target, a microcontroller where the target has
    /// no system or an RTOS, and an application processor everywhere else.
    #[test]
    fn a_target_with_no_system_or_an_rtos_is_a_microcontroller() {
        for os in ["none", "espidf", "nuttx", "rtems", "solid_asp3"] {
            assert_eq!(
                PlatformClass::of_target_os(os),
                PlatformClass::Mcu,
                "target_os {os}"
            );
        }
        for os in [
            "linux", "macos", "windows", "freebsd", "nto", "android", "unknown",
        ] {
            assert_eq!(
                PlatformClass::of_target_os(os),
                PlatformClass::Ap,
                "target_os {os}"
            );
        }
    }

    /// docs/adr/0086, section 16.11: a platform states the stack its threads
    /// are given in bytes, which is absent where it states none, and is never
    /// zero.
    #[test]
    fn a_platform_states_the_stack_its_threads_are_given() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      small:
        source: small.scxml
        platform:
          class: ap
          os: linux
          stack_budget: 131072
"##;
        let budget = |yaml: &str| {
            let cfg = parse_deploy_str(yaml).expect("the deployment parses");
            cfg.device_for_machine("small")
                .and_then(|device| device.machines.get("small"))
                .and_then(|machine| machine.platform.as_ref())
                .expect("the machine has a platform")
                .stack_budget
                .map(std::num::NonZeroU64::get)
        };
        assert_eq!(budget(yaml), Some(131_072));
        assert_eq!(
            budget(&yaml.replace("          stack_budget: 131072\n", "")),
            None
        );
        assert!(
            parse_deploy_str(&yaml.replace("131072", "0")).is_err(),
            "a stack of no bytes is refused"
        );
    }

    #[test]
    fn platform_class_os_mismatch_mcu_linux_rejected() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      bad:
        source: bad.scxml
        platform:
          class: mcu
          os: linux
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PlatformClassOsMismatch { machine, class, os }) => {
                assert_eq!(machine, "bad");
                assert_eq!(class, "mcu");
                assert_eq!(os, "linux");
            }
            other => panic!("expected PlatformClassOsMismatch, got {other:?}"),
        }
    }

    #[test]
    fn platform_class_os_mismatch_ap_baremetal_rejected() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      bad:
        source: bad.scxml
        platform:
          class: ap
          os: bare_metal
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::PlatformClassOsMismatch { class, os, .. }) => {
                assert_eq!(class, "ap");
                assert_eq!(os, "bare_metal");
            }
            other => panic!("expected PlatformClassOsMismatch, got {other:?}"),
        }
    }

    #[test]
    fn scheduler_cooperative_with_budget_parses() {
        // The required-when-cooperative set: stack budget,
        // slot budget, keepalive jitter budget (§synth-5-K).
        // All three must be present for the cooperative
        // arm to parse without error.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      worker:
        source: worker.scxml
        scheduler:
          kind: cooperative
          worker_stack_budget: 4096
          worker_slot_budget_us: 200
          keepalive_jitter_budget_us: 5000
"##;
        let cfg = parse_deploy_str(yaml).expect("cooperative+budget must parse");
        let sched = cfg
            .topology
            .get("ecu1")
            .and_then(|d| d.machines.get("worker"))
            .and_then(|m| m.scheduler.as_ref())
            .expect("scheduler parsed");
        assert_eq!(sched.kind, SchedulerKind::Cooperative);
        assert_eq!(sched.worker_stack_budget, Some(4096));
        assert_eq!(sched.worker_slot_budget_us, Some(200));
        assert_eq!(sched.keepalive_jitter_budget_us, Some(5000));
    }

    #[test]
    fn scheduler_cooperative_without_budget_rejected() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      worker:
        source: worker.scxml
        scheduler:
          kind: cooperative
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::SchedulerCooperativeMissingStackBudget { machine }) => {
                assert_eq!(machine, "worker");
            }
            other => panic!("expected SchedulerCooperativeMissingStackBudget, got {other:?}"),
        }
    }

    #[test]
    fn scheduler_tokio_without_budget_parses() {
        // Only `kind: cooperative` requires worker_stack_budget; tokio / rt
        // inherit host runtime stack defaults.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      worker:
        source: worker.scxml
        scheduler:
          kind: tokio
"##;
        let cfg = parse_deploy_str(yaml).expect("tokio without budget must parse");
        let sched = cfg
            .topology
            .get("ecu1")
            .and_then(|d| d.machines.get("worker"))
            .and_then(|m| m.scheduler.as_ref())
            .expect("scheduler parsed");
        assert_eq!(sched.kind, SchedulerKind::Tokio);
        assert_eq!(sched.worker_stack_budget, None);
    }

    #[test]
    fn memory_sram_and_dma_parses() {
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      mcu_node:
        source: mcu.scxml
        memory:
          sram_regions:
            dtcm:
              base: 0x20000000
              size: 65536
              attr: [fast, nocache]
            sram1:
              base: 0x08000000
              size: 524288
              attr: [dma_coherent, cacheable]
          dma_channels: [DW0_CH0, DW0_CH1]
"##;
        let cfg = parse_deploy_str(yaml).expect("memory section must parse");
        let mem = cfg
            .topology
            .get("ecu1")
            .and_then(|d| d.machines.get("mcu_node"))
            .and_then(|m| m.memory.as_ref())
            .expect("memory parsed");
        assert_eq!(mem.sram_regions.len(), 2);
        let dtcm = mem.sram_regions.get("dtcm").expect("dtcm region");
        assert_eq!(dtcm.base, 0x20000000);
        assert_eq!(dtcm.size, 65536);
        assert_eq!(dtcm.attr, vec!["fast".to_string(), "nocache".to_string()]);
        assert_eq!(mem.dma_channels.len(), 2);
        assert_eq!(mem.dma_channels[0], "DW0_CH0");
    }

    #[test]
    fn machine_without_platform_section_parses_unclassified() {
        // The §mesh-14 sections are all optional; absence ⇒ no classification.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      bare:
        source: bare.scxml
"##;
        let cfg = parse_deploy_str(yaml).expect("absent platform/scheduler/memory must parse");
        let machine = cfg
            .topology
            .get("ecu1")
            .and_then(|d| d.machines.get("bare"))
            .expect("machine present");
        assert!(machine.platform.is_none());
        assert!(machine.scheduler.is_none());
        assert!(machine.memory.is_none());
    }

    // ── SCE Protocol-Synthesis RFC §synth-5-E stage_pool field ────────────────────
    //
    // These cover the deploy.yaml side of the cross-schema reference
    // surface. The transport-mismatch path is exercised at parse time
    // through `parse_deploy_str`; the cross-ref paths
    // (`StagePoolNotDeclared`, `StagePoolWrongKind`) live in
    // [`validate_stage_pool_references`] which is invoked separately
    // by callers that have already assembled the
    // `ForgePoolRegistry`. Both surfaces are unit-tested here so the
    // diagnostic plumbing stays exercised even before the η' codegen
    // atomic begins consuming the field.

    #[test]
    fn stage_pool_field_default_absent() {
        // An ordinary mesh RPC binding without `stage_pool:` parses
        // unchanged; the field defaults to `None` and the diagnostic
        // plumbing stays inert.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: custom_tcp
            connect: "127.0.0.1:9001"
"##;
        let cfg = parse_deploy_str(yaml).expect("parse");
        let brake = &cfg.topology["ecu1"].machines["brake"];
        let binding = &brake.bindings[&TargetId::new("#motor").unwrap()];
        assert!(binding.stage_pool.is_none());
    }

    #[test]
    fn stage_pool_on_unsupported_transport_rejected() {
        // Today no mesh RPC transport is in
        // `TRANSPORTS_SUPPORTING_STAGE_POOL`, so any present
        // `stage_pool:` raises `StagePoolTransportMismatch` — this is
        // the canonical fail-loud rejection.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      mcu_node:
        source: mcu.scxml
        bindings:
          "#sub":
            transport: zenoh_keyexpr
            stage_pool: rx_pool_sram1
"##;
        match parse_deploy_str(yaml) {
            Err(DeployError::StagePoolTransportMismatch {
                machine,
                binding,
                stage_pool,
                transport,
            }) => {
                assert_eq!(machine, "mcu_node");
                assert_eq!(binding, "#sub");
                assert_eq!(stage_pool, "rx_pool_sram1");
                assert_eq!(transport, "zenoh_keyexpr");
            }
            other => panic!("expected StagePoolTransportMismatch, got {other:?}"),
        }
    }

    #[test]
    fn stage_pool_field_parses_when_unused() {
        // The `stage_pool:` rejection happens in
        // `validate_stage_pool_transport`; if no binding declares it,
        // the validator is a no-op even with the empty supported list.
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      brake:
        source: brake.scxml
"##;
        parse_deploy_str(yaml).expect("absent stage_pool ⇒ pass");
    }

    #[test]
    fn stage_pool_cross_ref_not_declared_emits_candidates() {
        // Cross-ref happy/sad: with a synthetic supported-transport
        // list (production const is currently empty until η' codegen
        // wires real transports) and an empty registry, the
        // unresolved name surfaces as
        // `StagePoolNotDeclared`. The candidate list rides
        // `Fix::ReplaceOneOf` and is sorted (registry contract).
        use crate::forge::pool_registry::{ForgePoolKind, ForgePoolRegistry};
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      mcu_node:
        source: mcu.scxml
        bindings:
          "#sub":
            transport: zenoh_keyexpr
            stage_pool: rx_pool_sram1
"##;
        let cfg: DeployConfig = serde_yaml_ng::from_str(yaml).expect("YAML parses");
        // Registry seeded with one alternate name so `Fix::ReplaceOneOf`
        // candidate list is non-trivial.
        let mut registry = ForgePoolRegistry::new();
        registry.record("scout_rx_pool", ForgePoolKind::BufferPool);
        match validate_stage_pool_references_with(&cfg, &registry, &["zenoh_keyexpr"]) {
            Err(DeployError::StagePoolNotDeclared {
                machine,
                binding,
                stage_pool,
                candidates,
            }) => {
                assert_eq!(machine, "mcu_node");
                assert_eq!(binding, "#sub");
                assert_eq!(stage_pool, "rx_pool_sram1");
                assert_eq!(candidates, vec!["scout_rx_pool".to_string()]);
            }
            other => panic!("expected StagePoolNotDeclared, got {other:?}"),
        }
    }

    #[test]
    fn stage_pool_cross_ref_resolves_when_registered() {
        // Happy path: registry has the referenced buffer-pool name,
        // validator returns Ok(()).
        use crate::forge::pool_registry::{ForgePoolKind, ForgePoolRegistry};
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      mcu_node:
        source: mcu.scxml
        bindings:
          "#sub":
            transport: zenoh_keyexpr
            stage_pool: rx_pool_sram1
"##;
        let cfg: DeployConfig = serde_yaml_ng::from_str(yaml).expect("YAML parses");
        let mut registry = ForgePoolRegistry::new();
        registry.record("rx_pool_sram1", ForgePoolKind::BufferPool);
        validate_stage_pool_references_with(&cfg, &registry, &["zenoh_keyexpr"])
            .expect("registered name resolves cleanly");
    }

    #[test]
    fn stage_pool_references_validator_skips_unsupported_transport() {
        // The cross-ref validator defensively skips bindings whose
        // transport is not in the supported list — those are already
        // rejected by `validate_stage_pool_transport`, and re-raising
        // here would produce a duplicate diagnostic. The skip is the
        // co-pass invariant: the two validators run in either order
        // without colliding.
        //
        // Construction path: deserialize the deploy YAML directly via
        // serde_yaml_ng (bypasses `parse_deploy_str` and its
        // transport-gate validator), then call the cross-ref
        // validator in isolation. This is the only way to reach the
        // skip arm today — every supported transport entry is
        // forward-looking until the η' codegen atomic populates the
        // list.
        use crate::forge::pool_registry::ForgePoolRegistry;
        let yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      mcu_node:
        source: mcu.scxml
        bindings:
          "#sub":
            transport: zenoh_keyexpr
            stage_pool: rx_pool_sram1
"##;
        let cfg: DeployConfig =
            serde_yaml_ng::from_str(yaml).expect("YAML parses without invoking validators");
        let registry = ForgePoolRegistry::new();
        // Empty registry + unsupported transport ⇒ defensive skip,
        // not a duplicate diagnostic.
        validate_stage_pool_references(&cfg, &registry)
            .expect("co-pass invariant: cross-ref skips when transport gate already rejected");
    }

    /// The machine `calendar` with `lines` added to its entry.
    fn configured(lines: &str) -> String {
        format!(
            r#"
version: "1.0"
topology:
  cloud:
    machines:
      calendar:
        source: calendar.scxml
{lines}"#
        )
    }

    /// docs/adr/0109, D12: a machine's values are written under it, any value
    /// of YAML as the author wrote it, or named by the file the host reads.
    #[test]
    fn a_machine_takes_its_configuration_written_or_from_a_file() {
        let cfg = parse_deploy_str(&configured(
            "        config:\n          limits: { max_rows: 200, label: main }\n          hosts: [a.example, b.example]",
        ))
        .expect("parse");
        let entry = &cfg.topology["cloud"].machines["calendar"];
        let config = entry.config.as_ref().expect("written");
        assert_eq!(
            config.keys().map(String::as_str).collect::<Vec<_>>(),
            ["hosts", "limits"]
        );
        assert!(config["hosts"].is_sequence());
        assert!(entry.config_file.is_none());

        let cfg = parse_deploy_str(&configured(
            "        config_file: /etc/calendar/config.json",
        ))
        .expect("parse");
        let entry = &cfg.topology["cloud"].machines["calendar"];
        assert_eq!(
            entry.config_file.as_deref(),
            Some("/etc/calendar/config.json")
        );
        assert!(entry.config.is_none());

        // Neither: a machine that reads no configuration, or one whose
        // document the generation holds to the values it declares.
        let cfg = parse_deploy_str(&configured("")).expect("parse");
        let entry = &cfg.topology["cloud"].machines["calendar"];
        assert!(entry.config.is_none() && entry.config_file.is_none());
    }

    /// A machine's values come from one source, and a file is named by a path.
    #[test]
    fn a_configuration_of_two_sources_or_of_no_file_is_refused() {
        for (lines, said) in [
            (
                "        config: { limit: 1 }\n        config_file: config.json",
                "both `config:` and `config_file:`",
            ),
            ("        config_file: \"  \"", "names no file"),
        ] {
            match parse_deploy_str(&configured(lines)) {
                Err(DeployError::ConfigInvalid {
                    machine,
                    place,
                    reason,
                    ..
                }) => {
                    assert_eq!(machine, "calendar");
                    assert_eq!(place, crate::mesh::error::ConfigSource::File);
                    assert!(reason.contains(said), "{reason}");
                }
                other => panic!("{lines}: expected ConfigInvalid, got {other:?}"),
            }
        }
    }

    /// A key the entry's schema does not know beside them is still refused by
    /// the schema: `deny_unknown_fields` closes the entry.
    #[test]
    fn a_misspelled_configuration_key_is_refused_by_the_schema() {
        assert!(matches!(
            parse_deploy_str(&configured("        configs: { limit: 1 }")),
            Err(DeployError::Yaml { .. })
        ));
    }
}

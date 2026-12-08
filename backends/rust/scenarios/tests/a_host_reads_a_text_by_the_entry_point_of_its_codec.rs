// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0208: a host reads a text by the entry point the unit of a text
// codec prints, `read`, in a workspace the host holds, into the value the units
// of the codec's types declare, through the one binder the unit prints: the
// binder a statechart's `<sce:lift codec>` reads the same text by
// (`scenarios/static_lift_version.json`). The host names no site and no plan;
// the codec is `sce-build/tests/fixtures/static_datamodel/codec_semver_text.scxml`,
// and every expected value below is derived from Semantic Versioning 2.0.0 and
// ADR 0163, D6, as the scenario's are.

use sce_forge_runtime::grammar::text::{longest_text, Code, Refusal};
use sce_forge_runtime::portable::Inline;
use sce_rust_scenarios::integration::static_datamodel::codec_semver_text::{
    read, workspace_bytes, Value, Workspace, PLAN,
};
use sce_rust_scenarios::integration::static_datamodel::union_semver_identifier::UnionSemverIdentifier;

/// What a refusal says: its code, its offset, the pointer to the place it
/// names, and the bound broken.
type Said = (Code, usize, String, Option<usize>);

fn said(refusal: Refusal<'_>) -> Said {
    (
        refusal.code(),
        refusal.offset(),
        refusal.pointer::<64, Inline>().as_str().to_string(),
        refusal.bound(),
    )
}

/// The version `text` is, read in a workspace that serves a text of up to 64
/// bytes, or what its refusal says.
fn version(text: &str) -> Result<Value<Inline>, Said> {
    let mut workspace = Workspace::<{ workspace_bytes(64) }>::new();
    read(text, &mut workspace).map_err(said)
}

/// A version with a pre-release and build metadata (items 9 and 10): `beta` is
/// an alphanumeric identifier, 2 a numeric one, each build identifier a text.
/// Turns red if the unit's binder writes a site elsewhere than the place its
/// steps lead, or `read` returns another value than the one it read into.
#[test]
fn a_host_reads_a_version_into_the_types_of_the_codecs_units() {
    let version = version("1.4.0-beta.2+build.7").expect("the grammar reads the version");
    assert_eq!((version.major, version.minor, version.patch), (1, 4, 0));
    let pre = version.pre.as_slice();
    assert_eq!(pre.len(), 2, "two pre-release identifiers");
    match &pre[0] {
        UnionSemverIdentifier::Alphanumeric(identifier) => {
            assert_eq!(identifier.text.as_str(), "beta");
        }
        UnionSemverIdentifier::Numeric(_) => panic!("`beta` is read as a number"),
    }
    match &pre[1] {
        UnionSemverIdentifier::Numeric(identifier) => assert_eq!(identifier.number, 2),
        UnionSemverIdentifier::Alphanumeric(_) => panic!("`2` is read as a word"),
    }
    let build: Vec<&str> = version
        .build
        .as_slice()
        .iter()
        .map(|identifier| identifier.as_str())
        .collect();
    assert_eq!(build, ["build", "7"]);
}

/// A text the grammar does not read is refused where the read stopped, naming
/// the place in the value it is at: a numeric identifier with a leading zero
/// in the list (item 9), and a numeric identifier past uint64 at its number,
/// inside the case of the union the list holds. Turns red if the entry point
/// answers another code, offset, place or bound than the lift's scenario keeps.
#[test]
fn a_host_is_told_where_a_text_is_refused() {
    assert_eq!(
        version("1.0.0-01").err(),
        Some((Code::Unexpected, 7, "/pre".to_string(), None))
    );
    assert_eq!(
        version("1.0.0-18446744073709551616").err(),
        Some((Code::OutOfRange, 6, "/pre/0/number".to_string(), None))
    );
}

/// A workspace sized for a text of 16 bytes reads every text its tables
/// serve, the longest at least 16, and refuses a longer one as too long at the
/// longest it serves, naming the whole value, before any byte is read. Turns
/// red if `read` reads past the caller's tables or refuses a text they serve.
#[test]
fn a_text_longer_than_the_hosts_workspace_serves_is_refused_as_too_long() {
    let mut workspace = Workspace::<{ workspace_bytes(16) }>::new();
    let longest = longest_text(workspace_bytes(16), PLAN.tabulated_states, PLAN.tabulated)
        .expect("the tables hold the empty text's");
    assert!(longest >= 16, "the tables serve a text of {longest} bytes");
    let fits: Value<Inline> = read("1.0.0", &mut workspace).expect("a text of 5 bytes fits");
    assert_eq!((fits.major, fits.minor, fits.patch), (1, 0, 0));
    let past = format!("1.0.0+{}", "b".repeat(longest));
    assert_eq!(
        read::<Inline, { workspace_bytes(16) }>(&past, &mut workspace)
            .map_err(said)
            .err(),
        Some((Code::TooLong, longest, String::new(), Some(longest)))
    );
}

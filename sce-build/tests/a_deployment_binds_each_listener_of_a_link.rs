// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A deployment gives an endpoint to each listener a link's document names
//! (docs/adr/0111, D1 as amended 2026-12-08): `machines.<m>.links.<l>.listeners`
//! maps each name to its endpoint, where the entry of a link that names none
//! writes one `bind`. An entry writes exactly one of the two, which is judged
//! where the deployment is read; the names are held to the link's document
//! where the deployment is held to its documents.

use std::collections::HashMap;

use sce_build::forge::model::{BackpressurePolicy, LinkClass, LinkInstances, LinkModel};
use sce_build::mesh::deploy::{parse_deploy_str, validate_link_listeners_cross_doc, DeployConfig};
use sce_build::mesh::deploy_marks::{DeployKeyPath, Mark};
use sce_build::mesh::error::{DeployError, LinkEndpointsWritten, MeshError};

/// A deployment of one machine, `door`, whose one link, `served`, has the
/// entry `entry`: its lines, each indented twelve columns. The link's key
/// stands on row 8 at column 11, and the entry's first line is row 9.
fn deployment(entry: &str) -> String {
    format!(
        "\
version: \"1.0\"
topology:
  mcu:
    machines:
      door:
        source: door.scxml
        links:
          served:
{entry}"
    )
}

/// The entry that binds the two listeners of `served`: `listeners` on row
/// 10 at column 13, `current` on row 11 and `legacy` on row 12, each at
/// column 15.
const BOTH_BOUND: &str = concat!(
    "            driver: lwip_tcp\n",
    "            listeners:\n",
    "              current: \"0.0.0.0:7447\"\n",
    "              legacy: \"0.0.0.0:7446\"\n",
);

/// The entry that binds `served` at one endpoint: `bind` on row 9.
const ONE_BIND: &str = concat!(
    "            bind: \"0.0.0.0:7447\"\n",
    "            driver: lwip_tcp\n",
);

/// A link document's model that names `listeners`, in that order. Only
/// `name` and the listeners are read by what is tested here.
fn link_naming(name: &str, listeners: &[&str]) -> LinkModel {
    LinkModel {
        name: name.to_string(),
        class: LinkClass::Tcp,
        framer: "test_framer".to_string(),
        framer_length: None,
        backpressure: BackpressurePolicy::Drop,
        inbound: vec![],
        outbound: vec![],
        rx_pool: None,
        tx_pool: None,
        stage_pool: None,
        accept_stage_copy_rate: false,
        tx: Default::default(),
        instances: LinkInstances {
            listeners: listeners.iter().map(|name| (*name).to_string()).collect(),
            ..Default::default()
        },
        source_location: None,
    }
}

/// The deployment `cfg` held to the one link document `link`.
fn held_to(cfg: &DeployConfig, link: &LinkModel) -> Result<(), Box<DeployError>> {
    let mut documents: HashMap<String, &LinkModel> = HashMap::new();
    documents.insert(link.name.clone(), link);
    validate_link_listeners_cross_doc(cfg, &documents).map_err(Box::new)
}

/// The entry `cfg` reads for `served`.
fn served(cfg: &DeployConfig) -> &sce_build::mesh::deploy::LinkConfig {
    cfg.topology
        .get("mcu")
        .and_then(|device| device.machines.get("door"))
        .and_then(|machine| machine.links.get("served"))
        .expect("the deployment declares the link")
}

/// Red when `LinkConfig::listeners` is not read from the key `listeners`, or
/// when `validate_links` asks an entry that writes `listeners` for a `bind`
/// too; and when `validate_link_listeners_cross_doc` refuses an entry that
/// binds exactly the names the document declares.
#[test]
fn an_entry_binds_each_listener_the_link_names_and_writes_no_bind() {
    let cfg = parse_deploy_str(&deployment(BOTH_BOUND)).expect("the deployment is accepted");
    let entry = served(&cfg);
    assert_eq!(entry.bind, None);
    assert_eq!(
        entry
            .listeners
            .iter()
            .map(|(name, endpoint)| (name.as_str(), endpoint.as_str()))
            .collect::<Vec<_>>(),
        vec![("current", "0.0.0.0:7447"), ("legacy", "0.0.0.0:7446")]
    );
    // The document's order is its own: the entry's names are a set.
    held_to(&cfg, &link_naming("served", &["legacy", "current"]))
        .expect("each listener the link names has its endpoint, and no other name has one");
}

/// Red when the entry of a link that names no listener is asked for
/// `listeners`: `bind` alone is what such an entry writes, as every entry
/// did.
#[test]
fn an_entry_of_a_link_that_names_no_listener_writes_its_one_bind() {
    let cfg = parse_deploy_str(&deployment(ONE_BIND)).expect("the deployment is accepted");
    let entry = served(&cfg);
    assert_eq!(entry.bind.as_deref(), Some("0.0.0.0:7447"));
    assert!(entry.listeners.is_empty());
    held_to(&cfg, &link_naming("served", &[])).expect("a link of no listener is bound at one");
}

/// Red when `validate_links` reads `(false, true)` of `bind` and
/// `listeners` as an entry that is bound, or when an empty `listeners` is
/// read as a key that binds something.
#[test]
fn an_entry_that_writes_neither_is_refused_where_the_deployment_is_read() {
    for entry in [
        "            driver: lwip_tcp\n",
        concat!(
            "            driver: lwip_tcp\n",
            "            listeners: {}\n",
        ),
    ] {
        let text = deployment(entry);
        let err = parse_deploy_str(&text).expect_err("the link is bound nowhere");
        let DeployError::LinkEndpointNotExactlyOne {
            machine,
            link_name,
            written,
        } = &err
        else {
            panic!("the entry writes neither key: {err:?}");
        };
        assert_eq!(
            (machine.as_str(), link_name.as_str(), *written),
            ("door", "served", LinkEndpointsWritten::Neither)
        );
        // No key of the two is written, so the refusal stands on the link.
        assert_eq!(err.mark_in(&text), Some(Mark { line: 8, col: 11 }));
        assert!(
            err.to_string()
                .contains("writes neither `bind` nor `listeners`"),
            "{err}"
        );
    }
}

/// Red when `validate_links` reads `(true, false)` as an entry that is
/// bound: the host would have two answers to where the link is accepted.
#[test]
fn an_entry_that_writes_both_is_refused_at_its_listeners() {
    let text = deployment(concat!(
        "            bind: \"0.0.0.0:7447\"\n",
        "            driver: lwip_tcp\n",
        "            listeners:\n",
        "              current: \"0.0.0.0:7448\"\n",
    ));
    let err = parse_deploy_str(&text).expect_err("the link is bound twice");
    let DeployError::LinkEndpointNotExactlyOne { written, .. } = &err else {
        panic!("the entry writes both keys: {err:?}");
    };
    assert_eq!(*written, LinkEndpointsWritten::Both);
    assert_eq!(
        err.key_path(),
        Some(DeployKeyPath::link("door", "served").key("listeners"))
    );
    // `listeners` is the record's `actual`, written on row 11.
    assert_eq!(err.mark_in(&text), Some(Mark { line: 11, col: 13 }));
    assert!(
        err.to_string()
            .contains("writes both `bind` and `listeners`"),
        "{err}"
    );
}

/// Red when `validate_link_listeners_cross_doc` does not look for each name
/// the document declares among the entry's: `legacy` has nowhere to be
/// accepted, and the deployment would pass.
#[test]
fn a_listener_the_link_names_with_no_endpoint_is_refused() {
    let text = deployment(concat!(
        "            driver: lwip_tcp\n",
        "            listeners:\n",
        "              current: \"0.0.0.0:7447\"\n",
    ));
    let cfg = parse_deploy_str(&text).expect("the entry is one the deployment reads");
    let err = *held_to(&cfg, &link_naming("served", &["current", "legacy"]))
        .expect_err("the link names a listener the entry does not bind");
    let DeployError::LinkListenerNotBound {
        machine,
        link_name,
        listener,
    } = &err
    else {
        panic!("a listener has no endpoint: {err:?}");
    };
    assert_eq!(
        (machine.as_str(), link_name.as_str(), listener.as_str()),
        ("door", "served", "legacy")
    );
    // The name is not written, so the refusal stands on `listeners`, the
    // deepest key of its path that is.
    assert_eq!(
        cfg.mark_of(&MeshError::from(err)),
        Some(Mark { line: 10, col: 13 })
    );
}

/// Red when an entry that writes `bind` is passed for a link that names its
/// listeners: its `listeners` is empty, so every name the link declares is
/// unbound, and the first the document declares is the one named.
#[test]
fn one_bind_does_not_bind_a_link_that_names_its_listeners() {
    let text = deployment(ONE_BIND);
    let cfg = parse_deploy_str(&text).expect("the entry is one the deployment reads");
    let err = *held_to(&cfg, &link_naming("served", &["legacy", "current"]))
        .expect_err("no listener of the link is bound");
    let DeployError::LinkListenerNotBound { listener, .. } = &err else {
        panic!("no listener has an endpoint: {err:?}");
    };
    assert_eq!(listener, "legacy");
    // `listeners` is not written either: the refusal stands on the link.
    assert_eq!(
        cfg.mark_of(&MeshError::from(err)),
        Some(Mark { line: 8, col: 11 })
    );
}

/// Red when `validate_link_listeners_cross_doc` does not look for each of
/// the entry's names among the document's, or judges the unbound name first:
/// `legcy` is a misspelling of `legacy`, which is therefore unbound too, and
/// the refusal that names what was written carries the names to choose from.
#[test]
fn an_endpoint_for_a_name_the_link_does_not_declare_is_refused_with_its_names() {
    let text = deployment(concat!(
        "            driver: lwip_tcp\n",
        "            listeners:\n",
        "              current: \"0.0.0.0:7447\"\n",
        "              legcy: \"0.0.0.0:7446\"\n",
    ));
    let cfg = parse_deploy_str(&text).expect("the entry is one the deployment reads");
    let err = *held_to(&cfg, &link_naming("served", &["legacy", "current"]))
        .expect_err("the entry binds a name the link does not declare");
    let DeployError::LinkListenerNotDeclared {
        machine,
        link_name,
        listener,
        candidates,
    } = &err
    else {
        panic!("a name of no listener has an endpoint: {err:?}");
    };
    assert_eq!(
        (machine.as_str(), link_name.as_str(), listener.as_str()),
        ("door", "served", "legcy")
    );
    // The document's own order, which is the order of the enum.
    assert_eq!(candidates, &["legacy".to_string(), "current".to_string()]);
    assert_eq!(
        err.key_path(),
        Some(
            DeployKeyPath::link("door", "served")
                .key("listeners")
                .key("legcy")
        )
    );
    // `legcy` is the record's `actual`, written on row 12.
    assert_eq!(
        cfg.mark_of(&MeshError::from(err)),
        Some(Mark { line: 12, col: 15 })
    );
}

/// Red when the entry's `listeners` is passed for a link that names none:
/// the host of such a link opens its instances on no listener, so no
/// endpoint written here is ever accepted on.
#[test]
fn a_link_that_names_no_listener_has_none_to_bind() {
    let cfg = parse_deploy_str(&deployment(BOTH_BOUND)).expect("the deployment is accepted");
    let err = *held_to(&cfg, &link_naming("served", &[]))
        .expect_err("the link names no listener to bind");
    let DeployError::LinkListenerNotDeclared {
        listener,
        candidates,
        ..
    } = &err
    else {
        panic!("the link names no listener: {err:?}");
    };
    // The entry's names are judged in their sorted order.
    assert_eq!(listener, "current");
    assert!(candidates.is_empty());
    assert!(err.to_string().contains("(it names: <none>)"), "{err}");
}

/// Red when a deploy link no document declares is judged here: it has no
/// listeners to be held to, and `deploy/link-not-declared-in-forge` is the
/// refusal of it.
#[test]
fn a_link_no_document_declares_is_not_judged_by_its_listeners() {
    let cfg = parse_deploy_str(&deployment(BOTH_BOUND)).expect("the deployment is accepted");
    held_to(&cfg, &link_naming("another", &["current"]))
        .expect("the link is not the document's, and the names are not held to it");
}

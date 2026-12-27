// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How the verifier reaches its identity provider: over TLS, at an address of the public internet
//! or of a network the configuration names, and by no redirect.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use hyper::Uri;
use sce_rust_host_features::destination::{
    AllowedDestination, DestinationPolicy, IpNetwork, Scheme,
};
use sce_rust_host_features::{HttpRequest, HttpResponse, Transport, TransportFailure};
use sce_rust_host_http::{NetworkSettings, NetworkTransport, NetworkTransportError, Timeouts};
use sce_rust_tls::CryptoProvider;

/// The most bytes read of one answer of the provider, and the longest one exchange takes.
const ANSWER_MOST: usize = 256 * 1024;
const EXCHANGE_MOST: Duration = Duration::from_secs(10);

/// One exchange with the provider, answered as it came. `request` names an address the caller
/// took from the configuration or from the provider's own document.
pub(super) trait Reach: Send + Sync {
    fn exchange(&self, request: &HttpRequest) -> Result<HttpResponse, TransportFailure>;
}

/// The host and the port of an `https` address, or `None` for a text that is no such address: one
/// of another scheme, with credentials in it, or with a fragment.
pub(super) fn origin(url: &str) -> Option<(String, u16)> {
    let uri: Uri = url.parse().ok()?;
    let authority = uri.authority()?.as_str();
    (uri.scheme_str() == Some("https") && !authority.contains('@') && !url.contains('#'))
        .then(|| {
            Some((
                uri.host()?.to_string(),
                uri.port_u16().unwrap_or(Scheme::Https.default_port()),
            ))
        })
        .flatten()
}

/// The provider over the network. An exchange has a transport of its own while it runs, so the
/// proofs of several people wait on the provider and not on each other.
pub(super) struct Network {
    settings: NetworkSettings,
    reaching: Vec<IpNetwork>,
    provider: Arc<CryptoProvider>,
    idle: Mutex<BTreeMap<(String, u16), Vec<NetworkTransport>>>,
}

impl Network {
    /// How the provider whose issuer stands at `issuer` is reached: `authorities` (each a DER
    /// certificate) are believed beside the operating system's, and an address that is not one of
    /// the public internet is taken where a network of `reaching` holds it.
    pub(super) fn new(
        issuer: (String, u16),
        authorities: Vec<Vec<u8>>,
        reaching: Vec<IpNetwork>,
        provider: Arc<CryptoProvider>,
    ) -> Result<Self, NetworkTransportError> {
        let network = Self {
            settings: NetworkSettings {
                timeouts: Timeouts {
                    connect: EXCHANGE_MOST,
                    tls: EXCHANGE_MOST,
                    header: EXCHANGE_MOST,
                    total: EXCHANGE_MOST,
                },
                max_response_bytes: ANSWER_MOST,
                extra_authorities: authorities,
                ..NetworkSettings::default()
            },
            reaching,
            provider,
            idle: Mutex::new(BTreeMap::new()),
        };
        // Built once now, so that an authority that is no certificate is said at the start.
        let first = network.transport(&issuer)?;
        network.lay_by(issuer, first);
        Ok(network)
    }

    fn transport(&self, to: &(String, u16)) -> Result<NetworkTransport, NetworkTransportError> {
        let allowed = self.reaching.iter().fold(
            AllowedDestination::new(Scheme::Https, &to.0, to.1),
            |allowed, network| allowed.reaching(*network),
        );
        let policy = DestinationPolicy::allow_list(vec![allowed]);
        NetworkTransport::new(policy, self.settings.clone(), Arc::clone(&self.provider))
    }

    fn lay_by(&self, to: (String, u16), transport: NetworkTransport) {
        self.idle
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(to)
            .or_default()
            .push(transport);
    }
}

impl Reach for Network {
    fn exchange(&self, request: &HttpRequest) -> Result<HttpResponse, TransportFailure> {
        let to = origin(&request.url).ok_or(TransportFailure::DestinationRefused)?;
        let idle = self
            .idle
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_mut(&to)
            .and_then(Vec::pop);
        let mut transport = match idle {
            Some(transport) => transport,
            None => self.transport(&to).map_err(|_| TransportFailure::Network)?,
        };
        let answer = transport.exchange(request);
        self.lay_by(to, transport);
        answer?.ok_or(TransportFailure::Network)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red if an address of another scheme, one with credentials, or one with a fragment is taken
    /// as the provider's.
    #[test]
    fn only_an_https_address_is_reached() {
        assert_eq!(
            origin("https://id.example/realms/a"),
            Some(("id.example".to_string(), 443))
        );
        assert_eq!(
            origin("https://id.example:8443"),
            Some(("id.example".to_string(), 8443))
        );
        for other in [
            "http://id.example",
            "https://user:pass@id.example",
            "https://id.example/#part",
            "id.example",
            "/realms/a",
            "",
        ] {
            assert_eq!(origin(other), None, "{other:?}");
        }
    }
}

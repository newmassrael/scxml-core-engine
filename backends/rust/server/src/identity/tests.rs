// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The verifier against a provider of the test's own: the kit every adapter is held to, and what
//! this one judges beside it.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use base64ct::{Base64UrlUnpadded, Encoding as _};
use rustls::SignatureScheme;
use rustls_pki_types::{CertificateDer, PrivateKeyDer};
use sce_rust_crypto::{ed25519, Zeroizing};
use sce_rust_host_features::{HttpRequest, HttpResponse, TransportFailure};
use sce_rust_mesh::https::conformance::TestAuthority;
use sce_rust_mesh::https::principal::{Challenge, Offering};
use sce_rust_mesh::https::principal_conformance::{self as kit, Made, ProofHarness};

use super::*;

const ISSUER: &str = "https://id.example/realms/a";
const CLIENT: &str = "the-server";
const SECRET: &str = "s3cret: ü";
const REDIRECT: &str = "https://app.example/signed-in";
const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
const MAX_AGE_S: u64 = 60;
const NOW_MS: u64 = 1_800_000_000_000;

const KEY: [u8; 32] = [7; 32];
const ANOTHER_KEY: [u8; 32] = [8; 32];

fn encoded(bytes: impl AsRef<[u8]>) -> String {
    Base64UrlUnpadded::encode_string(bytes.as_ref())
}

fn published_ed25519(id: &str, seed: &[u8; 32]) -> String {
    format!(
        r#"{{"kty":"OKP","crv":"Ed25519","use":"sig","kid":"{id}","x":"{}"}}"#,
        encoded(ed25519::public_key_of(seed))
    )
}

/// A token of `header` and `claims`, signed by `sign`.
fn token(header: &str, claims: &str, sign: impl FnOnce(&[u8]) -> Vec<u8>) -> String {
    let signed = format!("{}.{}", encoded(header), encoded(claims));
    let signature = encoded(sign(signed.as_bytes()));
    format!("{signed}.{signature}")
}

/// The claims of a good token, each as JSON, for `nonce` and made at `made_ms`.
fn claims(nonce: &str, made_ms: u64) -> BTreeMap<&'static str, String> {
    let made = made_ms / 1000;
    BTreeMap::from([
        ("iss", format!(r#""{ISSUER}""#)),
        ("sub", r#""alice""#.to_string()),
        ("oid", r#""object-1""#.to_string()),
        ("aud", format!(r#""{CLIENT}""#)),
        ("nonce", format!(r#""{nonce}""#)),
        ("iat", made.to_string()),
        ("exp", (made + 3600).to_string()),
        ("auth_time", made.to_string()),
        ("amr", r#"["pwd","otp"]"#.to_string()),
    ])
}

fn object(members: &BTreeMap<&'static str, String>) -> String {
    let members: Vec<String> = members
        .iter()
        .map(|(name, value)| format!(r#""{name}":{value}"#))
        .collect();
    format!("{{{}}}", members.join(","))
}

fn signed_by(id: &str, seed: &[u8; 32], claims: &BTreeMap<&'static str, String>) -> String {
    token(
        &format!(r#"{{"alg":"EdDSA","kid":"{id}"}}"#),
        &object(claims),
        |message| ed25519::sign(seed, message).to_vec(),
    )
}

/// The provider's side: what it publishes, the code it redeems next, and what it was asked.
struct Id {
    document: BTreeMap<&'static str, String>,
    keys: Vec<String>,
    held: Option<&'static str>,
    /// The token of each code, given once.
    codes: BTreeMap<String, String>,
    /// What the token endpoint answers in place of redeeming.
    answers: Option<(u16, String)>,
    away: bool,
    asked: Vec<HttpRequest>,
}

type Shared = Arc<Mutex<Id>>;

fn id() -> Shared {
    Arc::new(Mutex::new(Id {
        document: BTreeMap::from([
            ("issuer", format!(r#""{ISSUER}""#)),
            (
                "authorization_endpoint",
                r#""https://id.example/authorize""#.to_string(),
            ),
            (
                "token_endpoint",
                r#""https://id.example/token""#.to_string(),
            ),
            ("jwks_uri", r#""https://keys.example/keys""#.to_string()),
            (
                "id_token_signing_alg_values_supported",
                r#"["RS256","PS256","ES256","EdDSA","HS256"]"#.to_string(),
            ),
            (
                "code_challenge_methods_supported",
                r#"["plain","S256"]"#.to_string(),
            ),
        ]),
        keys: vec![published_ed25519("one", &KEY)],
        held: None,
        codes: BTreeMap::new(),
        answers: None,
        away: false,
        asked: Vec::new(),
    }))
}

fn answered(status: u16, body: String) -> HttpResponse {
    HttpResponse {
        status,
        headers: Vec::new(),
        body: body.into_bytes(),
    }
}

impl Id {
    fn answer(&mut self, request: &HttpRequest) -> HttpResponse {
        self.asked.push(request.clone());
        let mut answer = match request.url.as_str() {
            "https://id.example/realms/a/.well-known/openid-configuration" => {
                answered(200, object(&self.document))
            }
            "https://keys.example/keys" => {
                answered(200, format!(r#"{{"keys":[{}]}}"#, self.keys.join(",")))
            }
            "https://id.example/token" => {
                if let Some((status, body)) = &self.answers {
                    return answered(*status, body.clone());
                }
                let code = request
                    .body
                    .split('&')
                    .find_map(|field| field.strip_prefix("code="))
                    .expect("a code");
                return match self.codes.remove(code) {
                    Some(token) => answered(
                        200,
                        format!(
                            r#"{{"access_token":"a","token_type":"Bearer","id_token":"{token}"}}"#
                        ),
                    ),
                    None => answered(400, r#"{"error":"invalid_grant"}"#.to_string()),
                };
            }
            other => panic!("the verifier asked {other}"),
        };
        if let Some(held) = self.held {
            answer
                .headers
                .push(("cache-control".to_string(), held.to_string()));
        }
        answer
    }

    fn asked_of(&self, url: &str) -> usize {
        self.asked
            .iter()
            .filter(|request| request.url == url)
            .count()
    }
}

struct Reached(Shared);

impl Reach for Reached {
    fn exchange(&self, request: &HttpRequest) -> Result<HttpResponse, TransportFailure> {
        let mut id = self.0.lock().expect("held");
        if id.away {
            id.asked.push(request.clone());
            return Err(TransportFailure::Network);
        }
        Ok(id.answer(request))
    }
}

fn settings() -> Settings {
    Settings {
        issuer: ISSUER.to_string(),
        client_id: CLIENT.to_string(),
        client_secret: Zeroizing::new(SECRET.to_string()),
        redirect: REDIRECT.to_string(),
        signed_out: None,
        max_age_s: MAX_AGE_S,
        subject: "sub".to_string(),
        authorities: Vec::new(),
        reaching: Vec::new(),
    }
}

type Said = Arc<Mutex<Vec<String>>>;

fn verifier(id: &Shared, settings: Settings) -> (OpenIdConnect, Said) {
    let said = Said::default();
    let log = Arc::clone(&said);
    let port = OpenIdConnect::over(
        settings,
        Box::new(Reached(Arc::clone(id))),
        sce_rust_tls::default_provider(),
        Box::new(move |line| log.lock().expect("held").push(line.to_string())),
    );
    (port, said)
}

fn challenge() -> Challenge {
    Challenge::of(&Offering {
        server: "server",
        machine: "phone",
        instance: "a1",
        key: "key-a",
        incarnation: 7,
    })
}

/// The offer whose challenge is `challenge`, made at `offered_ms`, that asks no new authentication.
fn awaited(challenge: &Challenge, offered_ms: u64) -> Awaited<'_> {
    Awaited {
        challenge,
        offered_ms,
        fresh: false,
    }
}

fn proof(code: &str) -> Vec<u8> {
    format!(r#"{{"code":"{code}","code_verifier":"{VERIFIER}"}}"#).into_bytes()
}

/// What `port` answers at `now_ms` for a code whose token is `text`.
fn judged(
    id: &Shared,
    port: &OpenIdConnect,
    text: String,
    now_ms: u64,
) -> Result<Person, ProofError> {
    id.lock()
        .expect("held")
        .codes
        .insert("c1".to_string(), text);
    port.verify(&proof("c1"), &awaited(&challenge(), now_ms), now_ms)
}

fn good(now_ms: u64) -> BTreeMap<&'static str, String> {
    claims(&challenge().text(), now_ms)
}

fn refused(why: ProofRefused) -> Result<Person, ProofError> {
    Err(ProofError::Refused(why))
}

fn invalid() -> Result<Person, ProofError> {
    Err(ProofError::Unavailable(Unjudged::ProviderInvalid))
}

struct OverId {
    id: Shared,
    issued: Mutex<u64>,
}

impl ProofHarness for OverId {
    type Port = OpenIdConnect;

    fn port(&self) -> OpenIdConnect {
        verifier(&self.id, settings()).0
    }

    fn issuer(&self) -> String {
        ISSUER.to_string()
    }

    fn valid_ms(&self) -> u64 {
        MAX_AGE_S * 1000 + token::SKEW_MS
    }

    fn proof(&self, subject: &str, challenge: &Challenge, made_ms: u64, made: Made) -> Vec<u8> {
        let mut claims = claims(&challenge.text(), made_ms);
        claims.insert("sub", format!(r#""{subject}""#));
        let mut seed = &KEY;
        match made {
            Made::Good => {}
            Made::SignedByAnother => seed = &ANOTHER_KEY,
            Made::ForAnotherAudience => {
                claims.insert("aud", r#""elsewhere""#.to_string());
            }
            Made::ByAnotherIssuer => {
                claims.insert("iss", r#""https://another.example""#.to_string());
            }
        }
        let mut issued = self.issued.lock().expect("held");
        *issued += 1;
        let code = format!("code-{issued}");
        self.id
            .lock()
            .expect("held")
            .codes
            .insert(code.clone(), signed_by("one", seed, &claims));
        proof(&code)
    }
}

/// The kit every adapter of the port is held to. Red if the verifier leaves out any one of what
/// it judges.
#[test]
fn it_passes_the_kit_of_the_port() {
    let harness = OverId {
        id: id(),
        issued: Mutex::new(0),
    };
    kit::a_good_proof_names_its_person(&harness);
    kit::a_proof_of_another_challenge_is_refused(&harness);
    kit::a_proof_signed_by_another_key_is_refused(&harness);
    kit::a_proof_for_another_audience_is_refused(&harness);
    kit::a_proof_of_another_issuer_is_refused(&harness);
    kit::a_proof_out_of_its_time_is_refused(&harness);
    kit::a_proof_from_before_a_fresh_offer_is_refused(&harness);
    kit::bytes_that_are_no_proof_are_refused(&harness);
}

/// The person is named by the claim the configuration chose, by when they proved it and by the
/// first method the token states; one that states none is of the protocol's name.
#[test]
fn a_person_is_named_by_the_claim_the_configuration_chose() {
    let id = id();
    let (port, _) = verifier(
        &id,
        Settings {
            subject: "oid".to_string(),
            ..settings()
        },
    );
    let mut claims = good(NOW_MS);
    assert_eq!(
        judged(&id, &port, signed_by("one", &KEY, &claims), NOW_MS),
        Ok(Person {
            issuer: ISSUER.to_string(),
            subject: "object-1".to_string(),
            proved_ms: NOW_MS,
            method: "pwd".to_string(),
        })
    );
    claims.remove("amr");
    assert_eq!(
        judged(&id, &port, signed_by("one", &KEY, &claims), NOW_MS).map(|person| person.method),
        Ok("oidc".to_string())
    );
    claims.remove("oid");
    assert_eq!(
        judged(&id, &port, signed_by("one", &KEY, &claims), NOW_MS),
        invalid(),
        "a token without the claim is the operator's fault to mend, and nobody's refusal"
    );
}

/// OpenID Connect Core 1.0, section 3.1.3.7, a claim at a time. Red if one is not judged, or
/// judged by another rule than the row's.
#[test]
fn each_claim_is_judged() {
    let id = id();
    let (port, _) = verifier(&id, settings());
    let seconds = |ms: u64| (ms / 1000).to_string();
    let rows: Vec<(&'static str, String, Result<(), ProofRefused>)> = vec![
        ("aud", format!(r#"["{CLIENT}"]"#), Ok(())),
        (
            "aud",
            format!(r#"["{CLIENT}","elsewhere"]"#),
            Err(ProofRefused::Audience),
        ),
        ("aud", "[]".to_string(), Err(ProofRefused::Audience)),
        ("azp", format!(r#""{CLIENT}""#), Ok(())),
        (
            "azp",
            r#""elsewhere""#.to_string(),
            Err(ProofRefused::Audience),
        ),
        ("iss", format!(r#""{ISSUER}/""#), Err(ProofRefused::Issuer)),
        ("exp", seconds(NOW_MS - 59_000), Ok(())),
        ("exp", seconds(NOW_MS - 60_000), Err(ProofRefused::Time)),
        ("iat", seconds(NOW_MS + 60_000), Ok(())),
        ("iat", seconds(NOW_MS + 61_000), Err(ProofRefused::Time)),
        ("nbf", seconds(NOW_MS + 61_000), Err(ProofRefused::Time)),
        ("auth_time", seconds(NOW_MS - 119_000), Ok(())),
        (
            "auth_time",
            seconds(NOW_MS - 120_000),
            Err(ProofRefused::NotFresh),
        ),
        (
            "auth_time",
            seconds(NOW_MS + 61_000),
            Err(ProofRefused::Time),
        ),
    ];
    for (name, value, expected) in rows {
        let mut claims = good(NOW_MS);
        claims.insert(name, value.clone());
        assert_eq!(
            judged(&id, &port, signed_by("one", &KEY, &claims), NOW_MS).map(|_| ()),
            expected.map_err(ProofError::Refused),
            "{name}: {value}"
        );
    }
    let mut unasked = good(NOW_MS);
    unasked.remove("nonce");
    assert_eq!(
        judged(&id, &port, signed_by("one", &KEY, &unasked), NOW_MS),
        refused(ProofRefused::Challenge),
        "a token of no challenge is no proof of this offer"
    );
}

/// docs/adr/0117, point 9 of the amendment of 2026-12-27: an authentication made since the offer is
/// new enough whatever the person's time over it and whatever age is taken, and one from before it
/// where the age allows that and the join announced no new one. What is refused for it is told by
/// name, and once a minute to the operator, with nothing of the person in it. Under an age of 0 the
/// page asks everybody's provider to ask them again. Red if a person who took long is refused, or
/// if a device several people share signs the next one in as the last.
#[test]
fn an_authentication_is_measured_from_the_offer() {
    let id = id();
    let of_age = |max_age_s| {
        verifier(
            &id,
            Settings {
                max_age_s,
                ..settings()
            },
        )
    };
    let (minute, said) = of_age(60);
    let (always, _) = of_age(0);
    let at = |port: &OpenIdConnect, proved_ms: u64, fresh, now_ms| {
        let mut claims = good(NOW_MS);
        claims.insert("auth_time", (proved_ms / 1000).to_string());
        id.lock()
            .expect("held")
            .codes
            .insert("c1".to_string(), signed_by("one", &KEY, &claims));
        let challenge = challenge();
        let awaited = Awaited {
            fresh,
            ..awaited(&challenge, NOW_MS)
        };
        port.verify(&proof("c1"), &awaited, now_ms).map(|_| ())
    };
    let not_fresh = Err(ProofError::Refused(ProofRefused::NotFresh));
    // Ten minutes at the provider, past the age either takes.
    let late_ms = NOW_MS + 600_000;
    for port in [&minute, &always] {
        for fresh in [false, true] {
            assert_eq!(at(port, NOW_MS, fresh, late_ms), Ok(()));
        }
    }
    // An authentication from before the offer, by more than two clocks may differ.
    let before_ms = NOW_MS - 61_000;
    assert_eq!(at(&minute, before_ms, false, NOW_MS), Ok(()));
    assert_eq!(at(&minute, before_ms, true, NOW_MS), not_fresh);
    assert_eq!(at(&always, before_ms, false, NOW_MS), not_fresh);
    assert_eq!(at(&always, before_ms, true, NOW_MS), not_fresh);
    let said = said.lock().expect("held");
    assert_eq!(said.len(), 1);
    assert!(said[0].contains(ISSUER) && said[0].contains("older than it was asked for"));
    assert!(!said[0].contains("alice") && !said[0].contains("c1"));

    let page = always.sign_in(NOW_MS).expect("known").expect("a page's");
    assert!(page.parameters.contains(&("max_age", "0".to_string())));
}

/// The numbers of an RSA key as `rcgen` writes it, a DER sequence of a modulus of 2048 bits and
/// 65537.
fn modulus(der: &[u8]) -> &[u8] {
    assert_eq!(
        der[..9],
        [0x30, 0x82, 0x01, 0x0a, 0x02, 0x82, 0x01, 0x01, 0]
    );
    assert_eq!(der[265..], [0x02, 3, 1, 0, 1]);
    &der[9..265]
}

/// The two numbers of an ECDSA signature in DER, side by side in 32 bytes each.
fn side_by_side(der: &[u8]) -> Vec<u8> {
    let mut rest = &der[2..];
    let mut both = Vec::new();
    for _ in 0..2 {
        let length = usize::from(rest[1]);
        let digits = &rest[2..2 + length];
        let digits = digits.strip_prefix(&[0]).unwrap_or(digits);
        both.extend(vec![0; 32 - digits.len()]);
        both.extend_from_slice(digits);
        rest = &rest[2 + length..];
    }
    both
}

/// Each of the four algorithms verifies a token signed by it, with the kinds of key a provider
/// publishes; and a key published for one is good for no other. Red if a verifier, the DER of a key
/// or that of a signature is another's.
#[test]
fn a_token_is_verified_under_each_algorithm() {
    let rsa = rcgen::KeyPair::generate_rsa_for(&rcgen::PKCS_RSA_SHA256, rcgen::RsaKeySize::_2048)
        .expect("an RSA key");
    let p256 =
        rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).expect("a key of P-256");
    let sign = |key: &rcgen::KeyPair, scheme: SignatureScheme, message: &[u8]| {
        sce_rust_tls::default_provider()
            .key_provider
            .load_private_key(PrivateKeyDer::try_from(key.serialize_der()).expect("a key"))
            .expect("a key of the provider's")
            .choose_scheme(&[scheme])
            .expect("a scheme of the key's")
            .sign(message)
            .expect("a signature")
    };
    let rsa_jwk = |id: &str, of: &str| {
        format!(
            r#"{{"kty":"RSA","kid":"{id}"{of},"n":"{}","e":"AQAB"}}"#,
            encoded(modulus(rsa.public_key_raw()))
        )
    };
    let point = p256.public_key_raw();
    let p256_jwk = format!(
        r#"{{"kty":"EC","crv":"P-256","kid":"p256","x":"{}","y":"{}"}}"#,
        encoded(&point[1..33]),
        encoded(&point[33..])
    );
    let id = id();
    id.lock().expect("held").keys = vec![
        rsa_jwk("rsa", ""),
        rsa_jwk("rs256-alone", r#","alg":"RS256""#),
        p256_jwk,
        published_ed25519("ed", &KEY),
    ];
    let (port, _) = verifier(&id, settings());
    let of = |algorithm: &str, key: &str, sign: &dyn Fn(&[u8]) -> Vec<u8>| {
        token(
            &format!(r#"{{"alg":"{algorithm}","kid":"{key}"}}"#),
            &object(&good(NOW_MS)),
            sign,
        )
    };
    let rs256 = |message: &[u8]| sign(&rsa, SignatureScheme::RSA_PKCS1_SHA256, message);
    let ps256 = |message: &[u8]| sign(&rsa, SignatureScheme::RSA_PSS_SHA256, message);
    let es256 = |message: &[u8]| {
        side_by_side(&sign(
            &p256,
            SignatureScheme::ECDSA_NISTP256_SHA256,
            message,
        ))
    };
    let eddsa = |message: &[u8]| ed25519::sign(&KEY, message).to_vec();
    for text in [
        of("RS256", "rsa", &rs256),
        of("PS256", "rsa", &ps256),
        of("RS256", "rs256-alone", &rs256),
        of("ES256", "p256", &es256),
        of("EdDSA", "ed", &eddsa),
    ] {
        let read = judged(&id, &port, text.clone(), NOW_MS);
        assert_eq!(
            read.map(|person| person.subject),
            Ok("alice".to_string()),
            "{text}"
        );
    }
    for text in [
        of("PS256", "rs256-alone", &ps256),
        of("RS256", "rsa", &ps256),
        of("RS256", "p256", &es256),
        of("ES256", "p256", &|_| vec![0; 64]),
        of("ES256", "p256", &|_| Vec::new()),
    ] {
        assert_eq!(
            judged(&id, &port, text.clone(), NOW_MS),
            refused(ProofRefused::Signature),
            "{text}"
        );
    }
}

/// RFC 8725, sections 2.1 and 3.1: a token that is not signed, or that is by a MAC whose key a
/// client may know, proves nobody, and neither does one whose header asks for what this reader does
/// not know. Red if the algorithm is taken from the token without the list.
#[test]
fn a_token_of_no_signature_of_ours_proves_nobody() {
    let id = id();
    let (port, said) = verifier(&id, settings());
    let claims = object(&good(NOW_MS));
    for header in [
        r#"{"alg":"none","kid":"one"}"#,
        r#"{"alg":"HS256","kid":"one"}"#,
        r#"{"kid":"one"}"#,
        r#"{"alg":"EdDSA","kid":"one","crit":["exp"]}"#,
    ] {
        let text = token(header, &claims, |message| {
            ed25519::sign(&KEY, message).to_vec()
        });
        assert_eq!(judged(&id, &port, text, NOW_MS), invalid(), "{header}");
    }
    assert_eq!(
        judged(&id, &port, format!("{}.", encoded(claims)), NOW_MS),
        invalid()
    );
    assert_eq!(
        said.lock().expect("held").len(),
        2,
        "each fault once a minute"
    );
}

/// What costs nothing is judged without a call. Red if the provider is asked for any of these.
#[test]
fn a_proof_of_another_shape_costs_the_provider_nothing() {
    let id = id();
    let (port, _) = verifier(&id, settings());
    let of = |code: &str, verifier: &str, more: &str| {
        format!(r#"{{"code":"{code}","code_verifier":"{verifier}"{more}}}"#)
    };
    for other in [
        String::new(),
        "[]".to_string(),
        format!(r#"{{"code_verifier":"{VERIFIER}"}}"#),
        r#"{"code":"c1"}"#.to_string(),
        of("", VERIFIER, ""),
        of(&"c".repeat(CODE_MOST + 1), VERIFIER, ""),
        of("c1", &VERIFIER[1..], ""),
        of("c1", &"v".repeat(129), ""),
        of("c1", &format!("{VERIFIER}+"), ""),
        of("c1", VERIFIER, r#","state":"s""#),
        of("c1", VERIFIER, r#","iss":1"#),
    ] {
        assert_eq!(
            port.verify(other.as_bytes(), &awaited(&challenge(), NOW_MS), NOW_MS),
            refused(ProofRefused::Malformed),
            "{other}"
        );
    }
    let another = of("c1", VERIFIER, r#","iss":"https://another.example""#);
    assert_eq!(
        port.verify(another.as_bytes(), &awaited(&challenge(), NOW_MS), NOW_MS),
        refused(ProofRefused::Issuer)
    );
    assert!(id.lock().expect("held").asked.is_empty());
}

/// RFC 9207: where the provider says that it states its issuer with a code, a proof that carries
/// none is refused, and one that carries it is judged. Red if the code goes to the token endpoint
/// without it.
#[test]
fn an_issuer_the_provider_states_is_asked_for() {
    let id = id();
    id.lock().expect("held").document.insert(
        "authorization_response_iss_parameter_supported",
        "true".to_string(),
    );
    let (port, _) = verifier(&id, settings());
    assert_eq!(
        judged(&id, &port, signed_by("one", &KEY, &good(NOW_MS)), NOW_MS),
        refused(ProofRefused::Issuer)
    );
    assert_eq!(
        id.lock()
            .expect("held")
            .asked_of("https://id.example/token"),
        0
    );
    let carried =
        format!(r#"{{"code":"c1","code_verifier":"{VERIFIER}","iss":"{ISSUER}"}}"#).into_bytes();
    assert!(port
        .verify(&carried, &awaited(&challenge(), NOW_MS), NOW_MS)
        .is_ok());
}

/// The code is redeemed by the confidential client: with the verifier and the redirect address, and
/// the secret in the way the provider takes it. Red if the verifier is left out, or a secret with a
/// colon and a letter outside ASCII is sent as another.
#[test]
fn a_code_is_redeemed_as_the_provider_takes_its_clients() {
    let id = id();
    let redeemed = |id: &Shared| {
        let (port, _) = verifier(id, settings());
        judged(id, &port, signed_by("one", &KEY, &good(NOW_MS)), NOW_MS).expect("a person");
        let id = id.lock().expect("held");
        let request = id.asked.last().expect("a request").clone();
        let authorization = request
            .headers
            .iter()
            .find(|(name, _)| name == "authorization")
            .map(|(_, value)| value.clone());
        (request, authorization)
    };
    let (request, authorization) = redeemed(&id);
    assert_eq!(request.method, "POST");
    assert_eq!(
        request.body,
        format!(
            "grant_type=authorization_code&code=c1\
             &redirect_uri=https%3A%2F%2Fapp.example%2Fsigned-in&code_verifier={VERIFIER}"
        )
    );
    // "the-server:s3cret%3A+%C3%BC"
    assert_eq!(
        authorization.as_deref(),
        Some("Basic dGhlLXNlcnZlcjpzM2NyZXQlM0ErJUMzJUJD")
    );
    id.lock().expect("held").document.insert(
        "token_endpoint_auth_methods_supported",
        r#"["private_key_jwt","client_secret_post"]"#.to_string(),
    );
    let (request, authorization) = redeemed(&id);
    assert!(
        request
            .body
            .ends_with("&client_id=the-server&client_secret=s3cret%3A+%C3%BC"),
        "{}",
        request.body
    );
    assert_eq!(authorization, None);
}

/// What the token endpoint answers in place of a token is the client's, the operator's or the
/// moment's, and each is told apart. Red if a secret that ran out is said as a refusal of the
/// person, or the other way.
#[test]
fn an_answer_that_is_no_token_is_told_apart() {
    let id = id();
    let (port, _) = verifier(&id, settings());
    let unavailable = |why| Err(ProofError::Unavailable(why));
    for (status, body, expected) in [
        (
            400,
            r#"{"error":"invalid_grant"}"#,
            refused(ProofRefused::Code),
        ),
        (
            400,
            r#"{"error":"invalid_request"}"#,
            refused(ProofRefused::Code),
        ),
        (
            401,
            r#"{"error":"invalid_client"}"#,
            unavailable(Unjudged::ClientRefused),
        ),
        (
            400,
            r#"{"error":"unauthorized_client"}"#,
            unavailable(Unjudged::ClientRefused),
        ),
        (401, "", unavailable(Unjudged::ClientRefused)),
        (302, "", invalid()),
        (400, r#"{"error":"invalid_scope"}"#, invalid()),
        (200, "{}", invalid()),
        (429, "", unavailable(Unjudged::Unreachable)),
        (503, "", unavailable(Unjudged::Unreachable)),
    ] {
        id.lock().expect("held").answers = Some((status, body.to_string()));
        assert_eq!(
            port.verify(&proof("c1"), &awaited(&challenge(), NOW_MS), NOW_MS),
            expected,
            "{status} {body}"
        );
    }
}

/// What a provider must be able to do is judged as its document is read, each lack said by name
/// in the server's log and none of them to a client. Red if one is not asked, or not said.
#[test]
fn a_provider_that_lacks_what_is_asked_judges_nobody_and_says_which() {
    let rows = [
        (
            "issuer",
            Some(r#""https://another.example""#),
            Lacking::Issuer,
        ),
        (
            "code_challenge_methods_supported",
            Some(r#"["plain"]"#),
            Lacking::Challenge,
        ),
        (
            "id_token_signing_alg_values_supported",
            Some(r#"["HS256"]"#),
            Lacking::Algorithm,
        ),
        (
            "id_token_signing_alg_values_supported",
            None,
            Lacking::Algorithm,
        ),
        (
            "token_endpoint_auth_methods_supported",
            Some(r#"["private_key_jwt"]"#),
            Lacking::Authentication,
        ),
        (
            "token_endpoint",
            Some(r#""http://id.example/token""#),
            Lacking::Address,
        ),
        ("authorization_endpoint", None, Lacking::Address),
        ("jwks_uri", None, Lacking::Address),
    ];
    for (name, value, lacking) in rows {
        let id = id();
        {
            let mut id = id.lock().expect("held");
            id.document.remove(name);
            if let Some(value) = value {
                id.document.insert(name, value.to_string());
            }
        }
        let (port, said) = verifier(&id, settings());
        assert_eq!(
            port.verify(&proof("c1"), &awaited(&challenge(), NOW_MS), NOW_MS),
            invalid(),
            "{name}: {value:?}"
        );
        let said = said.lock().expect("held");
        assert_eq!(said.len(), 1, "{name}: {value:?}");
        assert!(said[0].contains(lacking.says()), "{}", said[0]);
    }
    let unsaid = id();
    unsaid
        .lock()
        .expect("held")
        .document
        .remove("code_challenge_methods_supported");
    let (port, _) = verifier(&unsaid, settings());
    assert!(
        judged(
            &unsaid,
            &port,
            signed_by("one", &KEY, &good(NOW_MS)),
            NOW_MS
        )
        .is_ok(),
        "one that states no methods may take the challenge"
    );
}

/// The likeliest fault of an installation: a provider that states no `auth_time` judges nobody, and
/// the log says so by its name, once a minute, with no code and no secret in it. Red if it is said
/// as a refusal of the person.
#[test]
fn a_provider_that_states_no_auth_time_is_named_in_the_log() {
    let id = id();
    let (port, said) = verifier(&id, settings());
    let mut claims = good(NOW_MS);
    claims.remove("auth_time");
    for now_ms in [NOW_MS, NOW_MS + 59_999, NOW_MS + 60_000] {
        assert_eq!(
            judged(&id, &port, signed_by("one", &KEY, &claims), now_ms),
            invalid()
        );
    }
    let said = said.lock().expect("held");
    assert_eq!(said.len(), 2, "once a minute");
    assert!(said[0].contains("auth_time") && said[0].contains(ISSUER));
    assert!(!said[0].contains("c1") && !said[0].contains("s3cret"));
}

/// A key the provider publishes later is read when a token names it, and a token that names one
/// nobody published has the keys read at most once a minute. Red if a rotation refuses everybody
/// until the server is started again, or if each forged token costs the provider an answer.
#[test]
fn an_unknown_key_has_the_keys_read_again_once_a_minute() {
    const KEYS: &str = "https://keys.example/keys";
    let id = id();
    let (port, _) = verifier(&id, settings());
    assert!(judged(&id, &port, signed_by("one", &KEY, &good(NOW_MS)), NOW_MS).is_ok());
    id.lock()
        .expect("held")
        .keys
        .push(published_ed25519("two", &ANOTHER_KEY));
    let rotated = |now_ms: u64| {
        judged(
            &id,
            &port,
            signed_by("two", &ANOTHER_KEY, &good(now_ms)),
            now_ms,
        )
    };
    assert_eq!(
        rotated(NOW_MS + 59_999),
        refused(ProofRefused::Signature),
        "asked for less than a minute ago"
    );
    assert_eq!(id.lock().expect("held").asked_of(KEYS), 1);
    assert!(rotated(NOW_MS + 60_000).is_ok());
    assert_eq!(id.lock().expect("held").asked_of(KEYS), 2);
    for later in [60_001, 60_002, 119_999] {
        assert_eq!(
            judged(
                &id,
                &port,
                signed_by("three", &KEY, &good(NOW_MS + later)),
                NOW_MS + later
            ),
            refused(ProofRefused::Signature)
        );
    }
    assert_eq!(id.lock().expect("held").asked_of(KEYS), 2);
}

/// A key the provider withdrew is taken as long as the answer it stood in says, and no longer. Red
/// if what was read is held until the server is started again.
#[test]
fn a_withdrawn_key_is_taken_as_long_as_its_answer_says() {
    let id = id();
    id.lock().expect("held").held = Some("max-age=120");
    let (port, _) = verifier(&id, settings());
    let by_one =
        |now_ms: u64| judged(&id, &port, signed_by("one", &KEY, &good(now_ms)), now_ms).map(|_| ());
    assert_eq!(by_one(NOW_MS), Ok(()));
    id.lock().expect("held").keys = vec![published_ed25519("two", &ANOTHER_KEY)];
    assert_eq!(by_one(NOW_MS + 119_999), Ok(()));
    assert_eq!(
        by_one(NOW_MS + 120_000),
        Err(ProofError::Refused(ProofRefused::Signature))
    );
}

/// OpenID Connect Core 1.0, section 10.1: a token that names no key is judged by the only one of
/// its kind, and by none where there are two. Red if one is guessed.
#[test]
fn a_token_that_names_no_key_is_judged_by_the_only_one() {
    let id = id();
    let (port, _) = verifier(&id, settings());
    let text = || {
        token(r#"{"alg":"EdDSA"}"#, &object(&good(NOW_MS)), |message| {
            ed25519::sign(&KEY, message).to_vec()
        })
    };
    assert!(judged(&id, &port, text(), NOW_MS).is_ok());
    id.lock()
        .expect("held")
        .keys
        .push(published_ed25519("two", &ANOTHER_KEY));
    let (port, _) = verifier(&id, settings());
    assert_eq!(
        judged(&id, &port, text(), NOW_MS),
        refused(ProofRefused::Signature)
    );
}

/// A provider that is away judges nobody and refuses nobody, and the first proof after it is back
/// is judged. Red if what failed is held.
#[test]
fn a_provider_that_is_away_is_asked_again() {
    let id = id();
    id.lock().expect("held").away = true;
    let (port, _) = verifier(&id, settings());
    assert_eq!(
        port.verify(&proof("c1"), &awaited(&challenge(), NOW_MS), NOW_MS),
        Err(ProofError::Unavailable(Unjudged::Unreachable))
    );
    assert_eq!(port.sign_in(NOW_MS), Err(Unjudged::Unreachable));
    id.lock().expect("held").away = false;
    assert_eq!(
        port.sign_in(NOW_MS + 1),
        Ok(Some(SignIn {
            authorization_endpoint: "https://id.example/authorize".to_string(),
            parameters: vec![
                ("response_type", "code".to_string()),
                ("client_id", CLIENT.to_string()),
                ("redirect_uri", REDIRECT.to_string()),
                ("scope", "openid".to_string()),
                ("max_age", MAX_AGE_S.to_string()),
                ("code_challenge_method", "S256".to_string()),
            ],
            logout: None,
        }))
    );
    assert!(judged(
        &id,
        &port,
        signed_by("one", &KEY, &good(NOW_MS)),
        NOW_MS + 2
    )
    .is_ok());
}

/// docs/adr/0117, point 9 of the amendment of 2026-12-27: a page is given the address that signs a
/// person out at a provider that publishes one, naming the client and where to go then, as the
/// configuration does; a query the address has is kept, and one that is no address of TLS is as
/// none and costs nobody their sign-in. Red if a page sends a person to an address nobody serves.
#[test]
fn a_page_is_given_where_the_provider_signs_a_person_out() {
    let logout = |published: Option<&str>, signed_out: Option<&str>| {
        let id = id();
        if let Some(address) = published {
            id.lock()
                .expect("held")
                .document
                .insert("end_session_endpoint", format!(r#""{address}""#));
        }
        let (port, _) = verifier(
            &id,
            Settings {
                signed_out: signed_out.map(str::to_string),
                ..settings()
            },
        );
        let sign_in = port.sign_in(NOW_MS).expect("known").expect("a page's");
        sign_in.logout
    };
    let back = Some("https://app.example/out?a=1");
    assert_eq!(
        logout(Some("https://id.example/end"), None).as_deref(),
        Some("https://id.example/end?client_id=the-server")
    );
    assert_eq!(
        logout(Some("https://id.example/end?p=x"), back).as_deref(),
        Some(
            "https://id.example/end?p=x&client_id=the-server\
             &post_logout_redirect_uri=https%3A%2F%2Fapp.example%2Fout%3Fa%3D1"
        )
    );
    assert_eq!(logout(Some("http://id.example/end"), back), None);
    assert_eq!(logout(None, back), None);
}

/// As many calls as the bound are under way at once and no more, one of a kind at a time, and
/// each gives its place back. Red if a place is lost, or the bound is passed.
#[test]
fn no_more_calls_are_under_way_than_the_bound() {
    let under_way = UnderWay::default();
    let of = |number: usize| -> [u8; 32] { Sha256::digest(number.to_be_bytes()).into() };
    let mut turns: Vec<Turn<'_>> = (0..UNDER_WAY_MOST)
        .map(|number| under_way.take(of(number)).expect("a place"))
        .collect();
    assert!(under_way.take(of(UNDER_WAY_MOST)).is_none());
    turns.pop();
    assert!(under_way.take(of(0)).is_none(), "it is being asked");
    assert!(under_way.take(of(UNDER_WAY_MOST)).is_some());
}

/// Red if a setting that can name no provider is found only at the first login.
#[test]
fn settings_that_name_no_provider_are_refused() {
    let made = |settings: Settings| {
        OpenIdConnect::new(settings, sce_rust_tls::default_provider(), |_| {}).err()
    };
    assert_eq!(made(settings()), None);
    for issuer in ["http://id.example", "https://id.example/?a=b", "id.example"] {
        assert_eq!(
            made(Settings {
                issuer: issuer.to_string(),
                ..settings()
            }),
            Some(SettingsError::Issuer)
        );
    }
    for redirect in ["/signed-in", "https://app.example/#in", ":x"] {
        assert_eq!(
            made(Settings {
                redirect: redirect.to_string(),
                ..settings()
            }),
            Some(SettingsError::Redirect)
        );
        assert_eq!(
            made(Settings {
                signed_out: Some(redirect.to_string()),
                ..settings()
            }),
            Some(SettingsError::SignedOut)
        );
    }
    assert_eq!(
        made(Settings {
            client_secret: Zeroizing::new(String::new()),
            ..settings()
        }),
        Some(SettingsError::Empty("client_secret"))
    );
    assert!(matches!(
        made(Settings {
            authorities: vec![vec![1, 2, 3]],
            ..settings()
        }),
        Some(SettingsError::Transport(_))
    ));
}

/// Serve `answer` to every request over TLS on a loopback port, under a certificate of
/// `authority`, and answer the port.
fn served(authority: &TestAuthority, answer: impl Fn(&str, u16) -> String + Send + 'static) -> u16 {
    let (chain, key) = authority.issue("127.0.0.1");
    let config = rustls::ServerConfig::builder_with_provider(sce_rust_tls::default_provider())
        .with_safe_default_protocol_versions()
        .expect("the protocol's versions")
        .with_no_client_auth()
        .with_single_cert(
            chain.into_iter().map(CertificateDer::from).collect(),
            PrivateKeyDer::try_from(key).expect("a key"),
        )
        .expect("a certificate");
    let config = Arc::new(config);
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let port = listener.local_addr().expect("its address").port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { return };
            let connection =
                rustls::ServerConnection::new(Arc::clone(&config)).expect("a connection");
            let mut stream = rustls::StreamOwned::new(connection, stream);
            let mut head = Vec::new();
            let mut byte = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                head.push(byte[0]);
            }
            let head = String::from_utf8_lossy(&head).into_owned();
            // A client that does not believe the certificate has gone, and is told nothing.
            let _ = stream.write_all(answer(&head, port).as_bytes());
            let _ = stream.flush();
        }
    });
    port
}

/// A provider of an intranet is reached over TLS where the configuration names its network and its
/// authority, and not where either is left out; and an answer that sends elsewhere is not followed.
/// Red if a private address is reached unasked, a certificate nobody vouches for is believed, or a
/// redirect is taken.
#[test]
fn a_provider_of_an_intranet_is_reached_where_the_configuration_says_so() {
    let authority = TestAuthority::new("the intranet");
    let port = served(&authority, |head, port| {
        let at = format!("https://127.0.0.1:{port}");
        let (status, body) = if head.starts_with("GET /.well-known/openid-configuration ") {
            (
                "200 OK",
                format!(
                    r#"{{"issuer":"{at}","authorization_endpoint":"{at}/authorize","token_endpoint":"{at}/token","jwks_uri":"{at}/keys","id_token_signing_alg_values_supported":["EdDSA"]}}"#
                ),
            )
        } else if head.starts_with("GET /keys ") {
            (
                "200 OK",
                format!(r#"{{"keys":[{}]}}"#, published_ed25519("one", &KEY)),
            )
        } else {
            (
                "302 Found\r\nLocation: /.well-known/openid-configuration",
                String::new(),
            )
        };
        format!(
            "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    });
    let issuer = format!("https://127.0.0.1:{port}");
    let loopback = IpNetwork::new("127.0.0.0".parse().expect("an address"), 8).expect("a network");
    let made = |authorities: Vec<Vec<u8>>, reaching: Vec<IpNetwork>| {
        OpenIdConnect::new(
            Settings {
                issuer: issuer.clone(),
                authorities,
                reaching,
                ..settings()
            },
            sce_rust_tls::default_provider(),
            |_| {},
        )
        .expect("a verifier")
    };
    let reached = made(vec![authority.der()], vec![loopback]);
    assert_eq!(
        reached
            .sign_in(NOW_MS)
            .map(|sign_in| sign_in.map(|sign_in| sign_in.authorization_endpoint)),
        Ok(Some(format!("{issuer}/authorize")))
    );
    assert_eq!(
        reached.verify(&proof("c1"), &awaited(&challenge(), NOW_MS), NOW_MS),
        invalid(),
        "a redirect of the token endpoint is not followed"
    );
    assert_eq!(
        made(vec![authority.der()], Vec::new()).sign_in(NOW_MS),
        Err(Unjudged::ProviderInvalid),
        "no network was named"
    );
    assert_eq!(
        made(Vec::new(), vec![loopback]).sign_in(NOW_MS),
        Err(Unjudged::Unreachable),
        "nobody vouches for its certificate"
    );
}

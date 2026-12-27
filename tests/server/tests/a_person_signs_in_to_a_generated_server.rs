// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A generated server proves the person an instance acts for by the identity provider its
//! configuration names (docs/adr/0116, the amendment of 2026-12-27;
//! tests/server/deployments/club).
//!
//! The provider is the scenario's own, on a loopback port over TLS under an authority of its own,
//! which the configuration names with the network it stands in: it publishes its document and its
//! key, and redeems each code once. The client is the scenario too: the page, which reads from the
//! server what it signs a person in with, and the instance, which joins, proves the person and asks.
//!
//! The parts are each held where they are built (`sce_rust_mesh::https::principal`,
//! `sce_rust_server::identity`); what is asked here is that the program the generator wrote puts
//! them together as its deployment says.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use sce_forge_runtime::codec::Bounded;
use sce_rust_crypto::ed25519::{self, KeyPair};
use sce_rust_crypto::secret_file;
use sce_rust_mesh::generated::envelope::Envelope;
use sce_rust_mesh::generated::pattern_kind::PatternKind;
use sce_rust_mesh::generated::payload_codec::PayloadCodec;
use sce_rust_mesh::https::adapter::{AdapterSettings, HyperTransport, ProxyPolicy};
use sce_rust_mesh::https::conformance::TestAuthority;
use sce_rust_mesh::https::freshness::FRESH_HEADER;
use sce_rust_mesh::https::principal::{Challenge, Offering};
use sce_rust_mesh::https::server::server_tls;
use sce_rust_mesh::https::signature::{
    content_digest, normalize_target_uri, RequestSigner, CONTENT_DIGEST_HEADER, NONCE_HEADER,
};
use sce_rust_mesh::https::{
    entity_tag, incarnation_of, split_sequence, HttpsRequest, HttpsResponse, HttpsTransport,
    RequestMethod, ACK_HEADER, CONTENT_TYPE, ETAG_HEADER, HOLD_HEADER, IF_MATCH_HEADER,
    JOINING_HEADER, JOINING_PROOF, MARK_HEADER,
};
use sce_rust_runtime::json::{self, Value};
use sce_server_suite::process::{Program, ServerOptions, ServerProcess};
use sce_server_suite::scratch::Scratch;
use sce_server_suite::wire;

const SERVER: Program = sce_server_suite::program!(club);

/// The address the deployment declares, by which the server says where it took it.
const LISTEN: &str = "127.0.0.1:9441";

/// The open machine, its one instance here, and the machine they ask.
const GUEST: &str = "guest";
const INSTANCE: &str = "g1";
const CLUB: &str = "club";

/// How long the server may take to serve, and to answer.
const PATIENCE: Duration = Duration::from_secs(60);

/// The seeds of the key the provider signs its tokens by, and of the instance's.
const PROVIDER_KEY: [u8; 32] = [7; 32];
const INSTANCE_KEY: [u8; 32] = [1; 32];

/// The application as the provider knows it.
const CLIENT_ID: &str = "the-club";
const REDIRECT: &str = "https://club.example/signed-in";

/// A verifier of PKCE, which only its server is told of.
const CODE_VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

/// The identity provider: the token each code is redeemed for, once.
struct Provider {
    issuer: String,
    codes: Arc<Mutex<BTreeMap<String, String>>>,
}

impl Provider {
    /// Serve on a loopback port under a certificate of `authority`.
    fn start(authority: &TestAuthority) -> Provider {
        let (chain, key) = authority.issue("127.0.0.1");
        let tls = server_tls(chain, key, None, sce_rust_tls::default_provider())
            .expect("the provider's TLS");
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        let port = listener.local_addr().expect("its address").port();
        let issuer = format!("https://127.0.0.1:{port}");
        let codes: Arc<Mutex<BTreeMap<String, String>>> = Arc::default();
        let provider = Provider {
            issuer: issuer.clone(),
            codes: Arc::clone(&codes),
        };
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                let connection =
                    rustls::ServerConnection::new(Arc::clone(&tls)).expect("a connection");
                let mut stream = rustls::StreamOwned::new(connection, stream);
                let Some((head, body)) = request_of(&mut stream) else {
                    continue;
                };
                let (status, answer) = answer(&issuer, &codes, &head, &body);
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                    answer.len()
                );
                let _ = stream.flush();
            }
        });
        provider
    }

    /// The code the provider sends the person back with, once they signed in for `nonce`.
    fn signs_in(&self, code: &str, subject: &str, nonce: &str) {
        let now = unix_ms() / 1_000;
        let claims = format!(
            r#"{{"iss":{},"sub":"pairwise","oid":{},"aud":"{CLIENT_ID}","nonce":{},"iat":{now},"exp":{},"auth_time":{now}}}"#,
            json::quote(&self.issuer),
            json::quote(subject),
            json::quote(nonce),
            now + 3_600,
        );
        let signed = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(r#"{"alg":"EdDSA","kid":"one"}"#),
            URL_SAFE_NO_PAD.encode(claims)
        );
        let signature = URL_SAFE_NO_PAD.encode(ed25519::sign(&PROVIDER_KEY, signed.as_bytes()));
        self.codes
            .lock()
            .expect("the provider's codes")
            .insert(code.to_string(), format!("{signed}.{signature}"));
    }
}

/// The head and the body of the request `stream` carries; `None` for a client that went away.
fn request_of(stream: &mut impl Read) -> Option<(String, String)> {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).ok()?;
        head.push(byte[0]);
    }
    let head = String::from_utf8(head).ok()?;
    let length = head
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.trim().parse().ok())
        .unwrap_or(0);
    let mut body = vec![0u8; length];
    stream.read_exact(&mut body).ok()?;
    Some((head, String::from_utf8(body).ok()?))
}

fn answer(
    issuer: &str,
    codes: &Mutex<BTreeMap<String, String>>,
    head: &str,
    body: &str,
) -> (&'static str, String) {
    if head.starts_with("GET /.well-known/openid-configuration ") {
        return (
            "200 OK",
            format!(
                r#"{{"issuer":"{issuer}","authorization_endpoint":"{issuer}/authorize","token_endpoint":"{issuer}/token","end_session_endpoint":"{issuer}/end","jwks_uri":"{issuer}/keys","id_token_signing_alg_values_supported":["EdDSA"],"code_challenge_methods_supported":["S256"]}}"#
            ),
        );
    }
    if head.starts_with("GET /keys ") {
        return (
            "200 OK",
            format!(
                r#"{{"keys":[{{"kty":"OKP","crv":"Ed25519","use":"sig","kid":"one","x":"{}"}}]}}"#,
                URL_SAFE_NO_PAD.encode(ed25519::public_key_of(&PROVIDER_KEY))
            ),
        );
    }
    assert!(head.starts_with("POST /token "), "{head}");
    let field = |name: &str| {
        body.split('&')
            .filter_map(|field| field.split_once('='))
            .find_map(|(held, value)| (held == name).then_some(value))
    };
    let redeemed = field("code")
        .filter(|_| field("code_verifier") == Some(CODE_VERIFIER))
        .and_then(|code| codes.lock().expect("the provider's codes").remove(code));
    match redeemed {
        Some(token) => (
            "200 OK",
            format!(r#"{{"access_token":"a","token_type":"Bearer","id_token":"{token}"}}"#),
        ),
        None => (
            "400 Bad Request",
            r#"{"error":"invalid_grant"}"#.to_string(),
        ),
    }
}

/// The configuration of the server in `scratch`, every file it names written beside it.
fn configured(scratch: &Scratch, provider: &Provider, authority: &TestAuthority) -> ServerOptions {
    let secret = |name: &str, contents: &[u8]| {
        secret_file::create(&scratch.path().join(name), name, contents)
            .unwrap_or_else(|error| panic!("{error}"));
    };
    secret("wrapping.key", &[0x4b; 32]);
    secret("door.key", &[0x51; 32]);
    secret("client.secret", b"known to two\n");
    std::fs::write(scratch.path().join("provider.der"), authority.der())
        .expect("the provider's authority");
    ServerOptions {
        members: vec![
            (
                "key_encryption_key",
                r#"{"file": "wrapping.key"}"#.to_string(),
            ),
            (
                "keys",
                r#"{"signing": {"club-door": {"file": "door.key"}}}"#.to_string(),
            ),
            (
                "identity",
                format!(
                    r#"{{"issuer": "{}", "client_id": "{CLIENT_ID}",
                        "client_secret": {{"file": "client.secret"}}, "redirect": "{REDIRECT}",
                        "max_age_s": 600, "person_ttl_ms": 600000, "subject": "oid",
                        "authorities": "provider.der", "reaching": ["127.0.0.0/8"]}}"#,
                    provider.issuer
                ),
            ),
        ],
        ..ServerOptions::new(SERVER, scratch.store())
    }
}

/// The process of `options`, which may end before it serves.
fn started(options: &ServerOptions) -> ServerProcess {
    ServerProcess::start(options)
        .unwrap_or_else(|error| panic!("the server did not start: {error}"))
}

/// The instance: its key, the freshness value it was last given, and how many exchanges it made.
struct Guest {
    port: HyperTransport,
    signer: RequestSigner,
    url: String,
    fresh: Option<String>,
    exchanges: u64,
}

impl Guest {
    fn new(server: SocketAddr) -> Guest {
        Guest {
            port: HyperTransport::new(
                AdapterSettings {
                    proxy: ProxyPolicy::Direct,
                    ..AdapterSettings::default()
                },
                sce_rust_tls::default_provider(),
            )
            .expect("the reference adapter"),
            signer: RequestSigner::new(KeyPair::from_seed(&INSTANCE_KEY)),
            url: format!("http://{server}/sce-mesh/1/{GUEST}/{INSTANCE}"),
            fresh: None,
            exchanges: 0,
        }
    }

    /// One exchange, under the freshness value the server gives.
    fn send(&mut self, body: &[u8], extra: &[(&str, String)]) -> HttpsResponse {
        self.ask(RequestMethod::Post, body, extra)
    }

    /// [`Self::send`], a request of `method`.
    fn ask(
        &mut self,
        method: RequestMethod,
        body: &[u8],
        extra: &[(&str, String)],
    ) -> HttpsResponse {
        let before = self.fresh.clone();
        let response = self.exchange(method, body, extra);
        self.fresh = response
            .header(FRESH_HEADER)
            .map(str::to_string)
            .or(self.fresh.take());
        // A server that was not told its value answers with it, and has judged nothing else.
        if response.status == 401 && before.is_none() && self.fresh.is_some() {
            return self.exchange(method, body, extra);
        }
        response
    }

    fn exchange(
        &mut self,
        method: RequestMethod,
        body: &[u8],
        extra: &[(&str, String)],
    ) -> HttpsResponse {
        self.exchanges += 1;
        let mut headers = vec![
            ("Content-Type".to_string(), CONTENT_TYPE.to_string()),
            (ACK_HEADER.to_string(), "0".to_string()),
            (HOLD_HEADER.to_string(), "200".to_string()),
            (NONCE_HEADER.to_string(), format!("n{}", self.exchanges)),
            (CONTENT_DIGEST_HEADER.to_string(), content_digest(body)),
        ];
        headers.extend(
            self.fresh
                .iter()
                .map(|value| (FRESH_HEADER.to_string(), value.clone())),
        );
        headers.extend(
            extra
                .iter()
                .map(|(name, value)| ((*name).to_string(), value.clone())),
        );
        let target = normalize_target_uri(&self.url).expect("a URL");
        let seconds = i64::try_from(unix_ms() / 1_000).unwrap_or(i64::MAX);
        let signed = self
            .signer
            .sign(method, &target, &headers, seconds)
            .expect("every covered field");
        headers.extend(signed);
        self.port
            .exchange(HttpsRequest {
                method,
                url: self.url.clone(),
                headers,
                body: body.to_vec(),
                timeout: Duration::from_secs(30),
            })
            .expect("a response")
    }
}

impl Guest {
    /// A join that says a proof follows: the fields that name its offer, and the nonce the person
    /// signs in with for it.
    fn offered(&mut self) -> ([(&'static str, String); 2], String) {
        let offered = self.send(&[], &[(JOINING_HEADER, JOINING_PROOF.to_string())]);
        assert_eq!(offered.status, 200, "a join that says a proof follows");
        let offer = offered
            .header(ETAG_HEADER)
            .and_then(incarnation_of)
            .expect("an offer");
        let under = [
            (IF_MATCH_HEADER, entity_tag(offer)),
            (MARK_HEADER, "1".to_string()),
        ];
        let nonce = Challenge::of(&Offering {
            server: CLUB,
            machine: GUEST,
            instance: INSTANCE,
            key: self.signer.key_id(),
            incarnation: offer,
        })
        .text();
        (under, nonce)
    }
}

/// What `GET path` of `server` is answered with: the status line, and the body as JSON.
fn page(server: SocketAddr, path: &str) -> (String, Value) {
    let mut stream = TcpStream::connect(server).expect("a connection to the server");
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: club\r\nConnection: close\r\n\r\n"
    )
    .expect("a request");
    let mut answer = String::new();
    stream.read_to_string(&mut answer).expect("an answer");
    let (head, body) = answer.split_once("\r\n\r\n").expect("a head and a body");
    let status = head.lines().next().unwrap_or_default().to_string();
    (status, json::parse(body).unwrap_or(Value::Null))
}

/// The text at `name` of an object.
fn text<'a>(object: &'a Value, name: &str) -> &'a str {
    let Value::Object(members) = object else {
        panic!("{object:?} is no object");
    };
    match members.iter().find(|(held, _)| held.as_str() == name) {
        Some((_, Value::Text(text))) => text,
        other => panic!("{name} of {object:?} is {other:?}"),
    }
}

/// The event `club.enter` of the instance, numbered `number` in its incarnation.
fn enter(number: u64) -> Vec<u8> {
    Envelope {
        id: (&[0x51u8; 16]).into(),
        source: Bounded::try_from(GUEST).expect("a machine's name"),
        instance: Some(Bounded::try_from(INSTANCE).expect("an instance's id")),
        event_type: Bounded::try_from("club.enter").expect("an event's name"),
        pattern: PatternKind::FireForget,
        datacontenttype: PayloadCodec::Json,
        data: Bounded::try_from(&br#"{"key":"front"}"#[..]).expect("an event's data"),
        sequence_no: Some(number),
        ..Envelope::new()
    }
    .encode_to_vec()
}

/// Red if the generated program is not told its identity provider, tells a page nothing to sign a
/// person in with, takes a join that announces no proof though its deployment requires one, binds
/// a person the provider did not say, or does not tell its machine whom an event is said for; and
/// if it goes on with that store once its configuration reads the person from another claim.
#[test]
fn an_instance_acts_for_the_person_the_provider_signed_in() {
    let scratch = Scratch::new("club-person");
    let authority = TestAuthority::new("the club's provider");
    let provider = Provider::start(&authority);
    let options = configured(&scratch, &provider, &authority);
    let server = started(&options);
    server
        .await_ready(PATIENCE)
        .unwrap_or_else(|why| panic!("{why}"));
    let address = server.address(LISTEN).unwrap_or_else(|why| panic!("{why}"));

    // The page is given where to send the person, and what the server will judge by.
    let (status, signs_in) = page(address, "/sce-mesh/login/guest");
    assert!(status.contains("200"), "{status}");
    assert_eq!(
        text(&signs_in, "authorization_endpoint"),
        format!("{}/authorize", provider.issuer)
    );
    let Value::Object(members) = &signs_in else {
        panic!("{signs_in:?}")
    };
    let (_, parameters) = members
        .iter()
        .find(|(name, _)| name.as_str() == "parameters")
        .expect("the parameters of the request");
    for (name, value) in [
        ("response_type", "code"),
        ("client_id", CLIENT_ID),
        ("redirect_uri", REDIRECT),
        ("scope", "openid"),
        ("max_age", "600"),
        ("code_challenge_method", "S256"),
    ] {
        assert_eq!(text(parameters, name), value, "{name}");
    }
    assert_eq!(
        text(&signs_in, "logout"),
        format!("{}/end?client_id={CLIENT_ID}", provider.issuer)
    );
    assert_eq!(
        signs_in.member("person_ms"),
        Some(&Value::Number("600000".to_string())),
        "how long a person stands"
    );
    let (status, _) = page(address, "/sce-mesh/login/club");
    assert!(status.contains("404"), "{status}");

    // The deployment takes no guest for nobody.
    let mut guest = Guest::new(address);
    let refused = guest.send(&[], &[]);
    assert_eq!(refused.status, 401);
    assert!(
        refused
            .header("WWW-Authenticate")
            .is_some_and(|said| said.contains("proof_required")),
        "{:?}",
        refused.headers
    );

    let (under, nonce) = guest.offered();
    let proof = |code: &str| {
        format!(r#"{{"code":"{code}","code_verifier":"{CODE_VERIFIER}"}}"#).into_bytes()
    };

    // A login made for another offer proves nobody here, and the offer stands.
    provider.signs_in("stolen", "mallory", "another nonce");
    let refused = guest.send(&proof("stolen"), &under);
    assert_eq!(refused.status, 401);
    assert!(
        refused
            .header("WWW-Authenticate")
            .is_some_and(|said| said.contains("invalid_proof")),
        "{:?}",
        refused.headers
    );
    provider.signs_in("fresh", "alice", &nonce);
    assert_eq!(guest.send(&proof("fresh"), &under).status, 200);

    // The machine is told whom the event is said for, which nothing of it said.
    let mut response = guest.send(&enter(1), &under);
    let deadline = Instant::now() + PATIENCE;
    let entered = loop {
        assert_eq!(response.status, 200);
        let entered = split_sequence(&response.body)
            .into_iter()
            .filter_map(wire::read)
            .find(|seen| seen.event == "club.entered");
        if let Some(entered) = entered {
            break entered;
        }
        assert!(Instant::now() < deadline, "the club did not answer in time");
        response = guest.send(&[], &under);
    };
    let data = json::parse(&entered.data).expect("an event's data");
    assert_eq!(text(&data, "key"), "front");
    assert_eq!(text(&data, "who"), "alice");

    // Whoever signs out stands no more, and may sign in again.
    let leave = |guest: &mut Guest| guest.ask(RequestMethod::Delete, &[], &under).status;
    assert_eq!(leave(&mut guest), 200);
    assert_eq!(guest.send(&enter(2), &under).status, 412);
    assert_eq!(leave(&mut guest), 412, "a leave repeated");
    let (under, nonce) = guest.offered();
    provider.signs_in("again", "alice", &nonce);
    assert_eq!(guest.send(&proof("again"), &under).status, 200);

    // Whom the members of the store act for was read from one claim, so a server that reads
    // another is not started over it, until its operator says that it replaces the one before.
    server.stop(PATIENCE);
    let mut other = options;
    for (_, value) in &mut other.members {
        *value = value.replace(r#""subject": "oid""#, r#""subject": "sub""#);
    }
    let refused = started(&other)
        .await_ready(PATIENCE)
        .expect_err("a server that reads another claim");
    assert!(
        refused.contains("identity.subject") && refused.contains("oid"),
        "{refused}"
    );
    other.members.push((
        "settled",
        r#"{"identity.subject": {"replaces": "oid"}}"#.to_string(),
    ));
    let server = started(&other);
    server
        .await_ready(PATIENCE)
        .unwrap_or_else(|why| panic!("{why}"));
    let address = server.address(LISTEN).unwrap_or_else(|why| panic!("{why}"));
    let ended = Guest::new(address).send(&[], &under);
    assert_eq!(ended.status, 412, "nobody acts for a person read otherwise");
}

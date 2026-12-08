// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A person signs in through an identity provider by the standard seam
//! `sce:std/auth/identity.scxml` (docs/adr/0212), which this crate's build
//! script generated with its two records and its two enumerations, over the
//! body the crate gives. The world below the seam is a provider double: a
//! flow store and the configuration of one provider, the host's side, over a
//! model of the provider itself and a clock the test moves.
//!
//! The double makes every refusal from its cause and scripts none: a token
//! is `signature_invalid` because the provider signed it with a key it does
//! not publish. What stands for a signature is the name of the key, and what
//! stands for the `S256` challenge of a verifier is [`toy_s256`], as the
//! keystore of the signer's test stands in for a MAC: the double tests the
//! seam, the body and the statechart, and is no test of a host's adapter.
//!
//! # What is held
//!
//! - The statechart `documents/login.scxml` begins a flow, keeps the flow id,
//!   finishes the flow and reads the record field by field: it admits a
//!   person the provider verified, by its own rule over the claims, and ends
//!   in `refused`, `unbegun` or `broken` as the calls answered.
//! - `begin` answers an address and a flow id and nothing the host drew, and
//!   each of its four refusals answers neither.
//! - `finish` answers the claims of a verified token, and each of its
//!   fourteen refusals from its cause, with no claim: a person who declined
//!   is `declined`, and a refusal of the provider's own is
//!   `provider_refused`, each by the code the provider answered.
//! - A flow lives as long as its `begin` said, and a `begin` that asks for
//!   no second or for more than an hour opens none.
//! - What a `begin` asks of the authentication, a maximum age and a list of
//!   context classes, is sent to the provider and kept with the flow, and
//!   `finish` judges the token against it and against nothing else: the
//!   host's configuration holds no such rule, and a flow that asked nothing
//!   is refused for nothing of its authentication.
//! - A verified answer carries when and in which class the person was
//!   authenticated, each absent where the token does not say.
//! - `multi_factor` is read from the methods the token names, by the table
//!   of docs/adr/0212, D4.
//! - A flow is finished at most once; a refusal of the flow spends nothing,
//!   and every other answer spends it; a flow id no begin answered is
//!   `unknown_flow`.
//! - A body that hands a claim back with a refusal breaks the postcondition
//!   the caller checks after it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use sce_portable_bytes::{BoundedList, Inline, SceString};
use sce_seam_consumer::generated::identity::{
    Identity, IdentityCaller, IdentityCalls, IdentityFault, IdentityText1024, IdentityText2048,
    IdentityText254, IdentityText256, IdentityText64, IdentityText8192,
    IdentityTextIdentityCallback, IdentityWorld,
};
use sce_seam_consumer::generated::identity_begin_outcome::IdentityBeginOutcome;
use sce_seam_consumer::generated::identity_begun::IdentityBegunPayload;
use sce_seam_consumer::generated::identity_finish_outcome::IdentityFinishOutcome;
use sce_seam_consumer::generated::identity_finished::IdentityFinishedPayload;
use sce_seam_consumer::generated::login_sm::{LoginActions, LoginPolicy, LoginSeams, LoginState};
use sce_seam_consumer::host_identity::HostIdentity;

/// The clock a caller times its calls by, in microseconds.
type Clock = Box<dyn FnMut() -> u64>;

/// A clock that does not move: every call returns in no time.
fn still() -> Clock {
    Box::new(|| 0_u64)
}

/// The id the host's configuration names the provider by.
const PROVIDER: &str = "corp";
/// The provider's issuer, as the host's configuration holds it.
const ISSUER: &str = "https://id.example";
/// The client id the provider knows this service by.
const CLIENT: &str = "app-1";
/// The one redirect the provider's configuration admits.
const REDIRECT: &str = "https://app.example/callback";
/// The key the provider publishes and signs with.
const KEY: &str = "key-2026";
/// The host's wall clock as a run starts, in milliseconds since 1970.
const T0: i64 = 1_800_000_000_000;
/// How long the benches ask a flow to live, in seconds.
const LIFETIME_S: u32 = 600;
/// That lifetime in milliseconds, the unit of the double's clock.
const LIFETIME_MS: i64 = 600_000;
/// The clock skew the double's host admits of a token.
const SKEW_MS: i64 = 120_000;

/// A text of the seam, of the bound its place declares.
fn text<const N: usize>(value: &str) -> SceString<N, Inline> {
    SceString::from_text(value).expect("a text within its bound")
}

/// The authentication context classes a `begin` asks for, as the seam holds
/// them: at most eight, each a text of at most 256 bytes.
type Classes = BoundedList<IdentityText256, 8, Inline>;

/// The classes `asked`, in their order, as `begin` is given them.
fn classes(asked: &[&str]) -> Classes {
    Classes::try_from_iter(asked.iter().copied().map(text))
        .expect("no more classes than the seam holds")
}

/// The value of the parameter `name` in the query `text` carries, after its
/// `?` where it has one. Nothing the double writes needs an escape.
fn query_value<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let query = text.split_once('?').map_or(text, |(_, query)| query);
    query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key == name).then_some(value)
    })
}

/// A stand-in for the `S256` challenge of a verifier (RFC 7636), a function
/// of the verifier alone that does not show it.
fn toy_s256(verifier: &str) -> String {
    let mut mixed: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in verifier.bytes() {
        mixed = (mixed ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{mixed:016x}")
}

/// Whether the methods a token names record more than one factor, by the
/// table of docs/adr/0212, D4 (RFC 8176, section 2): the provider's own
/// statement `mfa`, or methods of at least two of the classes knowledge,
/// possession and inherence. A method of no class, and one the registry does
/// not hold, counts for nothing.
fn records_several_factors(methods: &[&str]) -> bool {
    const KNOWLEDGE: &[&str] = &["pwd", "pin", "kba"];
    const POSSESSION: &[&str] = &["hwk", "swk", "otp", "sms", "tel", "sc", "pop"];
    const INHERENCE: &[&str] = &["face", "fpt", "iris", "retina", "vbm"];
    let classes = [KNOWLEDGE, POSSESSION, INHERENCE]
        .iter()
        .filter(|class| methods.iter().any(|method| class.contains(method)))
        .count();
    methods.contains(&"mfa") || classes >= 2
}

/// The outcome of `finish` for the `error` an authentication response
/// carries, by the table of docs/adr/0212, D5: the person did not complete
/// the sign-in, the provider cannot serve now, the authentication the flow
/// asked for was not met, or, for every other code, the provider refused the
/// request. `asked` says whether the flow's `begin` asked anything of the
/// authentication: a provider's word that a requirement was not met, of a
/// flow that asked none, answers nothing the host sent, and is the alarm.
fn outcome_of_error(error: &str, asked: bool) -> IdentityFinishOutcome {
    match error {
        "access_denied"
        | "login_required"
        | "consent_required"
        | "interaction_required"
        | "account_selection_required" => IdentityFinishOutcome::Declined,
        "server_error" | "temporarily_unavailable" => IdentityFinishOutcome::ProviderUnreachable,
        "unmet_authentication_requirements" if asked => IdentityFinishOutcome::AuthenticationUnmet,
        _ => IdentityFinishOutcome::ProviderRefused,
    }
}

/// A person as the provider knows them.
#[derive(Debug, Clone)]
struct Person {
    subject: &'static str,
    email: &'static str,
    email_verified: bool,
    name: &'static str,
}

/// A person whose email the provider has verified.
fn ada() -> Person {
    Person {
        subject: "248289761001",
        email: "ada@corp.example",
        email_verified: true,
        name: "Ada Lovelace",
    }
}

/// What the provider keeps of a person who signed in for one request: the
/// code it sent back, the challenge and the nonce of the request, and whether
/// the code was redeemed.
#[derive(Debug, Clone)]
struct Grant {
    code: String,
    challenge: String,
    nonce: String,
    person: Person,
    redeemed: bool,
}

/// A token as the provider answered it: whether it can be read at all, the
/// key that signed it, and its claims.
#[derive(Debug, Clone)]
struct Token {
    readable: bool,
    key: &'static str,
    issuer: &'static str,
    audience: &'static str,
    subject: &'static str,
    email: &'static str,
    email_verified: bool,
    name: &'static str,
    nonce: String,
    issued_ms: i64,
    expires_ms: i64,
    /// When the person was authenticated, where the token says.
    auth_ms: Option<i64>,
    /// The context class of that authentication, where the token names one.
    class: Option<&'static str>,
    methods: Vec<&'static str>,
}

/// The provider, the other party: it authenticates a person for a request,
/// sends back a code, and answers a token for the code once, to whoever shows
/// the verifier of the request's challenge. How it answers is a test's to
/// set.
#[derive(Debug)]
struct Provider {
    /// Whether the host reaches it.
    reachable: bool,
    /// The key it signs a token with.
    signs_with: &'static str,
    /// The issuer it writes into a token.
    names_itself: &'static str,
    /// The audience it writes into a token.
    addresses: &'static str,
    /// How far its clock is ahead of the host's.
    ahead_ms: i64,
    /// How long a token it issues is valid.
    token_life_ms: i64,
    /// Whether a token carries the nonce of its request.
    echoes_nonce: bool,
    /// The class of the authentication it records, if it names one. It
    /// records the authentication it made, whatever the request asked for:
    /// whether that meets the request is the host's to judge.
    class: Option<&'static str>,
    /// How long before it issues a token it authenticated the person.
    authenticated_ago_ms: i64,
    /// Whether a token says when the person was authenticated.
    dates_authentication: bool,
    /// The methods of the authentication it records.
    methods: Vec<&'static str>,
    /// Whether it answers a token nobody can read.
    garbles: bool,
    grants: Vec<Grant>,
    /// How many codes it has redeemed.
    redeemed: u32,
}

impl Provider {
    /// A provider that answers as its configuration at the host expects.
    fn new() -> Self {
        Self {
            reachable: true,
            signs_with: KEY,
            names_itself: ISSUER,
            addresses: CLIENT,
            ahead_ms: 0,
            token_life_ms: 300_000,
            echoes_nonce: true,
            class: Some("password"),
            authenticated_ago_ms: 0,
            dates_authentication: true,
            methods: vec!["pwd"],
            garbles: false,
            grants: Vec::new(),
            redeemed: 0,
        }
    }

    /// `person` follows `address` and signs in: the callback the provider
    /// sends them back with, a code and the state of the request.
    fn authorize(&mut self, address: &str, person: &Person) -> String {
        let state = query_value(address, "state").expect("the request carries a state");
        let nonce = query_value(address, "nonce").expect("the request carries a nonce");
        let challenge =
            query_value(address, "code_challenge").expect("the request carries a challenge");
        assert_eq!(
            query_value(address, "code_challenge_method"),
            Some("S256"),
            "the challenge is S256 and never plain"
        );
        let code = format!("code-{}", self.grants.len() + 1);
        self.grants.push(Grant {
            code: code.clone(),
            challenge: challenge.to_string(),
            nonce: nonce.to_string(),
            person: person.clone(),
            redeemed: false,
        });
        format!("code={code}&state={state}")
    }

    /// The token for `code`, to whoever shows the verifier of its request's
    /// challenge, once: `None` for a code it did not give, one it redeemed
    /// before, and a verifier of another request.
    fn token(&mut self, code: &str, verifier: &str, now_ms: i64) -> Option<Token> {
        let grant = self.grants.iter_mut().find(|grant| grant.code == code)?;
        if grant.redeemed || grant.challenge != toy_s256(verifier) {
            return None;
        }
        grant.redeemed = true;
        let issued_ms = now_ms + self.ahead_ms;
        let token = Token {
            readable: !self.garbles,
            key: self.signs_with,
            issuer: self.names_itself,
            audience: self.addresses,
            subject: grant.person.subject,
            email: grant.person.email,
            email_verified: grant.person.email_verified,
            name: grant.person.name,
            nonce: if self.echoes_nonce {
                grant.nonce.clone()
            } else {
                "nonce-of-another-request".to_string()
            },
            issued_ms,
            expires_ms: issued_ms + self.token_life_ms,
            auth_ms: self
                .dates_authentication
                .then_some(issued_ms - self.authenticated_ago_ms),
            class: self.class,
            methods: self.methods.clone(),
        };
        self.redeemed += 1;
        Some(token)
    }
}

/// The callback the provider sends a person who followed `address` back
/// with when it answers the request with `error` and no code.
fn sent_back_with(address: &str, error: &str) -> String {
    let state = query_value(address, "state").expect("the request carries a state");
    format!("error={error}&state={state}")
}

/// A flow the host's store holds: its id, what the host drew for it, when it
/// was opened, how long its `begin` said it may live, and what its `begin`
/// asked of the authentication.
#[derive(Debug, Clone)]
struct Flow {
    id: String,
    state: String,
    nonce: String,
    verifier: String,
    redirect: String,
    opened_ms: i64,
    lifetime_ms: i64,
    /// The oldest authentication the flow takes, in seconds, if it asked.
    max_age_s: Option<u32>,
    /// The context classes the flow takes, none where any will do.
    classes: Vec<String>,
    spent: bool,
}

impl Flow {
    /// Whether the flow's `begin` asked anything of the authentication.
    fn asked(&self) -> bool {
        self.max_age_s.is_some() || !self.classes.is_empty()
    }

    /// Whether the authentication `token` records is what the flow's `begin`
    /// asked, read at the host's clock `now` (OpenID Connect Core 1.0, section
    /// 3.1.3.7, steps 12 and 13): no older than the maximum age, within the
    /// skew, and dated at all, where an age was asked; and of one of the
    /// classes, where classes were.
    fn is_met_by(&self, token: &Token, now: i64) -> bool {
        let young_enough = self.max_age_s.is_none_or(|max_age_s| {
            token
                .auth_ms
                .is_some_and(|auth_ms| now - auth_ms <= i64::from(max_age_s) * 1000 + SKEW_MS)
        });
        let of_a_class_asked = self.classes.is_empty()
            || token
                .class
                .is_some_and(|class| self.classes.iter().any(|one| one == class));
        young_enough && of_a_class_asked
    }
}

/// The world below the seam, the host's side: its configuration of one
/// provider, its flow store, and its hold on the provider and the clock. It
/// remembers a flow it spent and one that grew too old, so that it answers
/// each by its own refusal. Its configuration holds no rule of what an
/// authentication must be: that is each flow's, as its `begin` asked.
#[derive(Debug, Clone)]
struct Desk {
    /// The id its configuration holds the provider under.
    provider_id: &'static str,
    /// The most flows the store holds.
    capacity: usize,
    /// Whether it refuses a `begin` that names a class by no name, as the
    /// world's contract has it do. A test clears it for a host that does
    /// not, which the checked caller then catches.
    refuses_a_nameless_class: bool,
    /// The keys the provider publishes.
    published: Vec<&'static str>,
    flows: Vec<Flow>,
    /// How many flows it has drawn a state, a nonce and a verifier for.
    drawn: u32,
    /// The flow `claim` spent last, until `verify` judges its token.
    awaiting: Option<String>,
    /// The token `verify` took last.
    judged: Option<Token>,
    /// How many times it asked the provider for a token.
    asked: u32,
    /// A person at the browser, who follows an address as soon as it is
    /// answered and signs in: the statechart's runs have no moment between
    /// the two calls for the test to act in.
    at_the_browser: Option<Person>,
    /// The callback that person was sent back with.
    returned: Option<String>,
    provider: Rc<RefCell<Provider>>,
    clock: Rc<Cell<i64>>,
}

impl Desk {
    /// The host's side over `provider`, its wall clock `clock`.
    fn new(provider: &Rc<RefCell<Provider>>, clock: &Rc<Cell<i64>>) -> Self {
        Self {
            provider_id: PROVIDER,
            capacity: 8,
            refuses_a_nameless_class: true,
            published: vec![KEY],
            flows: Vec::new(),
            drawn: 0,
            awaiting: None,
            judged: None,
            asked: 0,
            at_the_browser: None,
            returned: None,
            provider: Rc::clone(provider),
            clock: Rc::clone(clock),
        }
    }

    /// How many flows the store holds: opened, not spent, not too old.
    fn held(&self) -> usize {
        let now = self.clock.get();
        self.flows
            .iter()
            .filter(|flow| !flow.spent && now - flow.opened_ms <= flow.lifetime_ms)
            .count()
    }

    /// The token whose claims are read.
    fn verified(&self) -> &Token {
        self.judged
            .as_ref()
            .expect("a claim is read only of a token that was verified")
    }
}

impl IdentityWorld for Desk {
    fn may_begin(
        &mut self,
        provider: &IdentityText64,
        redirect: &IdentityText2048,
        lifetime_s: u32,
        _max_age_s: Option<u32>,
        acr: &Classes,
    ) -> IdentityBeginOutcome {
        let nameless = self.refuses_a_nameless_class
            && acr.as_slice().iter().any(|class| class.as_str().is_empty());
        if provider.as_str().is_empty()
            || redirect.as_str().is_empty()
            || !(1..=3600).contains(&lifetime_s)
            || nameless
        {
            IdentityBeginOutcome::InvalidArgument
        } else if provider.as_str() != self.provider_id {
            IdentityBeginOutcome::UnknownProvider
        } else if redirect.as_str() != REDIRECT {
            IdentityBeginOutcome::InvalidArgument
        } else if self.held() >= self.capacity {
            IdentityBeginOutcome::Busy
        } else if !self.provider.borrow().reachable {
            IdentityBeginOutcome::ProviderUnreachable
        } else {
            IdentityBeginOutcome::Begun
        }
    }

    fn open(
        &mut self,
        _provider: &IdentityText64,
        redirect: &IdentityText2048,
        lifetime_s: u32,
        max_age_s: Option<u32>,
        acr: &Classes,
    ) -> IdentityText64 {
        self.drawn += 1;
        let drawn = self.drawn;
        let id = format!("flow-{drawn}");
        self.flows.push(Flow {
            id: id.clone(),
            state: format!("state-{drawn}"),
            nonce: format!("nonce-{drawn}"),
            verifier: format!("verifier-{drawn}"),
            redirect: redirect.as_str().to_string(),
            opened_ms: self.clock.get(),
            lifetime_ms: i64::from(lifetime_s) * 1000,
            max_age_s,
            classes: acr
                .as_slice()
                .iter()
                .map(|class| class.as_str().to_string())
                .collect(),
            spent: false,
        });
        text(&id)
    }

    fn address(&mut self, flow_id: &IdentityText64) -> IdentityText8192 {
        let flow = self
            .flows
            .iter()
            .find(|flow| flow.id == flow_id.as_str())
            .expect("the flow the body just opened");
        let mut address = format!(
            "{ISSUER}/authorize?response_type=code&client_id={CLIENT}&redirect_uri={}\
             &scope=openid+email+profile&state={}&nonce={}&code_challenge={}\
             &code_challenge_method=S256",
            flow.redirect,
            flow.state,
            flow.nonce,
            toy_s256(&flow.verifier)
        );
        // What the flow asks of the authentication goes to the provider with
        // the request (OpenID Connect Core 1.0, section 3.1.2.1), the classes
        // in the order of preference they were given in.
        if let Some(max_age_s) = flow.max_age_s {
            address.push_str(&format!("&max_age={max_age_s}"));
        }
        if !flow.classes.is_empty() {
            address.push_str(&format!("&acr_values={}", flow.classes.join("+")));
        }
        if let Some(person) = self.at_the_browser.take() {
            self.returned = Some(self.provider.borrow_mut().authorize(&address, &person));
        }
        text(&address)
    }

    fn claim(
        &mut self,
        flow_id: &IdentityText64,
        callback: &IdentityTextIdentityCallback,
    ) -> IdentityFinishOutcome {
        self.awaiting = None;
        self.judged = None;
        let now = self.clock.get();
        let Some(flow) = self
            .flows
            .iter_mut()
            .find(|flow| flow.id == flow_id.as_str())
        else {
            return IdentityFinishOutcome::UnknownFlow;
        };
        if flow.spent {
            return IdentityFinishOutcome::FlowSpent;
        }
        if now - flow.opened_ms > flow.lifetime_ms {
            return IdentityFinishOutcome::FlowExpired;
        }
        if query_value(callback.as_str(), "state") != Some(flow.state.as_str()) {
            return IdentityFinishOutcome::StateMismatch;
        }
        flow.spent = true;
        self.awaiting = Some(flow.id.clone());
        IdentityFinishOutcome::Verified
    }

    fn verify(
        &mut self,
        flow_id: &IdentityText64,
        callback: &IdentityTextIdentityCallback,
    ) -> IdentityFinishOutcome {
        assert_eq!(
            self.awaiting.take().as_deref(),
            Some(flow_id.as_str()),
            "a token is judged only for the flow claim just spent"
        );
        let flow = self
            .flows
            .iter()
            .find(|flow| flow.id == flow_id.as_str())
            .expect("a claimed flow is in the store")
            .clone();
        if let Some(error) = query_value(callback.as_str(), "error") {
            return outcome_of_error(error, flow.asked());
        }
        let Some(code) = query_value(callback.as_str(), "code") else {
            return IdentityFinishOutcome::Malformed;
        };
        let now = self.clock.get();
        let mut provider = self.provider.borrow_mut();
        if !provider.reachable {
            return IdentityFinishOutcome::ProviderUnreachable;
        }
        self.asked += 1;
        let Some(token) = provider.token(code, &flow.verifier, now) else {
            return IdentityFinishOutcome::ProviderRefused;
        };
        let outcome = if !token.readable {
            IdentityFinishOutcome::Malformed
        } else if !self.published.contains(&token.key) {
            IdentityFinishOutcome::SignatureInvalid
        } else if token.issuer != ISSUER {
            IdentityFinishOutcome::IssuerMismatch
        } else if token.audience != CLIENT {
            IdentityFinishOutcome::AudienceMismatch
        } else if token.issued_ms > now + SKEW_MS || now >= token.expires_ms + SKEW_MS {
            IdentityFinishOutcome::Expired
        } else if token.nonce != flow.nonce {
            IdentityFinishOutcome::NonceMismatch
        } else if !flow.is_met_by(&token, now) {
            IdentityFinishOutcome::AuthenticationUnmet
        } else {
            IdentityFinishOutcome::Verified
        };
        if outcome == IdentityFinishOutcome::Verified {
            self.judged = Some(token);
        }
        outcome
    }

    fn issuer(&mut self, _flow_id: &IdentityText64) -> IdentityText1024 {
        text(self.verified().issuer)
    }

    fn subject(&mut self, _flow_id: &IdentityText64) -> IdentityText256 {
        text(self.verified().subject)
    }

    fn email(&mut self, _flow_id: &IdentityText64) -> IdentityText254 {
        text(self.verified().email)
    }

    fn email_verified(&mut self, _flow_id: &IdentityText64) -> bool {
        self.verified().email_verified
    }

    fn display_name(&mut self, _flow_id: &IdentityText64) -> IdentityText256 {
        text(self.verified().name)
    }

    fn issued_ms(&mut self, _flow_id: &IdentityText64) -> i64 {
        self.verified().issued_ms
    }

    fn multi_factor(&mut self, _flow_id: &IdentityText64) -> bool {
        records_several_factors(&self.verified().methods)
    }

    fn auth_time_ms(&mut self, _flow_id: &IdentityText64) -> Option<i64> {
        self.verified().auth_ms
    }

    fn context_class(&mut self, _flow_id: &IdentityText64) -> Option<IdentityText256> {
        self.verified().class.map(text)
    }
}

/// A body that answers as the crate's does and then writes a subject into
/// the record whatever the outcome: one the seam's postcondition refuses for
/// any refusal, run here for what the checked caller makes of it.
#[derive(Debug)]
struct Leaking;

impl<W: IdentityWorld> Identity<W> for Leaking {
    fn begin(
        &mut self,
        world: &mut W,
        provider: &IdentityText64,
        redirect: &IdentityText2048,
        lifetime_s: u32,
        max_age_s: Option<u32>,
        acr: &Classes,
    ) -> IdentityBegunPayload<Inline> {
        Identity::begin(
            &mut HostIdentity,
            world,
            provider,
            redirect,
            lifetime_s,
            max_age_s,
            acr,
        )
    }

    fn finish(
        &mut self,
        world: &mut W,
        flow_id: &IdentityText64,
        callback: &IdentityTextIdentityCallback,
    ) -> IdentityFinishedPayload<Inline> {
        let mut answer = Identity::finish(&mut HostIdentity, world, flow_id, callback);
        answer.subject = text("someone");
        answer
    }
}

/// A body that answers as the crate's does and then writes a context class
/// into the record whatever the outcome: of a refusal, a claim the seam's
/// postcondition refuses as it refuses a subject.
#[derive(Debug)]
struct Classing;

impl<W: IdentityWorld> Identity<W> for Classing {
    fn begin(
        &mut self,
        world: &mut W,
        provider: &IdentityText64,
        redirect: &IdentityText2048,
        lifetime_s: u32,
        max_age_s: Option<u32>,
        acr: &Classes,
    ) -> IdentityBegunPayload<Inline> {
        Identity::begin(
            &mut HostIdentity,
            world,
            provider,
            redirect,
            lifetime_s,
            max_age_s,
            acr,
        )
    }

    fn finish(
        &mut self,
        world: &mut W,
        flow_id: &IdentityText64,
        callback: &IdentityTextIdentityCallback,
    ) -> IdentityFinishedPayload<Inline> {
        let mut answer = Identity::finish(&mut HostIdentity, world, flow_id, callback);
        answer.acr = Some(text("two-factor"));
        answer
    }
}

/// The host's side, the provider and the clock of one run, the seam called
/// through its checked caller of the crate's body: the test is the browser,
/// the person and whoever forges a callback.
struct Bench {
    host: IdentityCaller<HostIdentity, Desk, Clock>,
    provider: Rc<RefCell<Provider>>,
    clock: Rc<Cell<i64>>,
}

/// A bench whose host is configured as `configure` leaves it.
fn bench_with(configure: impl FnOnce(&mut Desk)) -> Bench {
    let provider = Rc::new(RefCell::new(Provider::new()));
    let clock = Rc::new(Cell::new(T0));
    let mut desk = Desk::new(&provider, &clock);
    configure(&mut desk);
    Bench {
        host: IdentityCaller::new(HostIdentity, desk, still()),
        provider,
        clock,
    }
}

/// A bench of the usual configuration.
fn bench() -> Bench {
    bench_with(|_| {})
}

impl Bench {
    /// `begin` for `provider` and `redirect`, of a flow to live `lifetime_s`
    /// seconds that asks nothing of the authentication, which keeps its
    /// contract.
    fn begin_with(
        &mut self,
        provider: &str,
        redirect: &str,
        lifetime_s: u32,
    ) -> IdentityBegunPayload<Inline> {
        self.host
            .begin(
                &text(provider),
                &text(redirect),
                lifetime_s,
                None,
                &classes(&[]),
            )
            .expect("begin keeps its contract")
    }

    /// `begin` for the provider and the redirect the host configures, of a
    /// flow of the usual lifetime that asks an authentication no older than
    /// `max_age_s` seconds, where it is given, and of one of the classes
    /// `asked`, where any are.
    fn begin_asking(
        &mut self,
        max_age_s: Option<u32>,
        asked: &[&str],
    ) -> IdentityBegunPayload<Inline> {
        self.host
            .begin(
                &text(PROVIDER),
                &text(REDIRECT),
                LIFETIME_S,
                max_age_s,
                &classes(asked),
            )
            .expect("begin keeps its contract")
    }

    /// `begin` for `provider` and `redirect`, of a flow of the usual
    /// lifetime.
    fn begin_at(&mut self, provider: &str, redirect: &str) -> IdentityBegunPayload<Inline> {
        self.begin_with(provider, redirect, LIFETIME_S)
    }

    /// `begin` for the provider and the redirect the host configures.
    fn begin(&mut self) -> IdentityBegunPayload<Inline> {
        self.begin_at(PROVIDER, REDIRECT)
    }

    /// A flow that was begun.
    fn begun(&mut self) -> IdentityBegunPayload<Inline> {
        let begun = self.begin();
        assert_eq!(begun.outcome, IdentityBeginOutcome::Begun);
        begun
    }

    /// Ada follows the address of `begun` and signs in: her callback.
    fn signs_in(&mut self, begun: &IdentityBegunPayload<Inline>) -> String {
        self.provider
            .borrow_mut()
            .authorize(begun.address.as_str(), &ada())
    }

    /// `finish` of the flow `flow_id` with `callback`, which keeps its
    /// contract.
    fn finish(&mut self, flow_id: &str, callback: &str) -> IdentityFinishedPayload<Inline> {
        self.host
            .finish(&text(flow_id), &text(callback))
            .expect("finish keeps its contract")
    }

    /// A flow that was begun, Ada signed in for, and was finished.
    fn signed_in(&mut self) -> IdentityFinishedPayload<Inline> {
        let begun = self.begun();
        let callback = self.signs_in(&begun);
        self.finish(begun.flow_id.as_str(), &callback)
    }

    /// A flow that was begun asking `max_age_s` and `asked` of the
    /// authentication, Ada signed in for, and was finished.
    fn signed_in_asking(
        &mut self,
        max_age_s: Option<u32>,
        asked: &[&str],
    ) -> IdentityFinishedPayload<Inline> {
        let begun = self.begin_asking(max_age_s, asked);
        assert_eq!(begun.outcome, IdentityBeginOutcome::Begun);
        let callback = self.signs_in(&begun);
        self.finish(begun.flow_id.as_str(), &callback)
    }

    /// The host's side as the run left it.
    fn desk(&self) -> &Desk {
        self.host.world()
    }
}

/// Assert that `begun` is the refusal `by`, with no address and no flow id.
fn not_begun(begun: &IdentityBegunPayload<Inline>, by: IdentityBeginOutcome) {
    assert_eq!(begun.outcome, by);
    assert!(
        begun.address.as_str().is_empty() && begun.flow_id.as_str().is_empty(),
        "a refusal answers an address or a flow id: {begun:?}"
    );
}

/// Assert that `answer` is the refusal `by`, with no claim at all.
fn refused(answer: &IdentityFinishedPayload<Inline>, by: IdentityFinishOutcome) {
    assert_eq!(answer.outcome, by);
    assert!(
        answer.issuer.as_str().is_empty()
            && answer.subject.as_str().is_empty()
            && answer.email.as_str().is_empty()
            && !answer.email_verified
            && answer.name.as_str().is_empty()
            && answer.issued_ms == 0
            && !answer.multi_factor
            && answer.auth_time_ms.is_none()
            && answer.acr.is_none(),
        "a refusal carries a claim: {answer:?}"
    );
}

/// `begin` answers where to send the person and the id of the flow, and
/// nothing the host drew: the address carries the state and the `S256`
/// challenge of the verifier, the flow id is neither, and the verifier is in
/// neither. Red if the body answers the world's state as the flow id, if the
/// address is made with the verifier in place of its challenge, or if `open`
/// keeps no flow.
#[test]
fn a_begun_flow_answers_an_address_and_an_id_and_nothing_the_host_drew() {
    let mut bench = bench();
    let begun = bench.begin();
    assert_eq!(begun.outcome, IdentityBeginOutcome::Begun);
    assert_eq!(begun.flow_id.as_str(), "flow-1");
    let address = begun.address.as_str();
    assert!(
        address.starts_with("https://id.example/authorize?"),
        "{address}"
    );
    assert_eq!(query_value(address, "state"), Some("state-1"));
    assert_eq!(query_value(address, "redirect_uri"), Some(REDIRECT));
    assert_eq!(query_value(address, "code_challenge_method"), Some("S256"));
    assert_eq!(
        query_value(address, "code_challenge"),
        Some(toy_s256("verifier-1").as_str())
    );
    assert!(!address.contains("verifier-1"), "{address}");
    assert_eq!(bench.desk().held(), 1, "the store holds the flow");
}

/// An empty provider, an empty redirect and a redirect the provider's
/// configuration does not admit are each an invalid argument, and no flow is
/// opened. Red if the body opens a flow before it asks whether it may, or if
/// the postcondition over an empty argument is dropped from `begin`.
#[test]
fn an_empty_or_unadmitted_argument_is_an_invalid_argument() {
    let mut bench = bench();
    not_begun(
        &bench.begin_at("", REDIRECT),
        IdentityBeginOutcome::InvalidArgument,
    );
    not_begun(
        &bench.begin_at(PROVIDER, ""),
        IdentityBeginOutcome::InvalidArgument,
    );
    not_begun(
        &bench.begin_at(PROVIDER, "https://elsewhere.example/callback"),
        IdentityBeginOutcome::InvalidArgument,
    );
    assert_eq!(bench.desk().drawn, 0, "no flow was opened");
}

/// A provider id the host's configuration does not hold is an unknown
/// provider. Red if the world takes any id for the one it configures.
#[test]
fn a_provider_the_host_does_not_configure_is_unknown() {
    let mut bench = bench();
    not_begun(
        &bench.begin_at("another", REDIRECT),
        IdentityBeginOutcome::UnknownProvider,
    );
    assert_eq!(bench.desk().drawn, 0, "no flow was opened");
}

/// A store that holds as many flows as it may answers `busy`, and takes a
/// flow again once the one it held grew older than a flow lives. Red if the
/// store counts a flow past its lifetime among those it holds, or opens a
/// flow beyond its bound.
#[test]
fn a_full_store_is_busy_until_a_flow_grows_too_old() {
    let mut bench = bench_with(|desk| desk.capacity = 1);
    bench.begun();
    not_begun(&bench.begin(), IdentityBeginOutcome::Busy);
    assert_eq!(bench.desk().drawn, 1, "no second flow was opened");
    bench.clock.set(T0 + LIFETIME_MS + 1);
    bench.begun();
    assert_eq!(bench.desk().held(), 1, "the store holds the new flow alone");
}

/// A provider the host cannot read what it publishes of is unreachable, and
/// no flow is opened. Red if the world opens a flow it can make no address
/// for.
#[test]
fn a_provider_that_cannot_be_read_is_unreachable_at_begin() {
    let mut bench = bench();
    bench.provider.borrow_mut().reachable = false;
    not_begun(&bench.begin(), IdentityBeginOutcome::ProviderUnreachable);
    assert_eq!(bench.desk().drawn, 0, "no flow was opened");
}

/// A person who signed in is verified, and the record carries the claims of
/// the token: the issuer and the subject, who signed in, and the email, the
/// provider's word on it, the name and the time of issue. Red if the body
/// reads a claim from anywhere but the world's verified token, or skips
/// `verify` after `claim`.
#[test]
fn a_person_who_signed_in_is_verified_with_the_claims_of_the_token() {
    let mut bench = bench();
    let answer = bench.signed_in();
    assert_eq!(answer.outcome, IdentityFinishOutcome::Verified);
    assert_eq!(answer.issuer.as_str(), ISSUER);
    assert_eq!(answer.subject.as_str(), "248289761001");
    assert_eq!(answer.email.as_str(), "ada@corp.example");
    assert!(answer.email_verified);
    assert_eq!(answer.name.as_str(), "Ada Lovelace");
    assert_eq!(answer.issued_ms, T0);
    assert_eq!(bench.provider.borrow().redeemed, 1, "the code was redeemed");
    assert_eq!(bench.desk().held(), 0, "the flow was spent");
}

/// A flow id no begin answered is an unknown flow, before any flow was begun
/// and beside one that was, and so is an empty id; none of them touches the
/// flow that was begun, which is finished after. Red if the store takes a
/// flow by anything but its id, or if a finish of an unknown id spends a flow.
#[test]
fn a_flow_id_no_begin_answered_is_an_unknown_flow() {
    let mut bench = bench();
    refused(
        &bench.finish("flow-1", "code=code-1&state=state-1"),
        IdentityFinishOutcome::UnknownFlow,
    );
    let begun = bench.begun();
    let callback = bench.signs_in(&begun);
    refused(
        &bench.finish("flow-2", &callback),
        IdentityFinishOutcome::UnknownFlow,
    );
    refused(
        &bench.finish("", &callback),
        IdentityFinishOutcome::UnknownFlow,
    );
    assert_eq!(bench.desk().asked, 0, "nothing was asked of the provider");
    assert_eq!(
        bench.finish(begun.flow_id.as_str(), &callback).outcome,
        IdentityFinishOutcome::Verified
    );
}

/// A flow is finished at most once: the callback that signed a person in,
/// given again, is `flow_spent`, and the provider is not asked a second
/// time. Red if `claim` does not mark the flow it takes, or if the body asks
/// the provider before the flow is claimed.
#[test]
fn a_flow_is_finished_at_most_once() {
    let mut bench = bench();
    let begun = bench.begun();
    let callback = bench.signs_in(&begun);
    let flow_id = begun.flow_id.as_str();
    assert_eq!(
        bench.finish(flow_id, &callback).outcome,
        IdentityFinishOutcome::Verified
    );
    refused(
        &bench.finish(flow_id, &callback),
        IdentityFinishOutcome::FlowSpent,
    );
    assert_eq!(bench.desk().asked, 1, "the provider was asked once");
}

/// A flow older than the store keeps one is expired, and nothing is asked of
/// the provider. Red if the store measures no age, or takes a flow at any
/// age.
#[test]
fn a_flow_older_than_its_lifetime_is_expired() {
    let mut bench = bench();
    let begun = bench.begun();
    let callback = bench.signs_in(&begun);
    bench.clock.set(T0 + LIFETIME_MS + 1);
    refused(
        &bench.finish(begun.flow_id.as_str(), &callback),
        IdentityFinishOutcome::FlowExpired,
    );
    assert_eq!(bench.desk().asked, 0, "nothing was asked of the provider");
}

/// A callback that carries another state than the flow's is a state
/// mismatch, and it spends nothing: the person's own callback finishes the
/// flow after it. Red if `claim` spends a flow before it compares the state,
/// which would let a request forged at the redirect end a sign-in in
/// progress.
#[test]
fn a_callback_of_another_state_is_a_mismatch_and_spends_nothing() {
    let mut bench = bench();
    let begun = bench.begun();
    let callback = bench.signs_in(&begun);
    let flow_id = begun.flow_id.as_str();
    refused(
        &bench.finish(flow_id, "code=code-1&state=state-forged"),
        IdentityFinishOutcome::StateMismatch,
    );
    refused(
        &bench.finish(flow_id, "code=code-1"),
        IdentityFinishOutcome::StateMismatch,
    );
    assert_eq!(bench.desk().asked, 0, "nothing was asked of the provider");
    assert_eq!(
        bench.finish(flow_id, &callback).outcome,
        IdentityFinishOutcome::Verified
    );
}

/// A person who declines at the provider is `declined`, which is no refusal
/// of the provider's own, and the flow is spent: the state matched, so the
/// callback was this flow's answer. Red if the world reads a person's refusal
/// as `provider_refused`, the alarm, or as a malformed answer, or leaves a
/// flow whose answer arrived to be finished again.
#[test]
fn a_person_who_declines_is_declined_and_the_flow_is_spent() {
    let mut bench = bench();
    let begun = bench.begun();
    let callback = sent_back_with(begun.address.as_str(), "access_denied");
    let flow_id = begun.flow_id.as_str();
    refused(
        &bench.finish(flow_id, &callback),
        IdentityFinishOutcome::Declined,
    );
    refused(
        &bench.finish(flow_id, &callback),
        IdentityFinishOutcome::FlowSpent,
    );
    assert_eq!(bench.desk().asked, 0, "nothing was asked of the provider");
}

/// Each `error` of an authentication response is the outcome the table of
/// docs/adr/0212, D5 gives its code: the five that say the person did not
/// complete the sign-in are `declined`; the two that say the provider cannot
/// serve are `provider_unreachable`; and every other, a code no
/// specification defines among them, is `provider_refused`, as is the
/// provider's word that an authentication requirement was not met, of a flow
/// that asked none. Red if a code moves between the quiet outcome and the
/// alarm, or if a code the table does not name is read as anything but the
/// alarm.
#[test]
fn an_error_of_the_provider_is_the_outcome_its_code_names() {
    for (error, outcome) in [
        ("access_denied", IdentityFinishOutcome::Declined),
        ("login_required", IdentityFinishOutcome::Declined),
        ("consent_required", IdentityFinishOutcome::Declined),
        ("interaction_required", IdentityFinishOutcome::Declined),
        (
            "account_selection_required",
            IdentityFinishOutcome::Declined,
        ),
        ("server_error", IdentityFinishOutcome::ProviderUnreachable),
        (
            "temporarily_unavailable",
            IdentityFinishOutcome::ProviderUnreachable,
        ),
        ("invalid_request", IdentityFinishOutcome::ProviderRefused),
        (
            "unauthorized_client",
            IdentityFinishOutcome::ProviderRefused,
        ),
        (
            "unsupported_response_type",
            IdentityFinishOutcome::ProviderRefused,
        ),
        ("invalid_scope", IdentityFinishOutcome::ProviderRefused),
        (
            "invalid_request_object",
            IdentityFinishOutcome::ProviderRefused,
        ),
        ("a_code_of_tomorrow", IdentityFinishOutcome::ProviderRefused),
        (
            "unmet_authentication_requirements",
            IdentityFinishOutcome::ProviderRefused,
        ),
    ] {
        let mut bench = bench();
        let begun = bench.begun();
        let callback = sent_back_with(begun.address.as_str(), error);
        let answer = bench.finish(begun.flow_id.as_str(), &callback);
        assert_eq!(answer.outcome, outcome, "{error}");
        refused(&answer, outcome);
        assert_eq!(bench.desk().held(), 0, "{error}: the flow was spent");
    }
}

/// A code the provider gave for one flow, sent back under the state of
/// another, is refused by the provider, the alarm and not `declined`: the
/// verifier the host shows is the other flow's, and does not answer the
/// code's challenge. Red if the host redeems a code with a verifier that is
/// not the claimed flow's, sends no challenge with its request, or reads the
/// token endpoint's refusal as a person's.
#[test]
fn a_code_of_another_flow_is_refused_by_the_provider() {
    let mut bench = bench();
    let hers = bench.begun();
    let other = bench.begun();
    let callback = bench.signs_in(&hers);
    assert_eq!(callback, "code=code-1&state=state-1");
    refused(
        &bench.finish(other.flow_id.as_str(), "code=code-1&state=state-2"),
        IdentityFinishOutcome::ProviderRefused,
    );
    assert_eq!(bench.provider.borrow().redeemed, 0, "no code was redeemed");
}

/// A provider that cannot be reached when the code is to be redeemed is
/// unreachable, and the flow is spent. Red if the world answers a refusal of
/// the provider for a provider it never reached.
#[test]
fn a_provider_that_cannot_be_reached_is_unreachable_at_finish() {
    let mut bench = bench();
    let begun = bench.begun();
    let callback = bench.signs_in(&begun);
    bench.provider.borrow_mut().reachable = false;
    refused(
        &bench.finish(begun.flow_id.as_str(), &callback),
        IdentityFinishOutcome::ProviderUnreachable,
    );
    assert_eq!(bench.desk().held(), 0, "the flow was spent");
}

/// An answer that carries neither a code nor an error, and a token nobody
/// can read, are each malformed, and neither is taken for a forgery. Red if
/// the world judges the signature of a token before it reads the token.
#[test]
fn an_answer_nobody_can_read_is_malformed() {
    let mut bench = bench();
    let begun = bench.begun();
    refused(
        &bench.finish(begun.flow_id.as_str(), "state=state-1"),
        IdentityFinishOutcome::Malformed,
    );
    bench.provider.borrow_mut().garbles = true;
    refused(&bench.signed_in(), IdentityFinishOutcome::Malformed);
}

/// A token signed with a key the provider does not publish is refused by its
/// signature. Red if the world takes a token under any key.
#[test]
fn a_token_signed_with_an_unpublished_key_is_signature_invalid() {
    let mut bench = bench();
    bench.provider.borrow_mut().signs_with = "key-of-another";
    refused(&bench.signed_in(), IdentityFinishOutcome::SignatureInvalid);
}

/// A token that names another issuer than the provider's is an issuer
/// mismatch. Red if the world compares no issuer.
#[test]
fn a_token_of_another_issuer_is_an_issuer_mismatch() {
    let mut bench = bench();
    bench.provider.borrow_mut().names_itself = "https://id.elsewhere.example";
    refused(&bench.signed_in(), IdentityFinishOutcome::IssuerMismatch);
}

/// A token issued to another client is an audience mismatch. Red if the
/// world takes a token of the provider's whoever it was issued to.
#[test]
fn a_token_for_another_client_is_an_audience_mismatch() {
    let mut bench = bench();
    bench.provider.borrow_mut().addresses = "app-2";
    refused(&bench.signed_in(), IdentityFinishOutcome::AudienceMismatch);
}

/// A token whose time excludes the host's clock is expired, past its end and
/// before its beginning alike, and one within the skew the host admits is
/// taken. Red if the world compares one end of the token's time alone, or
/// admits no skew.
#[test]
fn a_token_outside_its_time_is_expired_and_one_within_the_skew_is_taken() {
    let mut behind = bench();
    behind.provider.borrow_mut().ahead_ms = -3_600_000;
    refused(&behind.signed_in(), IdentityFinishOutcome::Expired);

    let mut ahead = bench();
    ahead.provider.borrow_mut().ahead_ms = 3_600_000;
    refused(&ahead.signed_in(), IdentityFinishOutcome::Expired);

    let mut near = bench();
    near.provider.borrow_mut().ahead_ms = 60_000;
    let answer = near.signed_in();
    assert_eq!(answer.outcome, IdentityFinishOutcome::Verified);
    assert_eq!(
        answer.issued_ms,
        T0 + 60_000,
        "the provider's time of issue"
    );
}

/// A token that carries another nonce than the flow's is a nonce mismatch.
/// Red if the world keeps no nonce with the flow, or compares none.
#[test]
fn a_token_of_another_nonce_is_a_nonce_mismatch() {
    let mut bench = bench();
    bench.provider.borrow_mut().echoes_nonce = false;
    refused(&bench.signed_in(), IdentityFinishOutcome::NonceMismatch);
}

/// A genuine token whose authentication is of none of the context classes
/// the flow's `begin` asked for is unmet, one that names no class is too, and
/// one of any class asked is verified and answers that class. Red if the
/// world keeps no class with the flow, takes the first class asked alone, or
/// reads a token that names no class as one that meets any.
#[test]
fn an_authentication_of_no_class_asked_for_is_unmet() {
    let mut below = bench();
    refused(
        &below.signed_in_asking(None, &["two-factor"]),
        IdentityFinishOutcome::AuthenticationUnmet,
    );
    assert_eq!(below.desk().held(), 0, "the flow was spent");

    let mut silent = bench();
    silent.provider.borrow_mut().class = None;
    refused(
        &silent.signed_in_asking(None, &["two-factor"]),
        IdentityFinishOutcome::AuthenticationUnmet,
    );

    let mut met = bench();
    met.provider.borrow_mut().class = Some("two-factor");
    let answer = met.signed_in_asking(None, &["two-factor"]);
    assert_eq!(answer.outcome, IdentityFinishOutcome::Verified);
    assert_eq!(
        answer.acr.as_ref().map(|class| class.as_str()),
        Some("two-factor")
    );

    let mut second = bench();
    second.provider.borrow_mut().class = Some("two-factor");
    let answer = second.signed_in_asking(None, &["hardware-key", "two-factor"]);
    assert_eq!(answer.outcome, IdentityFinishOutcome::Verified);
    assert_eq!(
        answer.acr.as_ref().map(|class| class.as_str()),
        Some("two-factor"),
        "any one of the classes asked for will do"
    );
}

/// A genuine token whose authentication is older than the maximum age the
/// flow's `begin` asked is unmet, one that does not say when it was is too,
/// and one within the age, by the host's clock and the skew it admits, is
/// verified and answers the time. An age of no second asks for an
/// authentication made anew, which one made as the token was issued is. Red
/// if the world keeps no age with the flow, measures the age from anything
/// but the token's own time of authentication, or admits no skew.
#[test]
fn an_authentication_older_than_the_age_asked_for_is_unmet() {
    let mut stale = bench();
    stale.provider.borrow_mut().authenticated_ago_ms = 300_000 + SKEW_MS + 1;
    refused(
        &stale.signed_in_asking(Some(300), &[]),
        IdentityFinishOutcome::AuthenticationUnmet,
    );

    let mut undated = bench();
    undated.provider.borrow_mut().dates_authentication = false;
    refused(
        &undated.signed_in_asking(Some(300), &[]),
        IdentityFinishOutcome::AuthenticationUnmet,
    );

    let mut near = bench();
    near.provider.borrow_mut().authenticated_ago_ms = 300_000 + SKEW_MS;
    let answer = near.signed_in_asking(Some(300), &[]);
    assert_eq!(answer.outcome, IdentityFinishOutcome::Verified);
    assert_eq!(
        answer.auth_time_ms,
        Some(T0 - 300_000 - SKEW_MS),
        "the provider's time of the authentication"
    );

    let mut anew = bench();
    assert_eq!(
        anew.signed_in_asking(Some(0), &[]).outcome,
        IdentityFinishOutcome::Verified
    );
    let mut earlier = bench();
    earlier.provider.borrow_mut().authenticated_ago_ms = SKEW_MS + 1;
    refused(
        &earlier.signed_in_asking(Some(0), &[]),
        IdentityFinishOutcome::AuthenticationUnmet,
    );
}

/// A flow that asked nothing of the authentication is refused for nothing of
/// it: whatever class the token names, or none, and however long ago the
/// person was authenticated, or at no time the token says, the answer is
/// verified, and it carries what the token says and nothing where it says
/// nothing. Red if the host judges an authentication by a rule no `begin`
/// gave it, or answers a class or a time the token does not carry.
#[test]
fn a_flow_that_asked_nothing_is_refused_for_nothing_of_its_authentication() {
    let mut usual = bench();
    usual.provider.borrow_mut().authenticated_ago_ms = 86_400_000;
    let answer = usual.signed_in();
    assert_eq!(answer.outcome, IdentityFinishOutcome::Verified);
    assert_eq!(answer.auth_time_ms, Some(T0 - 86_400_000));
    assert_eq!(
        answer.acr.as_ref().map(|class| class.as_str()),
        Some("password")
    );

    let mut silent = bench();
    silent.provider.borrow_mut().class = None;
    silent.provider.borrow_mut().dates_authentication = false;
    let answer = silent.signed_in();
    assert_eq!(answer.outcome, IdentityFinishOutcome::Verified);
    assert_eq!(answer.auth_time_ms, None, "the token says no time");
    assert!(answer.acr.is_none(), "the token names no class");
}

/// What a `begin` asks of the authentication goes to the provider with the
/// request and stays with the flow: the address carries the maximum age and
/// the classes, in the order they were given, and an address of a flow that
/// asked nothing carries neither. Red if the host drops either on the way to
/// the provider, or sends a requirement nobody asked.
#[test]
fn what_a_begin_asks_of_the_authentication_is_sent_to_the_provider() {
    let mut bench = bench();
    let asking = bench.begin_asking(Some(300), &["hardware-key", "two-factor"]);
    assert_eq!(asking.outcome, IdentityBeginOutcome::Begun);
    let address = asking.address.as_str();
    assert_eq!(query_value(address, "max_age"), Some("300"));
    assert_eq!(
        query_value(address, "acr_values"),
        Some("hardware-key+two-factor")
    );

    let plain = bench.begun();
    let address = plain.address.as_str();
    assert_eq!(query_value(address, "max_age"), None, "{address}");
    assert_eq!(query_value(address, "acr_values"), None, "{address}");
}

/// A `begin` that names a context class by no name is an invalid argument,
/// and no flow is opened. Red if the world opens a flow that asks for a class
/// no provider can name, or if the body opens one before it asks.
#[test]
fn a_class_named_by_no_name_is_an_invalid_argument() {
    let mut bench = bench();
    not_begun(
        &bench.begin_asking(None, &["two-factor", ""]),
        IdentityBeginOutcome::InvalidArgument,
    );
    assert_eq!(bench.desk().drawn, 0, "no flow was opened");
}

/// A host that opens a flow for a class named by no name breaks the
/// postcondition of `begin` that such a `begin` is an invalid argument, which
/// the caller checks after the body ran. Red if the clause over the classes
/// is dropped from `begin`, or if the caller reads no element of a list it
/// was given.
#[test]
fn a_flow_opened_for_a_class_of_no_name_breaks_the_contract() {
    let mut bench = bench_with(|desk| desk.refuses_a_nameless_class = false);
    let fault = bench
        .host
        .begin(
            &text(PROVIDER),
            &text(REDIRECT),
            LIFETIME_S,
            None,
            &classes(&["two-factor", ""]),
        )
        .expect_err("a flow begun for a class of no name breaks the contract");
    assert!(
        matches!(
            fault,
            IdentityFault::Contract {
                operation: "begin",
                ..
            }
        ),
        "{fault:?}"
    );
}

/// The provider's own word that it could not meet what was asked of the
/// authentication is `authentication_unmet` of a flow that asked a class or
/// an age, and the flow is spent. Of a flow that asked neither it answers
/// nothing the host sent, and is `provider_refused`
/// (`an_error_of_the_provider_is_the_outcome_its_code_names`). Red if the
/// world reads the code alike whatever the flow asked.
#[test]
fn a_requirement_the_provider_says_is_unmet_is_unmet_where_one_was_asked() {
    let cases: [(Option<u32>, &[&str]); 3] = [
        (None, &["two-factor"]),
        (Some(300), &[]),
        (Some(300), &["two-factor"]),
    ];
    for (max_age_s, asked) in cases {
        let mut bench = bench();
        let begun = bench.begin_asking(max_age_s, asked);
        assert_eq!(begun.outcome, IdentityBeginOutcome::Begun);
        let callback = sent_back_with(begun.address.as_str(), "unmet_authentication_requirements");
        refused(
            &bench.finish(begun.flow_id.as_str(), &callback),
            IdentityFinishOutcome::AuthenticationUnmet,
        );
        assert_eq!(bench.desk().held(), 0, "the flow was spent");
        assert_eq!(bench.desk().asked, 0, "no token was asked for");
    }
}

/// A flow lives as long as its `begin` said and no longer: one begun for a
/// minute is expired a minute and a millisecond later, while one begun for
/// an hour, in a store of the same clock, is still finished then. Red if the
/// store keeps one lifetime for every flow, or does not keep the one `open`
/// was given with the flow.
#[test]
fn a_flow_lives_as_long_as_its_begin_said() {
    let mut bench = bench();
    let brief = bench.begin_with(PROVIDER, REDIRECT, 60);
    let long = bench.begin_with(PROVIDER, REDIRECT, 3600);
    assert_eq!(brief.outcome, IdentityBeginOutcome::Begun);
    assert_eq!(long.outcome, IdentityBeginOutcome::Begun);
    let of_the_brief = bench.signs_in(&brief);
    let of_the_long = bench.signs_in(&long);
    bench.clock.set(T0 + 60_001);
    assert_eq!(bench.desk().held(), 1, "the brief flow is held no longer");
    refused(
        &bench.finish(brief.flow_id.as_str(), &of_the_brief),
        IdentityFinishOutcome::FlowExpired,
    );
    assert_eq!(
        bench.finish(long.flow_id.as_str(), &of_the_long).outcome,
        IdentityFinishOutcome::Verified
    );
}

/// The lifetime of a flow is at least a second and at most an hour: a
/// `begin` that asks for none, or for a second more than the ceiling, is an
/// invalid argument and opens no flow, and one that asks for the ceiling is
/// begun. Red if the world opens a flow of a lifetime the contract's ceiling
/// excludes, or if the ceiling moves from 3600.
#[test]
fn a_lifetime_of_no_second_or_of_more_than_an_hour_is_an_invalid_argument() {
    let mut bench = bench();
    not_begun(
        &bench.begin_with(PROVIDER, REDIRECT, 0),
        IdentityBeginOutcome::InvalidArgument,
    );
    not_begun(
        &bench.begin_with(PROVIDER, REDIRECT, 3601),
        IdentityBeginOutcome::InvalidArgument,
    );
    assert_eq!(bench.desk().drawn, 0, "no flow was opened");
    assert_eq!(
        bench.begin_with(PROVIDER, REDIRECT, 3600).outcome,
        IdentityBeginOutcome::Begun
    );
    assert_eq!(
        bench.begin_with(PROVIDER, REDIRECT, 1).outcome,
        IdentityBeginOutcome::Begun
    );
}

/// `multi_factor` is read from the methods the token names, by the table of
/// docs/adr/0212, D4: the provider's own statement, or methods of two classes
/// of factor, and `false` wherever the table does not decide it. Red if two
/// methods of one class, several channels, a method the registry does not
/// hold or no method at all is read as a second factor, or if `mfa` or two
/// classes are not.
#[test]
fn a_second_factor_is_read_from_the_methods_the_token_names() {
    let cases: [(&[&'static str], bool); 9] = [
        (&["pwd"], false),
        (&["pwd", "otp"], true),
        (&["mfa"], true),
        (&["pwd", "mfa"], true),
        (&["swk", "pin"], true),
        (&["pwd", "kba"], false),
        (&["otp", "sms"], false),
        (&["pwd", "mca", "a-method-of-the-provider"], false),
        (&[], false),
    ];
    for (methods, several) in cases {
        let mut bench = bench();
        bench.provider.borrow_mut().methods = methods.to_vec();
        let answer = bench.signed_in();
        assert_eq!(answer.outcome, IdentityFinishOutcome::Verified);
        assert_eq!(answer.multi_factor, several, "{methods:?}");
    }
}

/// A subject handed back with a refusal breaks the postcondition of `finish`
/// that a refusal carries no claim, which the caller checks after the body
/// ran. Red if the caller does not check a clause over the fields of the
/// record `finish` answers.
#[test]
fn a_claim_handed_back_with_a_refusal_breaks_the_contract() {
    let provider = Rc::new(RefCell::new(Provider::new()));
    let clock = Rc::new(Cell::new(T0));
    let mut host = IdentityCaller::new(Leaking, Desk::new(&provider, &clock), still());
    let fault = host
        .finish(&text("flow-1"), &text("code=code-1&state=state-1"))
        .expect_err("a refusal with a subject breaks the contract");
    assert!(
        matches!(
            fault,
            IdentityFault::Contract {
                operation: "finish",
                ..
            }
        ),
        "{fault:?}"
    );
}

/// A context class handed back with a refusal breaks the same postcondition:
/// a refusal carries no claim, and what the token says of the authentication
/// is one. Red if the clause that empties the claims of a refusal stops
/// reading `acr`.
#[test]
fn a_class_handed_back_with_a_refusal_breaks_the_contract() {
    let provider = Rc::new(RefCell::new(Provider::new()));
    let clock = Rc::new(Cell::new(T0));
    let mut host = IdentityCaller::new(Classing, Desk::new(&provider, &clock), still());
    let fault = host
        .finish(&text("flow-1"), &text("code=code-1&state=state-1"))
        .expect_err("a refusal with a class breaks the contract");
    assert!(
        matches!(
            fault,
            IdentityFault::Contract {
                operation: "finish",
                ..
            }
        ),
        "{fault:?}"
    );
}

/// The machine's host: the checked caller of the seam it imports as
/// `identity`.
struct Host<T: Identity<Desk>> {
    identity: IdentityCaller<T, Desk, Clock>,
}

impl<T: Identity<Desk>> LoginSeams for Host<T> {
    fn identity(&mut self) -> &mut dyn IdentityCalls {
        &mut self.identity
    }
}

impl<T: Identity<Desk> + 'static> LoginActions for Host<T> {}

/// The machine over `body` and a host's side configured as `configure`
/// leaves it, run until it ends: the final state it ended in, and the host's
/// side as it was left.
fn run<T: Identity<Desk> + 'static>(
    body: T,
    configure: impl FnOnce(&mut Desk),
) -> (Option<LoginState>, Desk) {
    let provider = Rc::new(RefCell::new(Provider::new()));
    let clock = Rc::new(Cell::new(T0));
    let mut desk = Desk::new(&provider, &clock);
    configure(&mut desk);
    let host = Host {
        identity: IdentityCaller::new(body, desk, still()),
    };
    let mut engine = sce_rust_runtime::Engine::new(LoginPolicy::new(host));
    assert!(engine.initialize().is_ok(), "the machine starts");
    // Each call answers on the external queue as its state is entered; what
    // follows each is one macrostep.
    for _ in 0..8 {
        if engine.is_in_final_state() {
            break;
        }
        engine.step();
    }
    let desk = engine.policy().actions().identity.world().clone();
    (engine.terminal_state(), desk)
}

/// A token the host cannot read is no refusal of the provider's own: the
/// machine ends in `refused`, its state for every refusal but the alarm. Red
/// if the machine raises the alarm for a refusal other than
/// `provider_refused`.
#[test]
fn the_machine_is_refused_without_alarm_by_another_refusal() {
    let (ended, desk) = run(HostIdentity, |desk| {
        desk.at_the_browser = Some(ada());
        desk.provider.borrow_mut().garbles = true;
    });
    assert_eq!(ended, Some(LoginState::Refused));
    assert_eq!(desk.asked, 1, "the provider was asked");
}

/// The machine begins a flow, the person at the browser signs in by a class
/// the machine asked for, and the machine finishes the flow with the callback
/// she was sent back with and admits her by its own rule over the record. Red
/// if the start site of either call does not carry its record field by
/// field, if the flow id the machine kept is not the one `begin` answered, if
/// the machine's callback does not reach the world as it was written, or if
/// the maximum age and the list of classes the machine holds do not reach the
/// world as the machine holds them.
#[test]
fn the_machine_admits_a_person_the_provider_verified() {
    let (ended, desk) = run(HostIdentity, |desk| {
        desk.at_the_browser = Some(ada());
        desk.provider.borrow_mut().class = Some("two-factor");
    });
    assert_eq!(ended, Some(LoginState::Admitted));
    assert_eq!(
        desk.flows[0].max_age_s,
        Some(3600),
        "the age the machine asks"
    );
    assert_eq!(
        desk.flows[0].classes,
        ["hardware-key", "two-factor"],
        "the classes the machine asks for, in its order"
    );
    assert_eq!(
        desk.returned.as_deref(),
        Some("code=code-1&state=state-1"),
        "the callback the machine holds is the one the provider sent"
    );
    assert_eq!(desk.provider.borrow().redeemed, 1, "the code was redeemed");
    assert_eq!(desk.held(), 0, "the flow was spent");
}

/// What a verified email is worth is the document's rule: a person the
/// provider verified whose email it does not vouch for is not admitted by
/// this machine. Red if the completion does not carry `email_verified` as
/// the body answered it.
#[test]
fn the_machine_holds_back_a_person_whose_email_is_not_verified() {
    let (ended, _) = run(HostIdentity, |desk| {
        desk.at_the_browser = Some(Person {
            email_verified: false,
            ..ada()
        });
        desk.provider.borrow_mut().class = Some("two-factor");
    });
    assert_eq!(ended, Some(LoginState::Unproven));
}

/// The machine asks for an authentication of one of two classes, and a person
/// the provider signed in by another is not admitted: the token is genuine,
/// the answer is `authentication_unmet`, and the machine ends in `refused`.
/// Red if the list the machine holds reaches the world empty, which would
/// admit her, or if the machine takes the refusal for the alarm.
#[test]
fn the_machine_is_refused_by_an_authentication_of_no_class_it_asked_for() {
    let (ended, desk) = run(HostIdentity, |desk| desk.at_the_browser = Some(ada()));
    assert_eq!(ended, Some(LoginState::Refused));
    assert_eq!(desk.asked, 1, "the token was asked for and judged");
    assert_eq!(desk.held(), 0, "the flow was spent");
}

/// Nobody signed in, so the code the machine's callback carries is one the
/// provider never gave: the provider refuses it, the machine reads
/// `provider_refused` as the completion's outcome and ends in `alarmed`, its
/// state for a refusal of the provider's own. Red if a refusal the contract
/// admits is taken for a breach, or if the machine cannot tell the
/// provider's refusal from the others.
#[test]
fn the_machine_raises_the_alarm_when_the_provider_refuses_the_code() {
    let (ended, desk) = run(HostIdentity, |_| {});
    assert_eq!(ended, Some(LoginState::Alarmed));
    assert_eq!(desk.asked, 1, "the provider was asked");
    assert_eq!(desk.held(), 0, "the flow was spent");
}

/// A host that configures no provider of the id the machine names begins no
/// flow, and the machine does not go on to finish one. Red if the machine
/// reads a flow id from a refusal.
#[test]
fn the_machine_ends_unbegun_when_no_flow_is_opened() {
    let (ended, desk) = run(HostIdentity, |desk| desk.provider_id = "another");
    assert_eq!(ended, Some(LoginState::Unbegun));
    assert_eq!(desk.drawn, 0, "no flow was opened");
}

/// A body that hands a subject back with a refusal breaks the contract of
/// `finish`, and the machine is told `error.seam.contract` in place of the
/// completion. Red if the start site delivers a fault as anything but the
/// breach.
#[test]
fn the_machine_is_told_of_a_body_that_breaks_the_contract() {
    let (ended, _) = run(Leaking, |_| {});
    assert_eq!(ended, Some(LoginState::Broken));
}

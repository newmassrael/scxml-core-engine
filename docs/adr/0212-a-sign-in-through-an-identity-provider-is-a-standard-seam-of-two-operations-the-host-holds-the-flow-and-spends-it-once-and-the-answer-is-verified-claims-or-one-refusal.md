# ADR 0212 — A sign-in through an identity provider is a standard seam of two operations: the host holds the flow and spends it once, and the answer is verified claims or one refusal

- Status: Accepted (2026-12-08), under the owner's standing rule: the most long-term correct, textbook structure,
  cost ignored, decided and not asked. The claim it answers is owner-approved. "Order of work" lists the steps;
  steps 1 to 3 land with this record.
- Amended before landing (2026-12-08), at three objections of the consumer that the main session accepted: a person
  who declines is `declined`, apart from `provider_refused` (D5, with the codes of each); the lifetime of a flow is
  the document's, given at `begin` (D2, D6); `finish` answers whether more than one factor was used (D4).
- Amended 2026-12-08, with the amendment of ADR 0170 that lets a seam take a value that may be absent and a list
  of a count: what an authentication must be is the document's rule and no rule of the host's configuration. `begin`
  is given the maximum age and the context classes the document asks for, either of which it may leave out;
  `finish` judges the token against what its flow asked and against nothing else, and answers when and in which
  class the person was authenticated (D2 to D6, D8). The marks of the record reach the completion of the call (ADR
  0170, "Amended 2026-12-08: the completion of a call keeps the marks of the record it carries"), so a `<log>` that
  reads a personal claim of the completion writes its marker (D4), and order step 8 is done.
- Amended 2026-12-21: order step 6 is done. The model of a call holds a value that may be absent and a list of a
  count as the statechart's model holds each, and a call carries a byte string that may be absent both ways (section
  "Amended 2026-12-21: order step 6").
- Requested by: mass-licensing claim 28 (a sign-in through an identity provider), which blocks the single sign-on an
  account may require of its staff. Its documents decide everything around the sign-in (which account requires it,
  which issuer an account trusts, which domains it admits, that a user is made on first sign-in or refused) and
  cannot decide whether a provider's answer is genuine: that needs the provider's keys, a signature check over JOSE
  or XML, and an HTTP exchange with the provider, which are the host's.
- Amends: ADR 0170, "Amended 2026-12-07: the host features are standard seams" (a standard seam that no host feature
  stood for before it; a standard seam that states its promises over a world state); docs/SCE_SEAMS.md sections 3.6
  and 9; docs/SCE_ACCEPTED_SUBSET.md section 2.12; docs/SCE_CODEC_CONSUMER_MIGRATION.md.
- Depends on: ADR 0170 (D1, D2, D5 and D8; "Amended in order step 5", items 1 and 10; "Amended 2026-12-07: the
  frame is stated"; "Amended 2026-12-07: the host features are standard seams"; "Amended 2026-12-08: a seam takes a
  value that may be absent and a list of a count"; "Amended 2026-12-08: the completion of a call keeps the marks of
  the record it carries"), ADR 0172 (the two clocks of a machine), ADR 0109 D14 (the marks of a schema).
- Related: ADR 0197 (a shared seam is linearizable to its contract), ADR 0178 D6 (the simulated world of a seam), ADR
  0169 D10 and D11 (what a formal judge reads of a deployment), ADR 0111 (the build entry a consumer generates by).

## Context

A sign-in through an identity provider is a protocol of two steps with the person's visit to the provider between
them. The service sends the person to the provider with a request it can recognise the answer to; the provider
authenticates the person and sends them back with an answer; the service checks that the answer is the provider's,
is addressed to it, is fresh, and answers the request it made. Three things about it decide the shape of this record:

- **What is checked is cryptography and network, and what is decided is policy.** Whether a signature verifies under a
  key the provider publishes is no decision of an application; which issuer an account trusts and what a verified
  email is worth are. The first is the host's and the second is a document's.
- **Something must be remembered between the two steps, and it is a secret of the service.** The request carries a
  `state` that ties the answer to the browser that began (RFC 6749, section 10.12), a `nonce` that ties the token to
  the request (OpenID Connect Core 1.0, section 15.5.2), and the challenge of a PKCE verifier that ties the code to
  whoever redeems it (RFC 7636). A session that held them would hold what an attacker needs to forge an answer to
  it, and a document that read them would be one more place they can leak from.
- **The answer returns to whichever session the provider sends the person back to**, which need not be the machine
  that began: a callback is a new request at the front door.

What the tree has for a capability of this kind is the standard seam of a host feature (ADR 0170, "Amended
2026-12-07"): a seam document in `sce:std`, each operation answering a record whose `outcome` is an enumeration with
one variant for success, the world below it holding what the feature keeps, and the body the host's. Five such seams
exist (`sce:std/crypto`, `sce:std/auth`). None holds an abstract state, and none states a promise that spans two
calls. The interface of a seam is generated for Rust and C11 and refused by name on every other backend (D2); a
statechart calls a seam on the lanes of `SEAM_CALL_LANES` (`sce-build/src/forge/seam_call.rs`): Rust, C11, and C++
over a C11 body.

No host feature of the form `<invoke type="sce-host-...">` exists for a sign-in, and none is added: since that
amendment the contracted call of a seam is the form a formal judge reads, and a capability that begins as a seam
needs no second form to migrate from.

## What the textbooks say

- **The authorization code grant, and its hardening.** RFC 6749 sections 4.1 and 10 (the grant; `state` against
  cross-site request forgery, 10.12; a code is redeemed once, 4.1.2 and 10.5); RFC 7636 (PKCE, the `S256`
  challenge); RFC 9700, the current best practice, which requires PKCE of every client, exact matching of the
  redirect, and a defence against mix-up (RFC 9207, the `iss` parameter of the response).
- **The identity token and its validation.** OpenID Connect Core 1.0, section 3.1.3.7, steps 1 to 13: decryption, the
  issuer, the audience and the authorized party, the signature and its algorithm, the expiry, the time of issue, the
  nonce, the authentication context class and the time of authentication. The refusals of D5 are measured against
  that list, step by step. Section 3.1.2.1 gives the two parameters of a request that ask for an authentication:
  `max_age`, the allowable time since the person was last actively authenticated, and `acr_values`, the context
  classes asked for, in order of preference; steps 12 and 13 are the checks of a token against what the request
  asked, and section 2 makes `auth_time` required of a token whose request carried `max_age`.
- **SAML 2.0.** The Web Browser SSO profile (Profiles, section 4.1.4) and its processing rules for a response
  (4.1.4.3): the signature, `Recipient`, `NotOnOrAfter`, `InResponseTo`, `AudienceRestriction` (Core, 2.5.1.4), and
  that a bearer assertion is taken once (4.1.4.5). Its signature is an XML Signature over a canonical form of a part
  of the document, and the attack that belongs to that form alone is signature wrapping, a valid signature over one
  element while the consumer reads another (Somorovsky, Mayer, Schwenk, Kampmann and Jensen, "On Breaking SAML: Be
  Whoever You Want to Be", USENIX Security 2012).
- **Authentication as agreement.** Lowe, "A Hierarchy of Authentication Specifications" (CSFW 1997): the strongest
  property of the hierarchy, injective agreement, says each run a responder completes corresponds to one run of the
  initiator, and to no other completed run. "A flow is finished at most once, and only a flow that was begun" is
  that property of the seam, stated of its two operations.
- **History variables.** Abadi and Lamport, "The Existence of Refinement Mappings" (1991): a specification may read
  variables that record what happened and that no implementation keeps. They are how a contract of bounded scalars
  states a property of a store it never reads (ADR 0170, `tx_slot`).
- **Data independence.** Wolper, "Expressing Interesting Properties of Programs in Propositional Temporal Logic"
  (POPL 1986): a program that only holds, compares and hands on a value behaves the same whatever the value. A flow id
  is such a value to a statechart, as a bearer token is (ADR 0170, "Amended 2026-12-07", item 4).
- **Fail-safe defaults.** Saltzer and Schroeder, "The Protection of Information in Computer Systems" (1975): the
  default is the denial. D5 applies it to the value a holder reads before anything was written into it.

## Decision

### D1. One seam, `sce:std/auth/identity.scxml`, of two operations

| Document | Kind | What it is |
|---|---|---|
| `sce:std/auth/identity.scxml` | seam `identity` | the operations `begin` and `finish`, their world and their contracts |
| `sce:std/auth/identity_begun.scxml` | event schema | what `begin` answers: `outcome`, `address`, `flow_id` |
| `sce:std/auth/identity_finished.scxml` | event schema | what `finish` answers: `outcome` and the nine claims |
| `sce:std/auth/identity_begin_outcome.scxml` | enumeration | the outcome of `begin` |
| `sce:std/auth/identity_finish_outcome.scxml` | enumeration | the outcome of `finish` |

A statechart imports the seam under an alias, `identity` in what follows, and calls `identity.begin` and
`identity.finish` by `<invoke type="sce:seam">`, as it calls any operation that answers (docs/SCE_SEAMS.md, section
3). It is one seam and not two because both operations read and change one state, the flows (ADR 0170, "one state,
one seam").

Two enumerations and not one: an outcome a consumer matches over should hold only what its operation can answer, and
of the five outcomes of `begin` and the fifteen of `finish` the two share one name, `provider_unreachable`.
`credential_outcome` serves two operations because they refuse alike; these do not.

### D2. `begin(provider, redirect, lifetime_s, max_age_s, acr)` opens a flow the host holds for as long as the document says

`provider` is the id a document names a provider's configuration by (D8), at most 64 bytes; `redirect` is the
address the provider is to send the person back to, at most 2048; `lifetime_s` is how long the flow may live, in
seconds, from 1 to 3600; `max_age_s` and `acr` are what the document asks of the authentication, below. It answers
`identity_begun`:

| Field | Type | When the outcome is `begun` | Otherwise |
|---|---|---|---|
| `outcome` | `enum:identity_begin_outcome` | `begun` | the refusal |
| `address` | `string[8192]` | where to send the person, not empty | empty |
| `flow_id` | `string[64]` | the id of the flow, not empty | empty |

- **What the host draws stays with the host.** For each flow it draws from its random source a `state` and a `nonce`
  of at least 128 bits (RFC 6749, section 10.10) and a PKCE verifier of 256 (RFC 7636, section 7.1), sends the `S256`
  challenge of the verifier and never `plain`, and keeps the three, the provider and the redirect under the flow id
  until the flow is spent or too old (D6). None of them is a field of a record, a parameter or a value a contract
  reads. A session holds the flow id.
- **The flow id is an opaque handle**, as a credential's token is: the world call `open` answers a text that is not
  empty and of which a contract knows nothing more. It is a text and no `handle:`, since a handle never crosses to a
  statechart. It is not the `state`: the `state` travels through the browser and the flow id does not, so knowing one
  does not give the other.
- **How long a flow lives is the document's rule.** How long a person may take at the provider is a decision about
  the service (a sign-in on a kiosk and one that waits for an administrator's approval differ), so `begin` is given
  it and the host keeps the flow no longer. It is a parameter every call writes, with no default: a default would be
  a rule that lives in the host. The contract's ceiling is one hour (D6); `0` and anything above 3600 are
  `invalid_argument`, and no flow is opened.
- **What an authentication must be is the document's rule, given at `begin`.** Whether an account takes a
  password, how recently its staff must have signed in at the provider, and which of a provider's classes it counts
  as a second factor are decisions about the service, account by account, as a flow's lifetime is. So `begin` is
  given them and the host's configuration of a provider holds none (D8):

  | Parameter | Type | What it asks | Left out |
  |---|---|---|---|
  | `max_age_s` | `optional<uint32>` | the oldest authentication the document takes, in seconds since the provider last actively authenticated the person; `0` asks for an authentication made anew | absent: any age will do |
  | `acr` | `list<string[256]>[8]` | the authentication context classes the document takes, in its order of preference; any one of them will do | empty: any class will do |

  The host sends them to the provider with the request (`max_age` and `acr_values`, OpenID Connect Core 1.0,
  section 3.1.2.1; in SAML the `RequestedAuthnContext` of the request, and `ForceAuthn` for an age of `0`) and keeps
  them with the flow, where `finish` judges the token against them (D3). They are written with the types a seam
  already has for "may be left out" and "several" (ADR 0170, "Amended 2026-12-08: a seam takes a value that may be
  absent and a list of a count"), and with no value that stands for "none": `0` is an age, the strictest, so it
  cannot also mean that no age was asked. A class is a name the provider and the document agree on (a URI, or a
  name of the provider's own), compared byte for byte and never interpreted; a class named by no name, an empty
  text in the list, is `invalid_argument`. Eight classes of 256 bytes are bounds of the contract: a request that
  lists more is asking for a policy, which is the document's to hold.
- **The world's calls.** `may_begin(provider, redirect, lifetime_s, max_age_s, acr)` says whether a flow may be
  opened and answers the refusals; `open` of the same five opens one and answers its id; `address(flow_id)` answers
  where to send the person. `open` requires room in the store and a lifetime within the ceiling, both of which
  `may_begin` grants with `begun`, so a body opens a flow only on `begun`.

The refusals of `begin`:

| Outcome | When |
|---|---|
| `invalid_argument` | the provider or the redirect is empty, the redirect is not one the provider's configuration admits (RFC 9700: the redirect is matched exactly), the lifetime is 0 or more than 3600, or a context class asked for is an empty text |
| `unknown_provider` | the host's configuration holds no provider of that id |
| `busy` | the flow store holds as many flows as it may (D6) |
| `provider_unreachable` | the address could not be made, since what the provider publishes about itself (its discovery document, its metadata) could not be read |

### D3. `finish(flow_id, callback)` spends the flow and judges the answer

`callback` is what the provider sent back to the redirect, as it arrived: the query of an OpenID Connect response,
or the body of the form a response is posted in. Its bound is the named bound `identity_callback` (16384), which a
deployment moves as it moves any named bound. The body makes the world's calls in this order, and the contract of
each call holds it to the order:

1. **`claim(flow_id, callback)`** finds the flow the id names, checks that it is neither spent nor too old and that
   the callback carries its `state`, and then spends it: from that call on, no finish takes that flow again. It
   answers one of four refusals of the flow, and then nothing was spent and nothing asked of the provider, or its
   go-ahead, `verified`.
2. **`verify(flow_id, callback)`**, which requires a flow that `claim` just spent, redeems the code with the flow's
   verifier and judges the token: its signature against the keys the provider publishes, its issuer, its audience,
   its time against the host's clock (D7), its nonce, and the authentication it records against what the flow's
   `begin` asked (D2): where a maximum age was asked, the token says when the person was authenticated and that
   time is no older than the age by the host's clock, within the skew of D7; where context classes were asked, the
   token names one of them (OpenID Connect Core 1.0, section 3.1.3.7, steps 12 and 13). A flow that asked neither is
   refused for nothing of its authentication: the host judges no rule that its configuration holds. It answers
   `verified` or one refusal, never one of the flow's.
3. **The claims are read**, each by a call of its own (`issuer`, `subject`, `email`, `email_verified`,
   `display_name`, `issued_ms`, `multi_factor`, `auth_time_ms`, `context_class`), each of which requires that
   `verify` answered `verified` for that flow. A body that
   reads a claim of a token that was refused breaks a precondition of the world, which its proof refuses (ADR 0170
   D4).

**Which refusals spend the flow.** `unknown_flow`, `flow_spent`, `flow_expired` and `state_mismatch` spend nothing:
until the `state` matches, the callback is not shown to be this flow's answer, and a request forged at the redirect
must not end a sign-in in progress. Every other outcome spends it: once the `state` matched, the code is the
provider's to redeem once (RFC 6749, section 4.1.2), so there is nothing a second finish of the flow could do but
replay.

### D4. The answer is the record `identity_finished`, whole or empty

| Field | Type | When the outcome is `verified` | On any refusal |
|---|---|---|---|
| `outcome` | `enum:identity_finish_outcome` | `verified` | the refusal |
| `issuer` | `string[1024]` | who asserts the claims, as the provider names itself; not empty | empty |
| `subject` | `string[256]` | the provider's id of the person, unique under the issuer and never reassigned; not empty | empty |
| `email` | `string[254]` | the address the provider holds, or empty | empty |
| `email_verified` | `bool` | whether the provider says the person controls it | `false` |
| `name` | `string[256]` | the name the provider shows the person by, or empty | empty |
| `issued_ms` | `int64` | when the token was issued (D7) | 0 |
| `multi_factor` | `bool` | whether the token records an authentication by more than one factor, by the tables below | `false` |
| `auth_time_ms` | `optional<int64>` | when the provider authenticated the person (`auth_time`, `AuthnInstant`), in the form of `issued_ms`; absent when the token does not say | absent |
| `acr` | `optional<string[256]>` | the authentication context class the token names (`acr`, `AuthnContextClassRef`), as the provider wrote it; absent when the token names none | absent |

- **Who signed in is the pair of issuer and subject.** An email is a claim about the person and no identifier (OpenID
  Connect Core 1.0, section 5.7): what a verified email is worth, and whether an account links a person by one, is a
  document's rule. The seam never answers `email_verified` on the provider's silence.
- **The bounds** are the larger of the two protocols': an issuer is a URL in one and an entity id of at most 1024
  characters in the other (SAML Core, 8.3.6); a subject is at most 255 characters in one (OpenID Connect Core 1.0,
  section 2) and a persistent name identifier of at most 256 in the other (SAML Core, 8.3.7); an email address is at
  most 254 bytes (RFC 5321, section 4.5.3.1, as corrected).
- **The subject, the email and the name are marked `personal`** (ADR 0109 D14) in the record's schema: a durable
  log writes a personal value as its keyed digest, so that equal values correlate and none is read. The mark is what
  a host and a document that takes the record as a schema read, and it reaches the completion of the call: the
  record the build derives for `done.invoke.<id>` takes each field's mark with its type (ADR 0170, "Amended
  2026-12-08: the completion of a call keeps the marks of the record it carries"), so `_event.data.subject`,
  `_event.data.email` and `_event.data.name` are personal values wherever a mark is judged, and a `<log>` of one,
  or of a value computed from one, writes `sce-personal` in its place. The mark is the field's and not the value's:
  one carried into a place of no mark, as `<assign location="who" expr="_event.data.subject"/>` carries the subject
  into a text variable, is no longer marked there (docs/SCE_ACCEPTED_SUBSET.md, section 2.15, "What a `<log>`
  shows"), so a document that keeps a claim keeps it out of a log or holds it in a record whose schema marks it. The
  class and the time of an authentication carry no mark: they say how a person signed in and not who.
- **What the token says of the authentication is answered as the token says it.** `auth_time_ms` and `acr` are
  absent where the token carries no such claim, which OpenID Connect allows of both (Core 1.0, section 2: `acr` is
  optional, and `auth_time` is required only of a request that carried `max_age`); an empty text and a zero would
  each be a value a provider could have written. A flow that asked a maximum age is verified only with the time
  present, and one that asked for classes only with one of them in `acr` (D6), so a document that asked reads a
  present value. Which class is worth what stays the document's: it compares `acr` with the names it listed.
- **No token crosses the seam.** The identity token, an access token and a refresh token stay with the host; the
  nine claims are everything a document is given. A document that needs another claim asks for a field of this
  record in a record of its own.

**`multi_factor` is read by two tables, and is `false` wherever they do not decide it.** Whether an account requires
a second factor is a document's rule, and a document can apply it only if the seam says what the provider recorded.
It is a reading of the methods, beside `acr`, which is the class as written: a document that trusts a provider's
own class names lists them at `begin`, and one that wants a second factor of any provider tests `multi_factor`.
What a provider records is a list of method names in one protocol and one class name in the other, so the seam fixes
the reading here, as part of the contract; a host that reads them otherwise does not keep it.

In OpenID Connect the token's `amr` claim holds the methods (RFC 8176, section 2). Each registered value is of one
class of factor, or of none:

| Class | `amr` values |
|---|---|
| knowledge, something the person knows | `pwd`, `pin`, `kba` |
| possession, something the person has | `hwk`, `swk`, `otp`, `sms`, `tel`, `sc`, `pop` |
| inherence, something the person is | `face`, `fpt`, `iris`, `retina`, `vbm` |
| the provider's own statement that several factors were used | `mfa` |
| none | `geo`, `rba`, `user`, `wia`, `mca`, and every value the registry does not hold |

`multi_factor` is `true` when `amr` holds `mfa`, or holds values of at least two of the three classes; it is `false`
otherwise, and when the token carries no `amr`. Two methods of one class are one factor (`pwd` and `kba`), several
channels are not several factors (`mca`), and a value outside the registry counts for nothing, whatever a provider
means by it.

In SAML 2.0 the assertion's `AuthnContextClassRef` names one class (Authentication Context for SAML 2.0, section 3.4).
`multi_factor` is `true` for these and `false` for every other URI:

| `AuthnContextClassRef` | Why |
|---|---|
| `urn:oasis:names:tc:SAML:2.0:ac:classes:MobileTwoFactorContract` | two factors by its definition |
| `urn:oasis:names:tc:SAML:2.0:ac:classes:MobileTwoFactorUnregistered` | two factors by its definition |
| `urn:oasis:names:tc:SAML:2.0:ac:classes:SmartcardPKI` | a smartcard with a private key and a PIN, two factors by its definition |
| `https://refeds.org/profile/mfa` | the REFEDS MFA Profile, the class federations name a second factor by |

`Password`, `PasswordProtectedTransport`, `Kerberos`, `X509`, `Smartcard`, `SoftwarePKI`, `TimeSyncToken`, `TLSClient`,
`unspecified` and the rest each record one factor or none, and a URI of a provider's own is not read. The reading
fails closed: a provider that states a second factor in a vocabulary the tables do not hold is read as `false`, and
an account that requires one of it is refused until its provider states it in a way the tables read.

### D5. The refusals are closed over both protocols

`identity_finish_outcome` has one success and fourteen refusals. The claim named ten; four are added here, each
because both protocols have the case and none of the ten says it:

- **`declined`.** The commonest unhappy path of the flow has no name among the ten: the person refuses at the
  provider, gives the sign-in up, or cannot be signed in without an interaction the request did not allow, and the
  callback carries `error=access_denied` (RFC 6749, section 4.1.2.1) or one of its kin. Nothing is wrong with the
  deployment and nothing was forged. A document answers it quietly: it shows the person the sign-in again.
- **`provider_refused`.** The provider refused what the host asked of it: the request, or the exchange of the code
  at the token endpoint, among them the refusal PKCE exists to produce, a verifier that does not match the challenge
  (RFC 7636, section 4.6). The provider was reached, so it is not `provider_unreachable`, and no token exists to be
  judged. Either the deployment is misconfigured or somebody redeemed a code that was not theirs, so a document
  treats it as an alarm. The two are apart because the two answers are: a consumer that counted every person who
  pressed "cancel" among its alarms would stop reading them.
- **`malformed`.** An answer that cannot be read, or lacks a part every answer has, is none of the token's
  refusals: a host with no name for it would answer `signature_invalid` for a token that carries no signature to
  check, and a consumer would count forgeries that are parse errors.
- **`authentication_unmet`.** Steps 12 and 13 of the token's validation (the authentication context class, and the
  time of authentication against a maximum age) judge a genuine token, and so does the same check of a SAML
  assertion. An account that requires a second factor of its provider is the case; without the variant a host could
  only pass the token or call it something it is not. What the token is held to is what the flow's `begin` asked
  (D2) and nothing else, so the outcome is answered only of a flow that asked a maximum age or a context class; the
  contract says so in a clause of its own (D6).

Widening the enumeration later would break every document that matches over it, so the test of closure is made
now, against the validation steps of each protocol:

| Outcome | OpenID Connect (Core 1.0, 3.1.3.7; RFC 6749; RFC 7636) | SAML 2.0 (Core; Profiles 4.1.4) |
|---|---|---|
| `unknown_flow` | no begin answered the flow id | the same; and a response nobody asked for (no `InResponseTo`, the IdP-initiated form), which belongs to no flow |
| `flow_spent` | the flow was finished before | the same; a bearer assertion is taken once (Profiles 4.1.4.5), and its request is the flow |
| `flow_expired` | the flow is older than the store keeps one | the same |
| `state_mismatch` | `state` is not the flow's (RFC 6749, 10.12) | `RelayState` is not the flow's |
| `declined` | an `error` of the response that says the person did not complete the sign-in (the first table below) | a `Status` that says so (the second table below) |
| `provider_refused` | every other `error` of the response but the two the next row takes; every error of the token endpoint (RFC 6749, 5.2) | every other `Status` that is no `Success` but the one the next row takes |
| `provider_unreachable` | the token endpoint or the key set could not be reached; `server_error` and `temporarily_unavailable` | the artifact resolution endpoint or the metadata that holds the keys could not be reached; a bare `Responder` |
| `malformed` | no `code` and no `error`; no identity token in the token response; a token that is no JWT, cannot be decrypted (step 1), or lacks `iss`, `sub`, `aud`, `exp` or `iat` | XML that is not well-formed or not valid against the schema; no assertion, or more than one; no `NameID`; an `EncryptedAssertion` that cannot be decrypted |
| `signature_invalid` | the JWS does not verify under a key of the provider's set, or its algorithm is `none` or one the configuration does not admit (steps 6 to 8) | the assertion that is read is not covered by a valid signature under the provider's key: unsigned, a digest or a signature value that fails, or a signature over another element than the one read (wrapping) |
| `issuer_mismatch` | `iss` is not the provider's issuer (step 2), nor is the `iss` of the response where it carries one (RFC 9207) | `Issuer` of the response or of the assertion is not the provider's entity id |
| `audience_mismatch` | `aud` does not hold the client id, or holds an audience the client does not trust, or `azp` is another client (steps 3 to 5) | `AudienceRestriction` does not name this service (Core 2.5.1.4); `Recipient` or `Destination` is not the redirect (Profiles 4.1.4.3) |
| `expired` | `exp` has passed, or `iat` is too far from the host's clock (steps 9 and 10) | `NotOnOrAfter` or `NotBefore` of `Conditions`, or `NotOnOrAfter` of the subject's confirmation, excludes the host's clock |
| `nonce_mismatch` | `nonce` is not the flow's (step 11) | `InResponseTo` of the response or of the subject's confirmation is not the id of the flow's request |
| `authentication_unmet` | `acr` is none of the classes the flow asked for, or the token carries none; `auth_time` is older than the maximum age the flow asked, or the token carries none (steps 12 and 13); `unmet_authentication_requirements` of a flow that asked either | `AuthnContextClassRef` is none of the classes the flow asked for; `AuthnInstant` is older than the age it asked; `NoAuthnContext` of a flow that asked either |

Every check a SAML service provider makes of a response is in a row, and no row is empty for either protocol, so a
second protocol adds no variant.

**Which refusal of the provider is which outcome** is part of the contract, code by code, since a document answers
`declined` and `provider_refused` differently. Each table is closed by its last row: a code it does not name is
`provider_refused`, the loud one, so that a code a provider adds tomorrow is looked at and not waved through.

The `error` of an OpenID Connect authentication response, in the callback (the `state` matched, so the flow is spent):

| `error` | Defined by | Outcome |
|---|---|---|
| `access_denied` | RFC 6749, 4.1.2.1 | `declined` |
| `login_required`, `consent_required`, `interaction_required`, `account_selection_required` | OpenID Connect Core 1.0, 3.1.2.6 | `declined` |
| `unmet_authentication_requirements` | OpenID Connect Core Error Code unmet_authentication_requirements | `authentication_unmet` where the flow asked a maximum age or a context class; `provider_refused` where it asked neither |
| `server_error`, `temporarily_unavailable` | RFC 6749, 4.1.2.1 | `provider_unreachable` |
| `invalid_request`, `unauthorized_client`, `unsupported_response_type`, `invalid_scope` | RFC 6749, 4.1.2.1 | `provider_refused` |
| `invalid_request_uri`, `invalid_request_object`, `request_not_supported`, `request_uri_not_supported`, `registration_not_supported` | OpenID Connect Core 1.0, 3.1.2.6 | `provider_refused` |
| any other value | | `provider_refused` |

The answer of the token endpoint to the exchange of the code:

| Answer | Defined by | Outcome |
|---|---|---|
| `invalid_grant`: the code is unknown, expired, redeemed before, given to another client or for another redirect, or its verifier does not match the challenge | RFC 6749, 5.2; RFC 7636, 4.6 | `provider_refused` |
| `invalid_client`, `unauthorized_client`, `invalid_request`, `unsupported_grant_type`, `invalid_scope` | RFC 6749, 5.2 | `provider_refused` |
| any other `error`, and any status of the 4xx class with none | | `provider_refused` |
| a status of the 5xx class, or no answer | | `provider_unreachable` |
| a success that cannot be read, or that holds no identity token | | `malformed` |

The `Status` of a SAML 2.0 response (Core, 3.2.2.2). A second-level `StatusCode` the table names decides; where there
is none, or the table does not name it, the top-level code does:

| `StatusCode` | Level | Outcome |
|---|---|---|
| `AuthnFailed`, `RequestDenied`, `NoPassive` | second | `declined` |
| `NoAuthnContext` | second | `authentication_unmet` where the flow asked a maximum age or a context class; `provider_refused` where it asked neither |
| `Success` | top | none: the assertion is judged |
| `Responder` | top | `provider_unreachable` |
| `Requester`, `VersionMismatch` | top | `provider_refused` |
| any other top-level value | top | `provider_refused` |

So `Responder` with `AuthnFailed` is `declined`, `Requester` with `InvalidNameIDPolicy` or `UnsupportedBinding` is
`provider_refused`, and `Responder` with `NoAvailableIDP` is `provider_unreachable`. `NoPassive` stands with
`login_required`: the provider could not sign the person in without showing them something. `UnknownPrincipal` is
not among the declined: the host's request names no subject, so a provider that answers it was asked something the
host did not send. The same reading decides a provider's word that an authentication requirement was not met, of a
flow that asked none: it answers nothing the host sent, so it is the alarm and not `authentication_unmet`.

Two decisions are read off the table of outcomes:

- **A response nobody asked for is `unknown_flow`.** The seam has no operation that takes an answer without a flow,
  so the IdP-initiated form of SAML is not served; a service that wants a person to arrive from the provider's portal
  begins a flow when they arrive.
- **`expired` is "the host's clock is outside the time the token is valid for"**, past its end or before its
  beginning, since both protocols state a window and a consumer does the same with either.

`identity_begin_outcome` is closed the same way: both protocols name the provider, both need the address made from
what the provider publishes, and neither has a refusal of beginning the other lacks.

**The first variant of each enumeration, and its value zero, is a refusal**, and the success is the last. A holder
of the type that nothing was written into reads as its first variant in Rust and as zero in Go and C, and a sign-in
nobody finished must not read as `verified`. The standard seams before this one lead with their success; none of
them answers who a person is.

### D6. The promises are clauses over a world state, and the flows are the world's

**Where the state is written.** ADR 0170 gives a seam two states: the abstract state of a body (`<sce:state>`), and
the world state (`<sce:world-state>`), history variables its contracts read of what is below the seam. The flows are
written as the second, for three reasons, each sufficient:

- A body that kept the book of flows and answered `flow_spent` from it would branch on its own field, which D5
  clause 3 of ADR 0170 refuses as a decision; a library seam learns a refusal from its world (`tx_slot`, "Amended in
  order step 5", item 10).
- The callback reaches whichever session the provider sends the person back to, so the machine that finishes a flow
  is in general not the one that began it, and a body is one machine's.
- The standard seams of the host features hold no abstract state: what each keeps is the world's (ADR 0170, "Amended
  2026-12-07", item 1).

The request this record answers says "the seam's abstract state" for the lifetime of a flow and the bound of the
store; the state of the seam's specification that holds them is the world state, and that is where they are.

**The world state.**

| Field | Type | What it records |
|---|---|---|
| `opened`, `spent` | `uint64` | how many flows were ever opened, and ever spent |
| `held` | `uint32` | how many flows the store holds now: opened, not spent, not dropped for their age |
| `last_opened`, `last_spent` | `string[64]` | the id of the flow opened last, and of the flow spent last |
| `last_lifetime_s`, `spent_lifetime_s` | `uint32` | the lifetime the flow opened last, and the flow spent last, was opened with |
| `spent_age_ms` | `uint32` | the age of the flow spent last, when it was spent |
| `flow_begun` | `bool` | of the flow the last finish named: whether a begin ever answered its id |
| `flow_spends` | `uint32` | of the flow the last finish named: how many times it was ever spent |
| `pending`, `proved` | `bool` | a spent flow awaits the judgement of its token; that judgement was `verified` |
| `read_ms`, `token_issued_ms`, `token_expires_ms` | `int64` | the host's clock when the token was judged, and the token's time of issue and its end |
| `last_max_age_s`, `spent_max_age_s` | `optional<uint32>` | the maximum age the flow opened last, and the flow spent last, asked; absent where it asked none |
| `last_acr`, `spent_acr` | `list<string[256]>[8]` | the context classes the flow opened last, and the flow spent last, asked for; empty where it asked for none |
| `token_auth_ms`, `token_acr` | `optional<int64>`, `optional<string[256]>` | when, and in which context class, the token that was judged says the person was authenticated; each absent where it does not say |

`flow_begun` and `flow_spends` are what make two of the promises exact. A contract holds no map (ADR 0170 D2), so it
cannot read "the count of the flow f" for every f; it reads the entry of the one flow the call names, which the
history holds for every flow and the world state shows for that one.

**The promises**, each as the clauses of `finish` that state it:

| Promise | Clause of `finish` | Held by |
|---|---|---|
| A flow is finished at most once | `world.flow_spends <= 1`: the flow this finish named was spent at most once in all; and `world.spent <= world.opened`, nothing is spent from a store that holds none, and the flow spent last is not spent again | the body's proof, from `claim` |
| An answer is verified or refused, never partial | `verified` has an issuer and a subject; any refusal has every claim empty, `false` or 0 | the checked caller at every call, and the body's proof |
| A refused finish gives no claim | the same clause; and each world call that reads a claim requires `proved` | the same; the body's proof for the world's precondition |
| A flow id no begin answered is `unknown_flow` | `world.flow_begun` or the outcome is `unknown_flow`; an empty flow id is `unknown_flow` | the body's proof, from `claim`; the checked caller for the empty id |
| A refusal of the flow spends nothing, and every other answer spends it | the four outcomes leave `world.spent` and `world.last_spent`; every other adds one and names the flow | the body's proof |
| A flow is spent no older than the lifetime its begin gave | `world.spent_age_ms <= world.spent_lifetime_s * 1000`; and the flow opened last is spent under the lifetime its `begin` was given, `world.spent_lifetime_s === world.last_lifetime_s` | the body's proof, from `claim` and `open` |
| Nothing awaits judgement after a finish | `!world.pending`, and `world.proved` exactly when the outcome is `verified` | the body's proof |
| A finish judges the authentication against what the flow's begin asked | a flow that is spent is spent under what it asked, which for the flow opened last is what its `begin` was given: `world.spent_max_age_s === world.last_max_age_s` and `world.spent_acr === world.last_acr`; a refusal of the flow leaves both | the body's proof, from `claim` and `open` |
| A verified answer of a flow that asked a maximum age is no older | `world.spent_max_age_s === null`, or `result.auth_time_ms` is present and `world.read_ms - result.auth_time_ms.value <= world.spent_max_age_s.value * 1000 + 300000` | the body's proof, from `verify` and `auth_time_ms` |
| A verified answer of a flow that asked for classes names one of them | `len(world.spent_acr) === 0`, or `result.acr` is present and equals one of `world.spent_acr[0]` to `[7]`, each read behind a test of the list's count | the body's proof, from `verify` and `context_class` |
| The claims of the authentication are the token's | on `verified`, `result.auth_time_ms === world.token_auth_ms` and `result.acr === world.token_acr`; on any refusal both are absent | the body's proof; the checked caller for the refusal |
| The host judges no rule of its own | `authentication_unmet` only where `world.spent_max_age_s !== null` or `len(world.spent_acr) !== 0` | the body's proof, from `verify` |

and of `begin`: a flow id and an address exactly when the outcome is `begun`, and a lifetime outside 1 to 3600 and
a context class that is an empty text are each `invalid_argument` (the checked caller and the proof); the id
answered is the id of the flow the store opened, one flow more was opened, and the store holds it under the
lifetime, the maximum age and the classes given, exactly when it is `begun`.

A contract names one flow at a time, so the lifetime, and what was asked of the authentication, are tied across the
two operations where it can name the flow on both sides: for the flow opened last. For every other flow the clause
says its age was within a lifetime of 1 to 3600 seconds, the one its own `begin` gave, and that its token was held
to the maximum age and the classes the store spent it under, the ones its own `begin` gave, which the store keeps
with the flow.

The contract's language has no quantifier, so "one of the classes" is written out, one term for each of the eight
places a list may fill, each behind a test of the count (docs/SCE_SEAMS.md, section 2.7); the same holds of "no
class is an empty text" at `begin`. Two lists of texts are compared whole only in clauses over the world state,
which the body's proof reads: a clause the checked caller reads at a call of C11 compares no two lists of texts.
An age is reckoned in the integers, so a time of 64 bits and an age of 32 meet without a conversion.

**A flow's lifetime is finite and the store is bounded.** The lifetime is the document's, given at `begin` under a
ceiling of the contract (D2); the other two are ceilings under which a host configures a number of its own:

| Bound | Ceiling of the contract | Clause | Who sets it under the ceiling |
|---|---|---|---|
| The lifetime of a flow | 3600 s, one hour | `begin` refuses more; a flow that is spent was no older than its own | the document, at each `begin`; ten minutes is usual |
| The flows the store holds | 65 536 | `open` requires room, and `begin` leaves at most that many | the host, by its memory |
| The clock skew of a token, and of the age of an authentication | 300 000 ms, five minutes | D7 | the host; one to two minutes is usual |

A flow past its lifetime is dropped by the store as it is asked (`held` may fall at `may_begin` and at `claim`), and
a full store answers `busy`: an attacker who begins flows without finishing them fills the store for at most one
lifetime, and no memory grows without bound. Whether the store remembers a spent or an expired flow long enough to
answer `flow_spent` or `flow_expired`, or forgets it and answers `unknown_flow`, is the store's: all three refuse.

**What a proof of a body assumes.** The world's contracts are what the host's store, provider client and clock must
keep; they are assumptions of a body's proof and premises of the deployment (ADR 0170 D7). Two are named here
because a store that serves several sessions can break them where one that serves one cannot: `may_begin` and `open`
of one `begin` are one reservation of the store, and `claim`'s check and its spending are one atomic step, a
compare-and-set of the flow. A store shared between machines is a shared seam, judged by linearizability against
this contract as its sequential specification (ADR 0197).

### D7. Time enters through the world's clock

A machine reads two clocks (ADR 0172): the monotonic instant of its turn, `_x.now_ms`, and the wall clock, which
`sce-host-clock-now` answers as `utc_ms`, milliseconds since 1970-01-01T00:00:00Z. A token's times are wall times,
so the clock that judges them is the host's wall clock, read below the seam when `verify` runs:

- `issued_ms` of the record is the token's time of issue (`iat`, `IssueInstant`) in the form of `utc_ms`, so a
  document compares it with a `utc_ms` it read and with nothing else. It is the provider's clock, and a document
  that needs the host's time of the sign-in reads the host's clock.
- A `verified` answer means `token_issued_ms <= read_ms + 300000` and `read_ms < token_expires_ms + 300000`: the
  token was issued no later than the skew after the host's clock, and the host's clock is before the skew after its
  end. The skew is bounded by the contract and configured below it.
- `auth_time_ms` of the record is the token's time of the authentication (`auth_time`, `AuthnInstant`) in the same
  form, and the age a `begin` asks a maximum of is the host's clock at the judgement less that time: a `verified`
  answer of a flow that asked `max_age_s` means `read_ms - token_auth_ms <= max_age_s * 1000 + 300000`, the same
  skew.
- The age of a flow is measured by the store, which should measure it by a clock that does not go back; the contract
  states the age and not the clock.

No document passes a time to the seam, and none can move the clock a token is judged by.

### D8. A provider is configuration, and a document names it by id

The host's configuration holds, under each provider's id: its issuer (from which the endpoints and the key set are
discovered, or the endpoints themselves), the client id, a reference to the client secret, the redirects it admits,
the signature algorithms it admits and the scopes it asks for (`openid`, and `email` and `profile` for the claims of
D4). It holds no authentication context and no maximum age: what an authentication must be is each flow's, given at
`begin` (D2), so that two accounts of one provider may ask differently and no rule of a sign-in lives where a
document cannot read it. The client secret is a host secret, as every secret parameter is: a document never reads
it and no record carries it. A document names the provider by its id, a text it holds as data; which provider an
account uses is the document's rule, and what the id means is the host's.

### D9. What SCE ships, and what the host gives

SCE ships the five documents of D1, the interface each language generates from the seam (the world's trait, the
operations' trait, the checked caller; the C11 header), the harness the generator writes from the contract for a body
a consumer registers, the simulated world, and a worked example in `tests/seam_consumer`: a statechart that calls
both operations, a body over any world, a provider double, and a test for each refusal.

SCE ships no JOSE, no XML Signature, no HTTP client and no flow store, and this record adds no dependency to any
crate or runtime. They are the world below the seam, which a deployment writes as an adapter to the libraries it
already trusts for them, exactly as it writes the key store below `mac` and the checker below `password` (ADR 0170,
"Amended 2026-12-07": the host gives each body over its own key store, random source and issuer). A verifier of
signatures inside a generated runtime would be a second implementation of cryptography a deployment must also trust,
on every lane, to save an adapter of a few calls.

**The provider double** is a world of the seam, written once in the example's test: a flow store with a clock the test
moves, the configuration of one provider, and a model of the provider that issues a code when the person signs in
and answers a token for it, whose signing key, issuer, audience, nonce, times and authentication (its class, its
time, and whether the token says either) the test sets. The provider records the authentication it made, whatever
the request asked, and the host's side judges it against what the flow asked. Each refusal comes from its cause (a
token signed by a key the provider does not publish is `signature_invalid`), and none is scripted as an answer. It
stands in for the signature and the challenge by functions of its own, as the example's key store stands in for a
MAC, so it tests the seam, the body and a statechart, and it is no test of a host's adapter: the host's tests stand
up a provider that speaks the protocol and run the same list of refusals against it.

### D10. Lanes

The seam stands where the standard seams of the host features stand: its interface is generated for Rust and C11,
every other backend refuses the document by name, and a statechart that imports it is generated on the lanes of
`SEAM_CALL_LANES`: Rust, C11, and C++ over a C11 body (ADR 0170, "Amended for a C11 machine that calls a seam" and
"Amended for a C++ machine that calls a seam"). Nothing in this seam is of one lane: a call carries the maximum age
and the list of classes into `begin`, and the time and the class back from `finish`, on each of the three (ADR
0170, "Amended 2026-12-08: a seam takes a value that may be absent and a list of a count", item 7). The worked
example runs on Rust. The records and the enumerations are standard
documents of their kinds and generate on every backend, so a host in any language names the claims by the generated
type.

### D11. Nothing is added to the grammar or the diagnostics, and nothing to the generator that is this seam's

Every form the documents use is a form of every seam: a world state and its frames, a record an operation answers
that holds texts, a named bound, the marks of a schema, and, since the amendment of 2026-12-08, a value that may be
absent and a list of a count, which ADR 0170 gave to seams as the types a statechart already has (its "Amended
2026-12-08: a seam takes a value that may be absent and a list of a count"). No arm of the generator names this
seam. No diagnostic code is added and no schema or wire surface changes.

## Consequences

- A document decides a sign-in by reading one record: it branches on `outcome`, and on `verified` reads the issuer,
  the subject and what else it wants. It holds a flow id between the two calls and nothing the host drew.
- An account moves from OpenID Connect to SAML by a change of the host's configuration of its provider; no document
  changes, since neither the operations, nor the record, nor the enumeration do.
- A host writes an adapter of fourteen world calls over its store, its HTTP and JOSE libraries and its clock, and its
  body may be the example's, which decides nothing.
- An account's rule of what an authentication must be is written in the account's documents and nowhere else: the
  host forwards what a `begin` asks and holds a token to it. A host that held such a rule in its configuration
  before this amendment drops it, and its documents ask at `begin`.
- A consumer that proves its body with Kani proves it against the callback's bound; the bound is named so that a
  proof may run at a smaller number than a deployment serves.
- The standard library gains two records and two enumerations that every backend generates; the committed Swift tree
  of the static data model, which generates every record and enumeration of the library, gains four units.

## Alternatives rejected

- **The flows as the abstract state of a body.** D6.
- **One operation that redirects and waits.** A call of a seam returns; the person's visit to the provider takes as
  long as the person takes, and the answer arrives at another request. Two operations with a flow between them is
  the protocol's own shape.
- **The `state`, the nonce and the verifier in the session, the host stateless.** It is what the claim rules out,
  and for cause: the session is the document's, and a document that holds them can log them, send them or compare
  them wrongly. The contract does not say how the host keeps a flow, only that it is spent
  once.
- **The token to the documents, validated there.** A document has no key set and no signature check, and a rule
  written twice (once in every consumer) is the rule this seam exists to write once.
- **The claims as functions of the world.** A function is applied by the Rust harness alone (ADR 0170, "Amended
  2026-12-07", item 3), and the claims of a token are no function of the flow id: they exist once `verify` has run.
  They are calls that require it.
- **A `handle:` for the verified token**, lent by `verify` and released after the reads. It would state the same
  order with one more call and a type per lane; the two flags of the world state state it with none.
- **One enumeration for both operations**, and **the success first**. D1 and D5.
- **The authentication an account requires in the host's configuration of its provider.** It is where the first
  writing of this record put it. The rule would then be one no document reads, one per provider and not per account,
  and the outcome `authentication_unmet` would report a decision made outside every document. D2 and D8.
- **A zero for "no maximum age", and an empty text for "no class".** Each is a value with a meaning of its own
  (`max_age=0` asks for an authentication anew), and the seam's types say "may be left out" and "several" without
  one. D2 and D4.
- **`finish` given what to hold the token to.** The callback returns to whichever session the provider sends the
  person back to, and what was asked must be what was sent to the provider: the flow is where both are true. D2.
- **SAML now.** The contract is the same and the verification is not: an XML Signature brings canonicalization,
  references and the wrapping attacks, a surface with its own list of refusal tests. Landing it beside the first
  protocol would make one step of two verifications; it is a step of its own (order step 4).
- **A host feature type beside the seam.** Context.

## Order of work

1. **This record and the documents** of D1, with the sections of docs/SCE_SEAMS.md,
   docs/SCE_ACCEPTED_SUBSET.md and docs/SCE_CODEC_CONSUMER_MIGRATION.md.
2. **The interface and the harness are held by tests** of `sce-build`: the documents are checked as a seam, generate
   for Rust and C11 and are refused elsewhere, the Rust unit declares the world's calls and the operations, the
   checked caller checks the clause that says an answer is whole or empty, and the harness and the simulated world
   are written from the contract.
3. **The worked example** in `tests/seam_consumer`: the statechart, the body, the provider double and a test for
   each refusal of both enumerations.
4. **SAML 2.0**, later, under the same two operations and the same records: `begin` answers the address of an
   `AuthnRequest` in the redirect binding, whose id the flow holds as it holds a nonce and whose `RelayState` is the
   flow's `state`; `finish` takes the posted response as its callback. The step brings the host-side guidance for
   the XML Signature (the element read is the element signed), a provider double that issues assertions, and the
   same refusal tests by the right column of D5's table. It changes no document of D1; if it finds a refusal with no
   row, this record is amended before the step lands and not after.
5. **The store as a shared seam.** When the monitor of ADR 0197 is in the tree, the flow store of a deployment that
   serves several sessions is judged linearizable to this contract; until then it is a premise the judge lists (D6).
6. **The model of a machine that calls it.** The formal judge's document model reads a record an operation answers
   and a text since ADR 0170's "Amended 2026-12-08: the model of a call holds what a call carries". It refuses by
   name a call that takes or answers a value that may be absent, and one that takes a list (item 5 of that
   amendment; item 7 of "Amended 2026-12-08: a seam takes a value that may be absent and a list of a count"), so a
   statechart that calls `begin` or `finish` has no model until the model holds a domain of each; the step is
   that. Done (section "Amended 2026-12-21: order step 6").
7. **C11 and C++ callers.** Done for every seam by ADR 0170's amendments for a C11 and a C++ machine that calls a
   seam; this seam adds nothing to them. No test of this tree generates a C11 or a C++ statechart that calls
   `identity`: the worked example is Rust's, and a second lane's is a step of its own.
8. **The marks of a record reach the completion of a call.** Done, for every standard seam at once, by ADR 0170,
   "Amended 2026-12-08: the completion of a call keeps the marks of the record it carries": the record the build
   derives for the completion takes each field's `sce:sensitivity` from the schema of the record the operation
   answers, so what ADR 0109 D14 says of a marked field holds of `_event.data` too (D4).
9. **What the document asks of the authentication.** The amendment of 2026-12-08: `begin` takes `max_age_s` and
   `acr`, the world keeps them with the flow and `verify` holds the token to them, `finish` answers `auth_time_ms`
   and `acr`, and the worked example asks for both and has a test for each way an authentication fails what was
   asked.

## Amended 2026-12-21: order step 6

Order step 6 owed a model of a call that takes or answers a value that may be absent and of one that takes a list of
a count. ADR 0241 D0 rests on it. Four decisions, in `formal::seam_model`, `formal::document_model` and
`forge::seam_call`:

1. **The model of a call holds them as the statechart's model does.** The contract module of a seam explores a value
   that may be absent as the sequence of nothing or of its value (`<<>>`, `<<v>>`) and a list up to
   `MaxListLength` (ADR 0170, "Amended 2026-12-08: a seam takes a value that may be absent and a list of a count",
   item 5). The model of a call reads the values the chart holds, which `Values.tla` writes as `Absent` and
   `Present(v)` (ADR 0055) and as a sequence of the list's elements, so the one translation of a clause writes, where
   it reads a call, `null` as `Absent`, `x.value` as `VariantGetUnsafe("Present", x)`, `x ?? d` as `IF x = Absent
   THEN d ELSE ...`, and a present value compared with an optional one as `Present(v)`; that is how it already writes
   a text as its code points where the module writes its bytes. An answer that may be absent is explored over
   `Absent` and `Present` of each value of its element's domain; a present text and an element of a list of texts
   are code points, measured by `Utf8Length`.
2. **A list is the chart's argument and is explored by no outcome.** A call takes a list by the name of the list
   variable that holds it (ADR 0170, the same amendment, item 7), whose bound is at most the parameter's where the
   call is written (`validation/seam-call`), and the model takes that variable's value as it is. No call answers a
   list, and a seam whose state or world state holds one is refused by name, so the model of a call explores no list
   and declares no `MaxListLength`.
3. **A call carries a byte string that may be absent both ways.** Item 7 of that amendment refused it because no
   writer of a C11 completion held its count to its bound: the writer of a record that holds one now refuses a count
   past the buffer, as it does for a byte string. A parameter is given as a list is, by the name of the variable that
   holds it, since C11 makes the struct that holds one in no expression: Rust lends an `Option` of the seam's type made
   from the variable's bytes, C11 fills the struct the seam takes where the machine holds the call's arguments and
   passes its address, and a C++ machine crosses the entry as whether it is present, its bytes and their count, and
   takes one back so. An enumeration that may be absent, and a text that may be absent given as a parameter, stay
   refused in words of their own.
4. **`optional<record>` is not a type a seam takes** (docs/SCE_SEAMS.md section 2.2): a record that may be absent
   is written as a record whose fields may be. The model explores each such field over `Absent` and `Present` of
   its domain.

**Progress (2026-12-21).** Items 1 to 4 are in the generator. The fixtures are `ledger.scxml` and `entry.scxml` in
`sce-build/tests/fixtures/formal_seam_call`; the tests are
`a_call_that_takes_a_byte_string_that_may_be_absent_and_a_list_is_modelled` and
`a_call_that_answers_a_record_of_values_that_may_be_absent_is_modelled` in `sce-build/src/formal/document_model.rs`;
the carriage is held by `a_call_carries_a_byte_string_that_may_be_absent_both_ways` and
`every_lane_hands_a_byte_string_that_may_be_absent_over_and_takes_one_back` in
`sce-build/tests/a_statechart_calls_a_seam.rs` and the entries by
`an_entry_carries_a_value_that_may_be_absent_as_a_flag_and_a_value`. The statechart `gauge.scxml` and the seam
`meter.scxml` in `backends/rust/seam-conformance/documents` carry one both ways, compiled and run by each lane that
calls a seam: `a_statechart_carries_a_byte_string_that_may_be_absent_to_a_seam_body` (sce-rust-tests),
`c11_integration_a_statechart_calls_a_seam` and `AStatechartCallsASeamTest`. No committed model of a chart that calls
`identity` is in the tree yet.

## Open questions

- **More claims.** Groups and roles are the commonest next ask. They are a list, which a record an operation answers
  does not hold (ADR 0170, "Amended in order step 5", item 1), and what a group means is a document's rule over a
  provider-specific claim; a later record decides both together.
- **Sign-out.** Neither RP-initiated logout nor back-channel logout is here: a session's end is the document's, and
  telling the provider is another operation of this seam when a consumer asks for it.
- **Refresh.** No refresh token crosses the seam and none is used: the seam answers who signed in, once. A consumer
  that must learn that a person was disabled at the provider needs a re-authentication policy or a provisioning feed,
  which are not this seam.

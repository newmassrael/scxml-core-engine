// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Message signatures of the Mesh binding over HTTP (SCE_MESH.md section
// 22.9, docs/adr/0109 D9): HTTP Message Signatures (RFC 9421) with Ed25519,
// over a body bound by its digest (RFC 9530), on the C++ client's side. The
// Rust host core's server and client make and check the same bytes
// (backends/rust/mesh/src/https/signature.rs).
//
// Two signatures, each under the label `sce`, with `alg="ed25519"` and
// `tag="sce-mesh-1"`, whose components are the rows of one table (kTable,
// the Rust host core's TABLE row for row; docs/adr/0113 D4, docs/adr/0181 D7)
// that the message carries:
//   * An answer that changes what the client holds (a 200, the 412 that
//     fences an instance, and the 401 that refuses a request for its
//     freshness and gives the present value), signed by the server and
//     verified here against the trust set the binding names (`verify:`), the
//     key chosen by `keyid`: `@status`, `content-digest`, and each of
//     `sce-mesh-epoch`, `sce-mesh-first`, `sce-mesh-fresh` and `etag` the
//     answer carries; and of the request it answers (`;req`) `@method`,
//     `@target-uri`, `content-digest` when that request carried one (the
//     body it answers, docs/adr/0152 D3), `sce-mesh-ack`, `sce-mesh-nonce`
//     (16 random bytes the client draws for each exchange) and `if-match`
//     when that request carried one.
//   * A request of the `key` authenticator, signed here by the key the host
//     generated once: `@method`, `@target-uri`, `content-digest`,
//     `sce-mesh-ack`, `sce-mesh-epoch` and `sce-mesh-fresh` when the
//     request carries them, `sce-mesh-hold-ms`, `sce-mesh-nonce`, and
//     `if-match`, `sce-mesh-mark` and `sce-mesh-joining` when it carries
//     them, with `created`; `keyid` the key's COSE key thumbprint (RFC 9679)
//     in base64url, the key itself offered in `Sce-Mesh-Key`.
//
// What a signature covers is fixed by the table and by what the message
// carries, never read from the message: a field added to or taken from a
// signed message is refused either way. The primitives (Ed25519, SHA-256,
// random bytes) are the host's, through host/CoseCrypto.h, which links no
// library: the host hands its implementation (host/SodiumCoseCrypto.h) to the
// client.

#ifndef SCE_CPP_MESH_TRANSPORTS_HTTPS_SIGNATURE_H
#define SCE_CPP_MESH_TRANSPORTS_HTTPS_SIGNATURE_H

#include "host/CoseCrypto.h"
#include "mesh/transports/HttpsTransport.h"

#include <cstddef>
#include <cstdint>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace SCE::Mesh::Https::Signatures {

/// The field that names what a signature covers and how (RFC 9421 section 4.1).
inline constexpr const char *kSignatureInputHeader = "Signature-Input";
/// The field that carries a signature (RFC 9421 section 4.2).
inline constexpr const char *kSignatureHeader = "Signature";
/// The digest of a message's content (RFC 9530 section 2).
inline constexpr const char *kContentDigestHeader = "Content-Digest";
/// The request header of the client's nonce, base64url without padding.
inline constexpr const char *kNonceHeader = "Sce-Mesh-Nonce";
/// The request header that offers the client's public key: the COSE_Key its
/// thumbprint digests, base64url without padding.
inline constexpr const char *kKeyHeader = "Sce-Mesh-Key";
/// The label both signatures are kept under.
inline constexpr const char *kLabel = "sce";
/// The algorithm of RFC 9421 section 3.3.6.
inline constexpr const char *kAlgorithm = "ed25519";
/// The application tag of RFC 9421 section 2.3.
inline constexpr const char *kTag = "sce-mesh-1";
/// The random bytes of a nonce.
inline constexpr std::size_t kNonceBytes = 16;

using Bytes = std::vector<std::uint8_t>;

// ── Structured field values (RFC 8941), as far as the profile reads and writes them ──

/// A bare item (RFC 8941 section 3.3). A decimal is not one the profile reads.
struct BareItem {
    enum class Kind { Integer, String, Token, ByteSequence, Boolean };
    Kind kind = Kind::Boolean;
    std::int64_t integer = 0;
    /// A string's or a token's text.
    std::string text;
    Bytes bytes;
    bool boolean = true;

    static BareItem ofInteger(std::int64_t value);
    static BareItem ofString(std::string value);
    static BareItem ofBytes(Bytes value);

    bool operator==(const BareItem &other) const;

    bool operator!=(const BareItem &other) const {
        return !(*this == other);
    }
};

/// The parameters of an item or an inner list, in order.
using Parameters = std::vector<std::pair<std::string, BareItem>>;

/// An item and its parameters.
struct Item {
    BareItem bare;
    Parameters parameters;

    bool operator==(const Item &other) const {
        return bare == other.bare && parameters == other.parameters;
    }
};

/// A member of a dictionary: an item, or an inner list with parameters of its own.
struct Member {
    bool innerList = false;
    /// The item, when the member is not an inner list.
    Item item;
    /// The inner list's items and parameters, when it is one.
    std::vector<Item> items;
    Parameters parameters;
};

/// A dictionary's members, in order.
using Dictionary = std::vector<std::pair<std::string, Member>>;

/// The members of a dictionary field (RFC 8941 section 4.2.2); empty for a
/// text that is not one.
std::optional<Dictionary> parseDictionary(std::string_view text);

/// The serialization of an inner list (RFC 8941 section 4.1.1.1): what the
/// `@signature-params` line of a signature base holds.
std::string serializeInnerList(const std::vector<Item> &items, const Parameters &parameters);

// ── The signature base (RFC 9421 section 2.5) ──

/// A component a signature covers: a derived component (`@method`) or a field
/// by its name in lower case, and whether it is read from the request a
/// response answers (`;req`).
struct Component {
    std::string name;
    bool req = false;
};

/// Its component identifier, as a signature's inner list names it.
Item identifier(const Component &component);

/// The signature base of RFC 9421 section 2.5: a line of each covered
/// component and its value, then the `@signature-params` line.
std::string signatureBase(const std::vector<std::pair<Component, std::string>> &covered,
                          const std::string &signatureParams);

// ── What the profile reads and writes ──

/// Base64 (RFC 4648 section 4) with padding: a byte sequence's text.
std::string base64(const Bytes &bytes);
/// The bytes of base64 text, with or without its padding; empty for text that
/// is not base64.
std::optional<Bytes> fromBase64(std::string_view text);

/// The value of the field `name` among `headers`, compared without regard to
/// case: every line of it, each trimmed, joined by ", " (RFC 9421 section
/// 2.1). Empty when there is none.
std::optional<std::string> fieldValue(const std::vector<HttpsHeader> &headers, std::string_view name);

/// A target URI as both ends of the binding read it for `@target-uri`: the
/// scheme and host in lower case, the scheme's own port left out, an empty
/// path written `/`. Empty for a text that is no absolute http or https URI.
std::optional<std::string> normalizeTargetUri(std::string_view url);

/// The Content-Digest of a body (RFC 9530): its SHA-256 as the member
/// `sha-256`. Empty when the host's crypto computed none.
std::optional<std::string> contentDigest(StandardHost::CoseCrypto &crypto, const Bytes &body);

/// Whether `field`, a Content-Digest value, holds the SHA-256 of `body`.
bool digestMatches(StandardHost::CoseCrypto &crypto, std::string_view field, const Bytes &body);

// ── The one table of what is signed (SCE_MESH.md section 22.9; docs/adr/0113, D4) ──

/// A field of the binding that a party acts on: each is a row of kTable, from
/// which the signer and the verifier both build what a signature covers.
enum class Field {
    /// `@method`, a derived component.
    Method,
    /// `@target-uri`, a derived component.
    TargetUri,
    /// `@status`, a derived component of a response.
    Status,
    /// Content-Digest: the body.
    ContentDigest,
    /// Sce-Mesh-Ack: what the client acknowledged of its mailbox.
    Ack,
    /// Sce-Mesh-Epoch: the incarnation of the mailbox an acknowledgement or a
    /// response counts in.
    Epoch,
    /// Sce-Mesh-First: the number of a response's first envelope.
    First,
    /// Sce-Mesh-Fresh: the value of the freshness step a request signs and an
    /// answer gives (docs/adr/0117, D4).
    Fresh,
    /// ETag: the incarnation a join was offered (docs/adr/0113, D4).
    ETag,
    /// Sce-Mesh-Hold-Ms: how long a request asks to be held.
    Hold,
    /// Sce-Mesh-Nonce: what ties a response to the one request it answers.
    Nonce,
    /// If-Match: the incarnation an exchange is made under (docs/adr/0113, D4).
    IfMatch,
    /// Sce-Mesh-Mark: an instance's low-water mark (docs/adr/0113, D5).
    Mark,
    /// Sce-Mesh-Joining: a join that says a proof of a person follows
    /// (docs/adr/0116, D2).
    Joining,
    /// Sce-Mesh-Partial: that a request may be taken in part (docs/adr/0248,
    /// D5).
    Partial,
    /// Sce-Mesh-Untaken: what of the request it answers was not taken in
    /// (docs/adr/0248, D5).
    Untaken,
};

/// Its component name (RFC 9421 section 2): the derived component's, or the
/// field's name in lower case.
const char *componentName(Field field);

/// The header that carries it, as the binding spells it; null for a derived
/// component.
const char *headerName(Field field);

/// Which message's signature covers a row of kTable.
enum class Signer {
    /// A request's, under the `key` authenticator.
    Request,
    /// A response's, under `sign:`.
    Response,
};

/// When a row of kTable is covered.
enum class When {
    /// By every signature of its signer.
    Always,
    /// When the message (for a row read from the request a response answers,
    /// that request) carries it.
    Carried,
};

/// One row of kTable: the signature that covers the field, the field, whether
/// it is read from the request a response answers (`;req`), and when it is
/// covered.
struct Row {
    Signer signer;
    Field field;
    bool ofRequest;
    When when;
};

/// Every field the binding defines and a party acts on, in the order each
/// signature covers them: the rows of the Rust host core's TABLE
/// (backends/rust/mesh/src/https/signature.rs), in its order. A request is
/// signed over its method, target, body, acknowledgement, numbering, the value
/// of the freshness step it carries, its hold and nonce, the incarnation it is
/// made under with its low-water mark, or the proof it says follows, and
/// whether it may be taken in part; an answer over its status, its body, what
/// it numbers, gives, offers or did not take in, and the request it answers,
/// the body and the incarnation that request named included.
inline constexpr Row kTable[] = {
    {Signer::Response, Field::Status, false, When::Always},
    {Signer::Response, Field::ContentDigest, false, When::Always},
    {Signer::Response, Field::Epoch, false, When::Carried},
    {Signer::Response, Field::First, false, When::Carried},
    {Signer::Response, Field::Fresh, false, When::Carried},
    {Signer::Response, Field::ETag, false, When::Carried},
    {Signer::Response, Field::Untaken, false, When::Carried},
    {Signer::Response, Field::Method, true, When::Always},
    {Signer::Response, Field::TargetUri, true, When::Always},
    {Signer::Response, Field::ContentDigest, true, When::Carried},
    {Signer::Response, Field::Ack, true, When::Always},
    {Signer::Response, Field::Nonce, true, When::Always},
    {Signer::Response, Field::IfMatch, true, When::Carried},
    {Signer::Request, Field::Method, false, When::Always},
    {Signer::Request, Field::TargetUri, false, When::Always},
    {Signer::Request, Field::ContentDigest, false, When::Always},
    {Signer::Request, Field::Ack, false, When::Always},
    {Signer::Request, Field::Epoch, false, When::Carried},
    {Signer::Request, Field::Fresh, false, When::Carried},
    {Signer::Request, Field::Hold, false, When::Always},
    {Signer::Request, Field::Nonce, false, When::Always},
    {Signer::Request, Field::IfMatch, false, When::Carried},
    {Signer::Request, Field::Mark, false, When::Carried},
    {Signer::Request, Field::Joining, false, When::Carried},
    {Signer::Request, Field::Partial, false, When::Carried},
};

/// The statuses an answer is signed with: those that change what the client
/// holds (docs/adr/0113, D4). Any other is to a client that verifies no more
/// than an exchange that failed at the transport.
inline constexpr std::uint16_t kSignedStatuses[] = {200, 401, 412};

/// The parts of the request a response answers that its signature covers.
struct Answered {
    /// The request's target URI, normalized.
    std::string targetUri;
    /// The request's Sce-Mesh-Ack.
    std::string ack;
    /// The request's Sce-Mesh-Nonce.
    std::string nonce;
    /// The request's If-Match, the incarnation of an instance's membership it
    /// was made under (docs/adr/0113, D4), when it carried one.
    std::optional<std::string> ifMatch;
    /// The request's Content-Digest (RFC 9530), when it carried one: a request
    /// signed under the `key` authenticator always does, and the response
    /// covers it (`content-digest;req`, docs/adr/0152 D3).
    std::optional<std::string> contentDigest;
};

/// A signer of a trust set: its id and its Ed25519 public key.
struct TrustedKey {
    std::string id;
    Bytes publicKey;
};

/// Why a signed message was not taken.
enum class Refusal {
    /// It was taken.
    None,
    /// No Content-Digest, or one that is not the body's.
    Digest,
    /// No signature under the profile's label, or fields RFC 8941 does not read.
    Unsigned,
    /// A signature that covers another list, names other parameters, or covers
    /// a field the message lacks.
    Profile,
    /// A keyid of no key of the trust set.
    UnknownKey,
    /// The signature does not verify.
    Signature,
};

/// The words a refusal is told with.
const char *refusalText(Refusal refusal);

/// Whether a response of `status` with `headers` and `body` is an answer of a
/// signed status (kSignedStatuses) other than 401 that a key of `trusted`
/// signed as the profile signs one, answering `answered`; the signer is chosen
/// by `keyid` alone. A 401 is signed only as a refusal, which verifyRefusal
/// reads.
Refusal verifyResponse(StandardHost::CoseCrypto &crypto, const std::vector<TrustedKey> &trusted, std::uint16_t status,
                       const std::vector<HttpsHeader> &headers, const Bytes &body, const Answered &answered);

/// Whether a response of `status` with `headers` and `body` is a 401 that
/// refuses a request for its freshness and gives the present value in
/// Sce-Mesh-Fresh (docs/adr/0117, D4), and that a key of `trusted` signed as
/// the profile signs one, answering `answered`. A 401 of no value is no
/// refusal of the profile.
Refusal verifyRefusal(StandardHost::CoseCrypto &crypto, const std::vector<TrustedKey> &trusted, std::uint16_t status,
                      const std::vector<HttpsHeader> &headers, const Bytes &body, const Answered &answered);

/// What a client signs its requests with under the `key` authenticator: the
/// seed of the Ed25519 key its host generated once, and the id and the offer
/// derived from its public key. The seed is wiped when the signer goes.
class RequestSigner {
public:
    /// The signer of `seed`, through `crypto`, which outlives it; empty when
    /// the seed is not 32 bytes or the crypto derived no public key.
    static std::optional<RequestSigner> make(StandardHost::CoseCrypto &crypto, Bytes seed);

    RequestSigner(const RequestSigner &) = delete;
    RequestSigner &operator=(const RequestSigner &) = delete;
    RequestSigner(RequestSigner &&other) noexcept;
    RequestSigner &operator=(RequestSigner &&other) noexcept;
    ~RequestSigner();

    /// The keyid its signatures name: the base64url of its key's thumbprint.
    const std::string &keyId() const noexcept {
        return keyId_;
    }

    /// The public key.
    const Bytes &publicKey() const noexcept {
        return publicKey_;
    }

    /// The fields that sign a POST to `targetUri` (normalized) whose other
    /// fields are `headers`, made at `created` (seconds since the Unix epoch):
    /// Sce-Mesh-Key, Signature-Input and Signature. `headers` holds
    /// Content-Digest, Sce-Mesh-Ack, Sce-Mesh-Hold-Ms, Sce-Mesh-Nonce and
    /// whichever other field of kTable the request carries, each of which the
    /// signature covers. Empty when one of the first four is missing or the
    /// crypto signed nothing.
    std::optional<std::vector<HttpsHeader>> sign(const std::string &targetUri, const std::vector<HttpsHeader> &headers,
                                                 std::int64_t created) const;

private:
    RequestSigner(StandardHost::CoseCrypto &crypto, Bytes seed, Bytes publicKey, std::string keyId, std::string offer);

    StandardHost::CoseCrypto *crypto_;
    Bytes seed_;
    Bytes publicKey_;
    std::string keyId_;
    std::string offer_;
};

}  // namespace SCE::Mesh::Https::Signatures

#endif  // SCE_CPP_MESH_TRANSPORTS_HTTPS_SIGNATURE_H

#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""The cases of tests/mesh/https_signature_cross_language.json, computed apart from both
implementations they hold to one profile (SCE_MESH.md section 22.9; docs/adr/0181, D7).

The C++ client (sce/src/mesh/HttpsSignature.cpp) and the Rust host core
(backends/rust/mesh/src/https/signature.rs) each build what a signature covers from a table
of rows. This program builds nothing from a table: each case below names the components its
signature covers, in order, as the profile says for the fields that case carries, and the
signature base, the parameters and the Ed25519 signature are made here, with libsodium's
Ed25519 through PyNaCl. A row either implementation adds, drops or moves therefore parts it
from these bytes.

Prints the vector on standard output; with --check, compares it with the committed file and
exits 1 when they differ:

    python3 tests/mesh/https_signature_cross_language.py --check

Needs PyNaCl (nacl.signing). Nothing else outside the standard library.
"""

import argparse
import base64
import hashlib
import json
import pathlib
import sys

from nacl.signing import SigningKey

HERE = pathlib.Path(__file__).resolve().parent
VECTOR = HERE / "https_signature_cross_language.json"

LABEL = "sce"
ALGORITHM = "ed25519"
TAG = "sce-mesh-1"

# The client's key, the seed of the case the vector first held, and the server's.
CLIENT_SEED = bytes(range(0x00, 0x20))
SERVER_SEED = bytes(range(0x20, 0x40))
SERVER_KEY_ID = "server-2026"

EPOCH = "0123456789abcdef0123456789abcdef"
FRESH = "28333333.AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8"
INCARNATION = '"7"'
CLOSED_URL = "https://Cal.Example:9443/api/sce-mesh/1/phone"
CLOSED_TARGET = "https://cal.example:9443/api/sce-mesh/1/phone"
INSTANCE_URL = "https://Cal.Example:9443/api/sce-mesh/1/phone/a1"
INSTANCE_TARGET = "https://cal.example:9443/api/sce-mesh/1/phone/a1"
CLOSED_NONCE = "AAECAwQFBgcICQoLDA0ODw"
JOIN_NONCE = "EBESExQVFhcYGRobHB0eHw"
UNDER_NONCE = "ICEiIyQlJicoKSorLC0uLw"
BEARER_NONCE = "MDEyMzQ1Njc4OTo7PD0-Pw"


def b64url(data):
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode("ascii")


def content_digest(body):
    return "sha-256=:" + base64.b64encode(hashlib.sha256(body).digest()).decode("ascii") + ":"


def sf_string(text):
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"') + '"'


def identifier(name, req):
    return sf_string(name) + (";req" if req else "")


def signature_params(components, parameters):
    items = " ".join(identifier(name, req) for name, req, _ in components)
    params = "".join(
        ";" + key + "=" + (str(value) if isinstance(value, int) else sf_string(value))
        for key, value in parameters
    )
    return "(" + items + ")" + params


def signature_base(components, params):
    lines = [identifier(name, req) + ": " + value for name, req, value in components]
    lines.append('"@signature-params": ' + params)
    return "\n".join(lines)


def signed_fields(seed, components, parameters):
    params = signature_params(components, parameters)
    signature = SigningKey(seed).sign(signature_base(components, params).encode("utf-8")).signature
    return [
        ["Signature-Input", LABEL + "=" + params],
        ["Signature", LABEL + "=:" + base64.b64encode(signature).decode("ascii") + ":"],
    ]


def cose_key(public_key):
    # The COSE_Key of the members an OKP key requires, {1: 1, -1: 6, -2: x}: RFC 9679's
    # thumbprint input, which is also the key the request offers.
    return bytes([0xA3, 0x01, 0x01, 0x20, 0x06, 0x21, 0x58, 0x20]) + public_key


def field(headers, name):
    values = [value.strip(" \t") for key, value in headers if key.lower() == name.lower()]
    return ", ".join(values) if values else None


def request_case(name, about, url, target, body, created, headers, covered):
    public_key = bytes(SigningKey(CLIENT_SEED).verify_key)
    offer = cose_key(public_key)
    key_id = b64url(hashlib.sha256(offer).digest())
    components = []
    for component in covered:
        if component == "@method":
            value = "POST"
        elif component == "@target-uri":
            value = target
        else:
            value = field(headers, component)
            assert value is not None, (name, component)
        components.append((component, False, value))
    parameters = [("created", created), ("keyid", key_id), ("alg", ALGORITHM), ("tag", TAG)]
    return {
        "name": name,
        "kind": "request",
        "about": about,
        "seed": CLIENT_SEED.hex(),
        "public_key": public_key.hex(),
        "url": url,
        "target_uri": target,
        "body": body.hex(),
        "created": created,
        "headers": headers,
        "signed": [["Sce-Mesh-Key", b64url(offer)]] + signed_fields(CLIENT_SEED, components, parameters),
    }


def response_case(name, about, status, body, headers, answered, covered):
    public_key = bytes(SigningKey(SERVER_SEED).verify_key)
    of_request = {
        "@method": "POST",
        "@target-uri": answered["target_uri"],
        "content-digest": answered.get("content_digest"),
        "sce-mesh-ack": answered["ack"],
        "sce-mesh-nonce": answered["nonce"],
        "if-match": answered.get("if_match"),
    }
    components = []
    for component, req in covered:
        if req:
            value = of_request[component]
        elif component == "@status":
            value = str(status)
        else:
            value = field(headers, component)
        assert value is not None, (name, component)
        components.append((component, req, value))
    parameters = [("keyid", SERVER_KEY_ID), ("alg", ALGORITHM), ("tag", TAG)]
    return {
        "name": name,
        "kind": "response",
        "about": about,
        "seed": SERVER_SEED.hex(),
        "public_key": public_key.hex(),
        "key_id": SERVER_KEY_ID,
        "status": status,
        "body": body.hex(),
        "headers": headers,
        "answered": answered,
        "signed": signed_fields(SERVER_SEED, components, parameters),
    }


def cases():
    closed_body = bytes([0xA1, 0x01, 0x02])
    mailbox_body = bytes([0xA1, 0x02, 0x03])
    empty = b""
    # A request signed under `key` carries its body's digest, which the response covers
    # (`content-digest;req`, docs/adr/0152, D3); one a client that verifies under a bearer token
    # makes is not signed and carries none, and the response covers none.
    closed_answered = {
        "target_uri": CLOSED_TARGET,
        "ack": "3",
        "nonce": CLOSED_NONCE,
        "content_digest": content_digest(closed_body),
    }
    bearer_answered = {
        "target_uri": CLOSED_TARGET,
        "ack": "3",
        "nonce": BEARER_NONCE,
    }
    join_answered = {
        "target_uri": INSTANCE_TARGET,
        "ack": "0",
        "nonce": JOIN_NONCE,
        "content_digest": content_digest(empty),
    }
    under_answered = {
        "target_uri": INSTANCE_TARGET,
        "ack": "3",
        "nonce": UNDER_NONCE,
        "content_digest": content_digest(closed_body),
        "if_match": INCARNATION,
    }
    under_headers = [
        ["Content-Digest", content_digest(closed_body)],
        ["Sce-Mesh-Ack", "3"],
        ["Sce-Mesh-Epoch", EPOCH],
        ["Sce-Mesh-Hold-Ms", "0"],
        ["Sce-Mesh-Nonce", UNDER_NONCE],
        ["If-Match", INCARNATION],
        ["Sce-Mesh-Mark", "2"],
    ]
    return [
        request_case(
            "closed",
            "A closed client's request: the case this vector held before instances, byte for byte.",
            CLOSED_URL,
            CLOSED_TARGET,
            closed_body,
            1763600000,
            [
                ["Content-Digest", content_digest(closed_body)],
                ["Sce-Mesh-Ack", "3"],
                ["Sce-Mesh-Epoch", EPOCH],
                ["Sce-Mesh-Hold-Ms", "0"],
                ["Sce-Mesh-Nonce", CLOSED_NONCE],
            ],
            ["@method", "@target-uri", "content-digest", "sce-mesh-ack", "sce-mesh-epoch",
             "sce-mesh-hold-ms", "sce-mesh-nonce"],
        ),
        request_case(
            "join",
            "An instance's join: no incarnation, no mailbox yet, and a proof of a person to follow.",
            INSTANCE_URL,
            INSTANCE_TARGET,
            empty,
            1763600010,
            [
                ["Content-Digest", content_digest(empty)],
                ["Sce-Mesh-Ack", "0"],
                ["Sce-Mesh-Hold-Ms", "0"],
                ["Sce-Mesh-Nonce", JOIN_NONCE],
                ["Sce-Mesh-Joining", "proof"],
            ],
            ["@method", "@target-uri", "content-digest", "sce-mesh-ack", "sce-mesh-hold-ms",
             "sce-mesh-nonce", "sce-mesh-joining"],
        ),
        request_case(
            "under",
            "An instance's request under the incarnation it was offered, with its low-water mark.",
            INSTANCE_URL,
            INSTANCE_TARGET,
            closed_body,
            1763600020,
            under_headers,
            ["@method", "@target-uri", "content-digest", "sce-mesh-ack", "sce-mesh-epoch",
             "sce-mesh-hold-ms", "sce-mesh-nonce", "if-match", "sce-mesh-mark"],
        ),
        request_case(
            "under_fresh",
            "The same request signing the value of the freshness step its server gave.",
            INSTANCE_URL,
            INSTANCE_TARGET,
            closed_body,
            1763600030,
            under_headers + [["Sce-Mesh-Fresh", FRESH]],
            ["@method", "@target-uri", "content-digest", "sce-mesh-ack", "sce-mesh-epoch",
             "sce-mesh-fresh", "sce-mesh-hold-ms", "sce-mesh-nonce", "if-match", "sce-mesh-mark"],
        ),
        request_case(
            "under_partial",
            "The same request saying that its server may take it in part.",
            INSTANCE_URL,
            INSTANCE_TARGET,
            closed_body,
            1763600040,
            under_headers + [["Sce-Mesh-Partial", "1"]],
            ["@method", "@target-uri", "content-digest", "sce-mesh-ack", "sce-mesh-epoch",
             "sce-mesh-hold-ms", "sce-mesh-nonce", "if-match", "sce-mesh-mark", "sce-mesh-partial"],
        ),
        response_case(
            "mailbox",
            "A 200 that carries a closed client's mailbox, numbered from its first envelope.",
            200,
            mailbox_body,
            [
                ["Content-Digest", content_digest(mailbox_body)],
                ["Sce-Mesh-Epoch", EPOCH],
                ["Sce-Mesh-First", "4"],
            ],
            closed_answered,
            [("@status", False), ("content-digest", False), ("sce-mesh-epoch", False),
             ("sce-mesh-first", False), ("@method", True), ("@target-uri", True),
             ("content-digest", True),
             ("sce-mesh-ack", True), ("sce-mesh-nonce", True)],
        ),
        response_case(
            "unsigned",
            "A 200 to a client that verifies under a bearer token: its request carries no digest.",
            200,
            empty,
            [["Content-Digest", content_digest(empty)], ["Sce-Mesh-Epoch", EPOCH]],
            bearer_answered,
            [("@status", False), ("content-digest", False), ("sce-mesh-epoch", False),
             ("@method", True), ("@target-uri", True), ("sce-mesh-ack", True),
             ("sce-mesh-nonce", True)],
        ),
        response_case(
            "offer",
            "The 200 that answers a join and offers an incarnation in its ETag.",
            200,
            empty,
            [["Content-Digest", content_digest(empty)], ["ETag", INCARNATION]],
            join_answered,
            [("@status", False), ("content-digest", False), ("etag", False), ("@method", True),
             ("@target-uri", True), ("content-digest", True), ("sce-mesh-ack", True),
             ("sce-mesh-nonce", True)],
        ),
        response_case(
            "taken",
            "A 200 to a request under an incarnation, with an empty mailbox and the present value.",
            200,
            empty,
            [
                ["Content-Digest", content_digest(empty)],
                ["Sce-Mesh-Epoch", EPOCH],
                ["Sce-Mesh-Fresh", FRESH],
            ],
            under_answered,
            [("@status", False), ("content-digest", False), ("sce-mesh-epoch", False),
             ("sce-mesh-fresh", False), ("@method", True), ("@target-uri", True),
             ("content-digest", True),
             ("sce-mesh-ack", True), ("sce-mesh-nonce", True), ("if-match", True)],
        ),
        response_case(
            "taken_in_part",
            "A 200 that names which envelopes of the request it does not acknowledge.",
            200,
            empty,
            [
                ["Content-Digest", content_digest(empty)],
                ["Sce-Mesh-Epoch", EPOCH],
                ["Sce-Mesh-Untaken", "0-2,5;after=1000"],
            ],
            under_answered,
            [("@status", False), ("content-digest", False), ("sce-mesh-epoch", False),
             ("sce-mesh-untaken", False), ("@method", True), ("@target-uri", True),
             ("content-digest", True),
             ("sce-mesh-ack", True), ("sce-mesh-nonce", True), ("if-match", True)],
        ),
        response_case(
            "fence",
            "The 412 that fences a request made under an incarnation the server no longer holds.",
            412,
            empty,
            [["Content-Digest", content_digest(empty)]],
            under_answered,
            [("@status", False), ("content-digest", False), ("@method", True), ("@target-uri", True),
             ("content-digest", True),
             ("sce-mesh-ack", True), ("sce-mesh-nonce", True), ("if-match", True)],
        ),
        response_case(
            "refusal",
            "The 401 that refuses a request for its freshness and gives the present value.",
            401,
            empty,
            [["Content-Digest", content_digest(empty)], ["Sce-Mesh-Fresh", FRESH]],
            under_answered,
            [("@status", False), ("content-digest", False), ("sce-mesh-fresh", False),
             ("@method", True), ("@target-uri", True), ("content-digest", True), ("sce-mesh-ack", True),
             ("sce-mesh-nonce", True), ("if-match", True)],
        ),
    ]


ABOUT = [
    "Requests and responses of the Mesh https binding signed as SCE_MESH.md section 22.9 says",
    "(docs/adr/0109, D9; docs/adr/0113, D4; docs/adr/0117, D4), which the C++ client and the Rust",
    "host core agree on byte for byte, one case for each shape of what a signature covers",
    "(docs/adr/0181, D7). The values were computed apart from both, with libsodium's Ed25519",
    "through PyNaCl, by tests/mesh/https_signature_cross_language.py, which names each case's",
    "components itself rather than reading either table.",
    "",
    "Every hexadecimal value is the bytes it spells. A request case: `seed` is the Ed25519 seed",
    "the client's host generated and `public_key` its public key; the client posts `body` to `url`,",
    "whose target URI as a signature covers it is `target_uri`, with the fields `headers`, at",
    "`created` (seconds since the Unix epoch). Signing it adds exactly the fields `signed`, in that",
    "order: the key it offers (the COSE_Key of RFC 9679's thumbprint input, base64url), the",
    "Signature-Input whose keyid is that key's thumbprint, and the Signature.",
    "",
    "A response case: `seed` is the server's signing key, known to clients as `key_id`; the",
    "server answers `status` with `body` and the fields `headers` to the request `answered`",
    "sums up (its normalized target URI, its acknowledgement, its nonce, the digest of its body when",
    "it carried one, as a request signed under `key` does, and, when it named one, the incarnation",
    "in its If-Match), and signs it with exactly the fields `signed`.",
    "",
    "Each lane signs every request case into `signed` and verifies it; the Rust host core signs",
    "every response case into `signed`, and each lane verifies it under `key_id` and refuses it",
    "with a covered field changed.",
]


def vector():
    return {"about": ABOUT, "cases": cases()}


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="compare with the committed vector")
    args = parser.parse_args()
    text = json.dumps(vector(), indent=2) + "\n"
    if args.check:
        committed = VECTOR.read_text(encoding="utf-8")
        if committed != text:
            print(f"{VECTOR} is not what this program computes", file=sys.stderr)
            return 1
        return 0
    sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())

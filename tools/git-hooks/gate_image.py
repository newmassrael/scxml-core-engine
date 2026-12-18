#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# The image a gate runs in: its address, the provenance its one builder
# writes for it, and the check a reader of it makes before running anything
# in it (docs/adr/0215).
#
# ── An image is named by its inputs ────────────────────────────────
#
# A gate names the Containerfile of its image (`container` in its entry). The
# directory that holds the file is the image's build context, the only files
# a build of it reads from the tree, and its name is the image's family
# (`host`, `swift`, `interface-standard`). The context's digest is one line per
# file, in byte order of the path, holding the SHA-256 of the file's content,
# whether any of its execute bits is set and its path, and the SHA-256 of
# those lines; a link is not read, and only the execute bits of a mode are,
# since a checkout's other bits follow the umask of whoever made it.
#
# The image's address is that digest, in the family's repository:
#
#   ghcr.io/newmassrael/sce-gate-<family>:in-<the context's digest>
#
# So the tree names the image it runs in, and nothing beside the tree does:
# there is no lock to keep, and an edit of a context is a new address. The
# context's glob is in the key of every unit of a gate in the image
# (`image_context` in trigger_globs.py), so a new address is a new key.
#
# ── One builder writes an address, once ────────────────────────────
#
# An image is published by one workflow, .github/workflows/gate-images.yml, on
# main, for a commit that main or a landing queue item reaches. A push to main
# that changes a build context starts it, and it builds each image of the
# pushed commit that the registry holds nothing at (`missing`); a run by hand
# builds the images of one commit it is given. It builds the context with
# scripts/build_gate_image.sh, the one recipe of every build of an image, on a
# pinned BuildKit (`BUILDKIT_IMAGE`), the epoch its context declares as
# SOURCE_DATE_EPOCH (`epoch`, below) and the layers' times rewritten to it,
# pushes the image by
# its digest alone, signs it without a key (Sigstore, the workflow's GitHub
# identity), attests its provenance, a SLSA v1 statement (`predicate`) whose
# dependencies name the commit and the context by its digest, and only then
# writes the address, the tag, to name it. No other path pushes to an address.
#
# So an address the registry holds is a finished build, and the builder asks
# what it holds (`standing`) before it builds: an image that verifies is
# left as it is; an image this builder signed and did not attest, as a run
# that stopped between the two leaves one, is attested at the digest it has
# and not built again, since only its signature ties those bytes to this
# builder and a rebuild need not give them; an image this builder did not
# sign, or attested as built from other inputs, stops the builder, which
# neither signs what it did not build nor writes over an address.
#
# ── Every time in an image is its context's ────────────────────────
#
# A Containerfile declares, before its first `FROM`, the one
# `ARG SOURCE_DATE_EPOCH=<seconds>` every build of its context takes as
# SOURCE_DATE_EPOCH (`source_date_epoch`): the time the image's `created`
# and its history name, and the time `rewrite-timestamp` lowers every later
# time of a layer's files to. It is the time of the dated snapshot the
# context reads its packages from, and every stage declares it again, so it is
# in the key of every instruction the builder's cache holds. A commit's time is
# not an input: two commits of one context are one address, and must be one
# image (docs/adr/0215, the third amendment of 2026-12-18).
#
# ── A reader checks before it runs ─────────────────────────────────
#
# `verified` asks the registry what the address holds and takes its digest
# from the bytes it was sent, then has cosign verify the signature and the
# provenance of that digest, both by the builder's identity on main
# (`BUILDER_IDENTITY`, `BUILDER_ISSUER`), and reads the provenance: its subject
# is the digest and its dependencies name the context's digest the address
# was computed from. What it answers is the image by its digest, which is
# all a run may use; a tag is never run, since a tag can be moved after the
# check. Its status says who is at fault:
#
#   0  the image is the builder's, built from these inputs.
#   1  it is not: a signature or a provenance that does not hold is refused,
#      as a tree whose image cannot be trusted.
#   3  it could not be asked: the registry, the transparency log or cosign
#      could not be reached, or the registry would not show the address
#      (401, 403). Nothing was judged.
#   4  the registry holds nothing at the address: it answered the manifest
#      request with 404, so no image was published for these inputs yet.
#      Nothing was judged, and nothing stands in the way of a build of
#      them: the runner builds the image where it judges, from the tree's
#      own context, with the builder's recipe (`gate_image_build` in
#      scripts/gate), and runs the gate in that image, which is not signed
#      and is said to be so. The candidate's own code already runs in the
#      judgment, so an image built from the candidate's own context grants
#      it nothing more.
#
# A failure cosign reports in words this file does not know is 3, not 1:
# neither status runs the image, and only a refusal blames the tree.
#
# ── Questions ──────────────────────────────────────────────────────
#
#   gate_image.py address <containerfile>   the image's address
#   gate_image.py images                    one line per image the gates run
#                                           in: <family> <containerfile>
#                                           <address>
#   gate_image.py build-parameters          the builder's pins, as lines of
#                                           NAME=value
#   gate_image.py epoch <containerfile>     the SOURCE_DATE_EPOCH the file
#                                           declares
#   gate_image.py predicate <containerfile> <address> <commit> <builder-id>
#                           <invocation>
#                                           the provenance predicate the
#                                           builder attests, as JSON
#   gate_image.py verified <containerfile>  the check above; on 0, lines of
#                                           NAME=value: the image by its
#                                           digest and what its provenance
#                                           says it was built with
#   gate_image.py standing <containerfile> <address> <repository>@sha256:<digest>
#                                           what the builder finds at an
#                                           address it holds, as the line
#                                           standing=<verified, unattested
#                                           or refused>; 3 when it could not
#                                           be asked
#   gate_image.py platform-manifest <repository>@sha256:<digest>
#                                           the digest of the linux/amd64
#                                           image the index at that digest
#                                           lists
#   gate_image.py cosign                    where the cosign the tree pins is
#                                           installed
#   gate_image.py missing                   of the lines `images` prints, read
#                                           on stdin, those whose address the
#                                           registry holds nothing at; 3 when
#                                           it could not be asked
#
# A Containerfile is named by its repository path from the working
# directory, the checkout's root. Run with `python3 -I`: it imports the standard
# library alone, and reads the gate entries only for `images`.

from __future__ import annotations

import base64
import hashlib
import json
import os
import posixpath
import re
import subprocess
import sys
import time
import types
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent

# Where the gate images live: a registry every executor reads.
REGISTRY = "ghcr.io/newmassrael"

# What an address puts before the context's digest: what the tag is the
# digest of ("in" for inputs, as against the image's own digest).
ADDRESS_PREFIX = "in-"

# The repository the builder runs in, and the builder: the workflow, on main.
# A signature is taken only from a certificate that names both.
REPOSITORY_URL = "https://github.com/newmassrael/scxml-core-engine"
BUILDER_WORKFLOW = ".github/workflows/gate-images.yml"
BUILDER_IDENTITY = f"{REPOSITORY_URL}/{BUILDER_WORKFLOW}@refs/heads/main"
BUILDER_ISSUER = "https://token.actions.githubusercontent.com"

# The provenance the builder attests: SLSA v1, of this build type.
PROVENANCE_TYPE = "https://slsa.dev/provenance/v1"
PROVENANCE_COSIGN_TYPE = "slsaprovenance1"
BUILD_TYPE = f"{REPOSITORY_URL}/gate-image@v1"

# What the builder builds with, beside the context. BuildKit by the digest of
# its release (moby/buildkit v0.35.1, taken 2026-12-09), so a rebuild of the
# same context lays out the same bytes; the number of jobs a Containerfile's
# compiles may use is fixed, since a build argument a RUN reads is written into
# the image's history and so into its digest.
BUILDKIT_IMAGE = ("moby/buildkit:v0.35.1@sha256:"
                  "baf6138eb8c37644800c7c913fba051e840ebb9ba13eaf92d92ef9a1712d0b4c")
BUILDKIT_PINNED = re.compile(r"^moby/buildkit:v[0-9][0-9.]*@sha256:[0-9a-f]{64}$")
BUILD_JOBS = 4

# What lists the packages of a built image for its SBOM, a separate
# attestation that leaves the image's own bytes alone; pinned as BuildKit is
# (docker/buildkit-syft-scanner 1.13.0, taken 2026-12-09).
SBOM_GENERATOR = ("docker/buildkit-syft-scanner:1.13.0@sha256:"
                  "a190379321cf51fba8c284a1834555b55e7bf58d577d574db23370461defc430")
PLATFORM = ("linux", "amd64")

# The declaration of a Containerfile's SOURCE_DATE_EPOCH (`source_date_epoch`).
EPOCH_ARG = re.compile(r"^ARG\s+SOURCE_DATE_EPOCH=([0-9]+)$")
STAGE_START = re.compile(r"^FROM\s", re.IGNORECASE)

# The media types a registry may answer a manifest request with.
MANIFEST_TYPES = (
    "application/vnd.oci.image.index.v1+json",
    "application/vnd.oci.image.manifest.v1+json",
    "application/vnd.docker.distribution.manifest.list.v2+json",
    "application/vnd.docker.distribution.manifest.v2+json",
)
INDEX_TYPES = MANIFEST_TYPES[0], MANIFEST_TYPES[2]

DIGEST = re.compile(r"^[0-9a-f]{64}$")
COMMIT = re.compile(r"^[0-9a-f]{40}$")

# What cosign says when a signature or an attestation does not hold, as
# against when it could not ask. Only these make a refusal (status 1).
COSIGN_REFUSALS = (
    "no matching signatures",
    "no signatures found",
    "no matching attestations",
    "none of the attestations matched",
    "none of the expected identities matched",
    "expected identity not found",
    "invalid signature",
    "signature mismatch",
    "failed to verify signature",
)

# How often a registry or cosign is asked again when it could not answer.
TRIES = 3

# The cosign a check runs: the release scripts/install_cosign.sh pins, where
# that script installs it when it is given no COSIGN_ROOT. A cosign on PATH is
# not asked, since its release would be the machine's and not the tree's.
COSIGN_INSTALL = "scripts/install_cosign.sh"
COSIGN_PLACE = "~/.local/share/cosign/{version}/bin/cosign"
COSIGN_RELEASE = re.compile(r"^COSIGN_VERSION=([0-9][0-9.]*)$", re.MULTILINE)


class Absent(Exception):
    """The registry holds nothing at a reference, or shows nothing here.
    `status` is the HTTP status of the manifest request that said so (404:
    nothing there; 401, 403: nothing shown here), and `None` when the token
    request said so."""

    def __init__(self, message: str, status: int | None = None) -> None:
        super().__init__(message)
        self.status = status


class Unreachable(Exception):
    """The registry did not answer, after every try."""


def family(containerfile: str) -> str:
    """The family of the image `containerfile` builds: the name of the
    directory that holds it."""
    return posixpath.basename(posixpath.dirname(containerfile))


def repository(containerfile: str) -> str:
    """The registry's repository of the family's images."""
    return f"{REGISTRY}/sce-gate-{family(containerfile)}"


def context_name(containerfile: str) -> str:
    """The build context of `containerfile` as a repository path."""
    return posixpath.dirname(containerfile)


def context_files(context: Path) -> list[str]:
    """The files of `context` the digest reads, by path relative to it, in
    byte order: every regular file under it, a link to one excepted."""
    found: list[str] = []
    for directory, _subdirectories, names in os.walk(context):
        for name in names:
            path = Path(directory) / name
            if path.is_symlink() or not path.is_file():
                continue
            found.append(path.relative_to(context).as_posix())
    return sorted(found, key=os.fsencode)


def context_digest(context: Path) -> str:
    """The digest of the build context `context` (the header says what it
    reads). `ValueError` when it holds no file."""
    files = context_files(context)
    if not files:
        raise ValueError(f"the build context {context} holds no file")
    listing = []
    for relative in files:
        path = context / relative
        content = hashlib.sha256(path.read_bytes()).hexdigest()
        mode = "x" if path.stat().st_mode & 0o111 else "-"
        listing.append(f"{content} {mode} {relative}\n")
    return hashlib.sha256("".join(listing).encode("utf-8")).hexdigest()


def address(root: Path, containerfile: str) -> str:
    """The address of the image of `containerfile` in the tree at `root`."""
    digest = context_digest(root / context_name(containerfile))
    return f"{repository(containerfile)}:{ADDRESS_PREFIX}{digest}"


def input_digest(containerfile: str, image_address: str) -> str | None:
    """The context's digest `image_address` names, or `None` when it is not
    an address of the image of `containerfile`."""
    head = f"{repository(containerfile)}:{ADDRESS_PREFIX}"
    if not image_address.startswith(head):
        return None
    digest = image_address[len(head):]
    return digest if DIGEST.match(digest) else None


def _gate_table() -> types.ModuleType:
    """`gate_table.py` beside this file, loaded as the registry loads it: from
    its source, under the name it gives itself, and once."""
    if "gate_table" not in sys.modules:
        path = HERE / "gate_table.py"
        module = types.ModuleType("gate_table")
        module.__file__ = str(path)
        sys.modules["gate_table"] = module
        exec(compile(path.read_text(encoding="utf-8"), str(path), "exec"),
             module.__dict__)
    return sys.modules["gate_table"]


def images(table) -> list[tuple[str, str]]:
    """Every image a gate of `table` runs in, as (family, containerfile), in
    family order. `ValueError` when two Containerfiles are of one family,
    since they would share one repository."""
    by_family: dict[str, str] = {}
    for slug in sorted(table):
        containerfile = table[slug].get("container")
        if not isinstance(containerfile, str):
            continue
        other = by_family.setdefault(family(containerfile), containerfile)
        if other != containerfile:
            raise ValueError(f"{other} and {containerfile} are both of the family "
                             f"{family(containerfile)!r}, and an image's repository is "
                             f"its family's")
    return sorted(by_family.items())


def source_date_epoch(text: str) -> str:
    """The SOURCE_DATE_EPOCH the Containerfile `text` declares: the value of
    its one `ARG SOURCE_DATE_EPOCH=<seconds>` before its first `FROM`.
    `ValueError` when it declares none there, or more than one."""
    found = []
    for line in text.splitlines():
        stripped = line.strip()
        if STAGE_START.match(stripped):
            break
        declared = EPOCH_ARG.match(stripped)
        if declared:
            found.append(declared.group(1))
    if len(found) != 1:
        raise ValueError(f"the Containerfile declares {len(found)} ARG SOURCE_DATE_EPOCH="
                         f"<seconds> before its first FROM, not one")
    return found[0]


def build_parameters() -> list[str]:
    """The builder's pins, as the lines of NAME=value a workflow takes."""
    return [f"SCE_GATE_BUILDKIT={BUILDKIT_IMAGE}", f"SCE_GATE_BUILD_JOBS={BUILD_JOBS}",
            f"SCE_GATE_SBOM_GENERATOR={SBOM_GENERATOR}"]


def predicate(containerfile: str, image_address: str, commit: str,
              builder_id: str, invocation: str) -> dict:
    """The SLSA v1 provenance predicate of the image of `containerfile` at
    `image_address`, built from the context of `commit`. The context's
    digest, which the address carries, names its SOURCE_DATE_EPOCH too.
    `ValueError` for an address or a commit of another shape."""
    digest = input_digest(containerfile, image_address)
    if digest is None:
        raise ValueError(f"{image_address} is no address of the image of {containerfile}")
    if not COMMIT.match(commit):
        raise ValueError(f"{commit!r} is no commit by its full id")
    return {
        "buildDefinition": {
            "buildType": BUILD_TYPE,
            "externalParameters": {
                "containerfile": containerfile,
                "address": image_address,
            },
            "internalParameters": {
                "buildkit": BUILDKIT_IMAGE,
                "build_jobs": str(BUILD_JOBS),
                "sbom_generator": SBOM_GENERATOR,
                "platform": "/".join(PLATFORM),
            },
            "resolvedDependencies": [
                {"uri": f"git+{REPOSITORY_URL}@{commit}", "digest": {"gitCommit": commit}},
                {"name": context_name(containerfile), "digest": {"sha256": digest}},
            ],
        },
        "runDetails": {
            "builder": {"id": builder_id},
            "metadata": {"invocationId": invocation},
        },
    }


def statements(text: str) -> list[dict]:
    """The in-toto statements in what `cosign verify-attestation` printed: one
    a line, each a DSSE envelope whose payload is the statement, or the
    statement itself. A line that is neither is passed over."""
    found = []
    for line in text.splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            document = json.loads(line)
        except ValueError:
            continue
        if isinstance(document, dict) and "predicateType" not in document \
                and isinstance(document.get("payload"), str):
            try:
                document = json.loads(base64.b64decode(document["payload"], validate=True))
            except ValueError:
                continue
        if isinstance(document, dict):
            found.append(document)
    return found


def provenance(text: str, containerfile: str, image_address: str,
               image_digest: str) -> tuple[dict | None, str | None]:
    """`(parameters, None)` when a statement in `text` is the builder's
    provenance of the image `image_digest` (`sha256:<hex>`), built from the
    context whose digest `image_address` names; the parameters are the commit
    and what it was built with. `(None, why)` when none is."""
    wanted = input_digest(containerfile, image_address)
    if wanted is None:
        return None, f"{image_address} is no address of the image of {containerfile}"
    subject = image_digest.removeprefix("sha256:")
    context = context_name(containerfile)
    why = f"no SLSA v1 provenance of {image_digest} was attested"
    for statement in statements(text):
        if statement.get("predicateType") != PROVENANCE_TYPE:
            continue
        subjects = statement.get("subject") or []
        if not any(isinstance(s, dict) and (s.get("digest") or {}).get("sha256") == subject
                   for s in subjects):
            why = f"the provenance attested is of {subjects}, not of {image_digest}"
            continue
        definition = (statement.get("predicate") or {}).get("buildDefinition") or {}
        if definition.get("buildType") != BUILD_TYPE:
            why = (f"the provenance of {image_digest} is of the build type "
                   f"{definition.get('buildType')!r}, not {BUILD_TYPE}")
            continue
        dependencies = [d for d in definition.get("resolvedDependencies") or []
                        if isinstance(d, dict)]
        named = [(d.get("digest") or {}).get("sha256") for d in dependencies
                 if d.get("name") == context]
        if wanted not in named:
            why = (f"the provenance of {image_digest} names the context {context} at "
                   f"{named or 'no digest'}, and the address is of {wanted}")
            continue
        commits = [(d.get("digest") or {}).get("gitCommit") for d in dependencies]
        commits = [c for c in commits if isinstance(c, str) and COMMIT.match(c)]
        internal = definition.get("internalParameters") or {}
        parameters = {
            "commit": commits[0] if len(commits) == 1 else "",
            "build_jobs": str(internal.get("build_jobs", "")),
            "buildkit": str(internal.get("buildkit", "")),
        }
        if not parameters["commit"] or not parameters["build_jobs"].isdigit() \
                or not BUILDKIT_PINNED.match(parameters["buildkit"]):
            why = (f"the provenance of {image_digest} does not say what it was built "
                   f"from and with: {parameters}")
            continue
        return parameters, None
    return None, why


def http_fetch(url: str, headers: dict[str, str]) -> tuple[int, bytes]:
    """GET `url`: the status and the body, whatever the status.
    `Unreachable` when no answer came."""
    request = urllib.request.Request(url, headers=headers)
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return response.status, response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.read()
    except (urllib.error.URLError, OSError) as error:
        raise Unreachable(f"{url}: {error}") from None


def _answer(fetch, url: str, headers: dict[str, str], sleep) -> bytes:
    """The body of a 200 to `url`, asked up to `TRIES` times while the
    registry fails to answer. `Absent` for 404 and for 401 and 403, which a
    registry gives for what it will not show; `Unreachable` after the last
    try."""
    last = ""
    for attempt in range(TRIES):
        if attempt:
            sleep(10 * 3 ** (attempt - 1))
        try:
            status, body = fetch(url, headers)
        except Unreachable as error:
            last = str(error)
            continue
        if status == 200:
            return body
        if status in (401, 403, 404):
            raise Absent(f"{url} answered {status}", status)
        last = f"{url} answered {status}"
    raise Unreachable(last)


def registry_get(reference: str, fetch=http_fetch, sleep=time.sleep) -> bytes:
    """The manifest the registry holds at `reference` (`<repository>:<tag>` or
    `<repository>@sha256:<hex>`), read anonymously as every executor reads it."""
    if "@" in reference:
        name, _, tag = reference.partition("@")
    else:
        name, _, tag = reference.rpartition(":")
    host, _, path = name.partition("/")
    try:
        token_body = _answer(fetch, f"https://{host}/token?scope=repository:{path}:pull"
                                    f"&service={host}", {}, sleep)
    except Absent as error:
        raise Absent(str(error)) from None
    try:
        token = json.loads(token_body)["token"]
    except (ValueError, KeyError, TypeError):
        raise Unreachable(f"{host} answered a token request with no token") from None
    return _answer(fetch, f"https://{host}/v2/{path}/manifests/{tag}",
                   {"Authorization": f"Bearer {token}",
                    "Accept": ", ".join(MANIFEST_TYPES)}, sleep)


def missing(lines: list[str], fetch=http_fetch, sleep=time.sleep) -> list[str]:
    """Of `lines`, each a line `images` prints (`<family> <containerfile>
    <address>`), those whose address the registry holds nothing at, in their
    order; a blank line is passed over. `ValueError` for a line of another
    shape, `Unreachable` when the registry could not be asked. An address read
    as `Absent` because the registry would not show it (401, 403) is kept: the
    builder asks again with its own credentials before it builds."""
    kept = []
    for line in lines:
        fields = line.split()
        if not fields:
            continue
        if len(fields) != 3 or family(fields[1]) != fields[0] \
                or input_digest(fields[1], fields[2]) is None:
            raise ValueError(f"{line.strip()!r} is no line of `images`: "
                             f"<family> <containerfile> <address>")
        try:
            registry_get(fields[2], fetch, sleep)
        except Absent:
            kept.append(" ".join(fields))
    return kept


def resolve(image_address: str, fetch=http_fetch, sleep=time.sleep) -> str:
    """The image the registry holds at `image_address`, by the digest of the
    bytes it sent: `<repository>@sha256:<hex>`."""
    body = registry_get(image_address, fetch, sleep)
    name = image_address.rpartition(":")[0]
    return f"{name}@sha256:{hashlib.sha256(body).hexdigest()}"


def platform_manifest(image: str, fetch=http_fetch, sleep=time.sleep) -> str:
    """The digest of the linux/amd64 image the index `image` (by its digest)
    lists, or `image`'s own when it is one image. `ValueError` when the
    bytes sent are not of that digest, or list no such image or several."""
    wanted = image.partition("@")[2]
    body = registry_get(image, fetch, sleep)
    if f"sha256:{hashlib.sha256(body).hexdigest()}" != wanted:
        raise ValueError(f"the registry sent {image} as bytes of another digest")
    document = json.loads(body)
    if document.get("mediaType") not in INDEX_TYPES and "manifests" not in document:
        return wanted
    found = [m.get("digest") for m in document.get("manifests") or []
             if isinstance(m, dict)
             and ((m.get("platform") or {}).get("os"),
                  (m.get("platform") or {}).get("architecture")) == PLATFORM]
    if len(found) != 1:
        raise ValueError(f"{image} lists {len(found)} {'/'.join(PLATFORM)} image(s)")
    return found[0]


def run_command(argv: list[str]) -> tuple[int, str, str]:
    """Run `argv`: its status, stdout and stderr. 127 when there is no such
    program, 124 when it ran past its time."""
    try:
        done = subprocess.run(argv, capture_output=True, text=True, timeout=600,
                              check=False)
    except FileNotFoundError:
        return 127, "", f"{argv[0]}: not found"
    except subprocess.TimeoutExpired:
        return 124, "", f"{argv[0]} ran for more than 600 seconds"
    return done.returncode, done.stdout, done.stderr


def cosign_program(root: Path) -> str | None:
    """Where the cosign of the release the tree at `root` pins is installed,
    or `None` when its install script pins no one release."""
    try:
        text = (root / COSIGN_INSTALL).read_text(encoding="utf-8")
    except OSError:
        return None
    found = COSIGN_RELEASE.findall(text)
    if len(found) != 1:
        return None
    return os.path.expanduser(COSIGN_PLACE.format(version=found[0]))


def _cosign(run, sleep, argv: list[str]) -> tuple[int, str, str]:
    """Run cosign's `argv`: (0, stdout, ""), or (1, "", why) for a refusal,
    or (3, "", why) when it could not ask, after `TRIES` tries."""
    why = ""
    for attempt in range(TRIES):
        if attempt:
            sleep(10 * 3 ** (attempt - 1))
        status, out, err = run(argv)
        if status == 0:
            return 0, out, ""
        said = " ".join(err.split())[-600:] or f"status {status}"
        if status == 127:
            return 3, "", (f"{argv[0]} is not installed here ({said}); "
                           f"{COSIGN_INSTALL} installs it")
        if any(refusal in err.lower() for refusal in COSIGN_REFUSALS):
            return 1, "", said
        why = said
    return 3, "", why


# What an image at an address is to its builder (`standing`), and the status
# a reader ends with for each: only a verified image runs, and only an image
# that could not be asked about is no fault of the tree.
VERIFIED = "verified"
UNATTESTED = "unattested"
REFUSED = "refused"
UNKNOWN = "unknown"
READER_STATUS = {VERIFIED: 0, UNATTESTED: 1, REFUSED: 1, UNKNOWN: 3}

# What a reader ends with when the registry answered the manifest request at
# the address with 404: no image was published for these inputs, and the
# runner builds one where it judges (the header's "4").
ABSENT_STATUS = 4


def standing(root: Path, containerfile: str, image_address: str, image: str,
             run=run_command, sleep=time.sleep) -> tuple[str, dict | str]:
    """What the image `image` (`<repository>@sha256:<hex>`) that
    `image_address` names is to its builder, checked with the cosign the tree
    at `root` pins: `(VERIFIED, parameters)` when its signature and its
    provenance are the builder's and of these inputs; `(UNATTESTED, why)`
    when the builder signed it and attested no provenance of it;
    `(REFUSED, why)` when the builder did not sign it, or attested it as built
    from other inputs; `(UNKNOWN, why)` when that could not be asked."""
    cosign = cosign_program(root)
    if cosign is None:
        return UNKNOWN, f"{COSIGN_INSTALL} pins no one cosign release to check {image} with"
    identity = ["--certificate-identity", BUILDER_IDENTITY,
                "--certificate-oidc-issuer", BUILDER_ISSUER]
    status, _, why = _cosign(run, sleep, [cosign, "verify", *identity, image])
    if status:
        return ((UNKNOWN if status == 3 else REFUSED),
                f"the signature of {image} ({image_address}): {why}")
    status, out, why = _cosign(run, sleep, [cosign, "verify-attestation", "--type",
                                            PROVENANCE_COSIGN_TYPE, *identity, image])
    if status:
        return ((UNKNOWN if status == 3 else UNATTESTED),
                f"the provenance of {image} ({image_address}): {why}")
    parameters, why = provenance(out, containerfile, image_address, image.partition("@")[2])
    if parameters is None:
        return REFUSED, f"the provenance of {image} ({image_address}): {why}"
    return VERIFIED, {"image": image, "address": image_address, **parameters}


def verified(root: Path, containerfile: str, fetch=http_fetch, run=run_command,
             sleep=time.sleep) -> tuple[int, dict | str]:
    """The check in the header, of the image of `containerfile` in the tree at
    `root`: `(0, parameters)` with the image by its digest under `image`,
    or `(1, why)`, `(3, why)` or `(ABSENT_STATUS, why)`."""
    try:
        image_address = address(root, containerfile)
    except (OSError, ValueError) as error:
        return 3, f"the build context of {containerfile} cannot be read: {error}"
    try:
        image = resolve(image_address, fetch, sleep)
    except Absent as error:
        if error.status == 404:
            return ABSENT_STATUS, (f"the registry holds no image at {image_address} "
                                   f"({error}): none was published for these inputs; "
                                   f"{BUILDER_WORKFLOW} publishes it when main reaches "
                                   f"them, and a runner builds it where it judges")
        return 3, f"the registry does not show {image_address} here ({error})"
    except Unreachable as error:
        return 3, f"the registry could not be asked for {image_address}: {error}"
    found, answer = standing(root, containerfile, image_address, image, run, sleep)
    return READER_STATUS[found], answer


def _standing(root: Path, containerfile: str, image_address: str, image: str) -> int:
    """`standing` as the builder asks it: the line `standing=<word>`, and on
    VERIFIED the parameters as lines of NAME=value; 3 when it could not be
    asked. `ValueError` for an address or an image that is not of
    `containerfile`'s repository."""
    if input_digest(containerfile, image_address) is None:
        raise ValueError(f"{image_address} is no address of the image of {containerfile}")
    if not re.fullmatch(rf"{re.escape(repository(containerfile))}@sha256:[0-9a-f]{{64}}",
                        image):
        raise ValueError(f"{image} is no image of {repository(containerfile)} by its digest")
    found, answer = standing(root, containerfile, image_address, image)
    if found == UNKNOWN:
        print(f"gate_image: {answer}", file=sys.stderr)
        return 3
    print(f"standing={found}")
    if isinstance(answer, dict):
        for name, value in answer.items():
            print(f"{name}={value}")
    else:
        print(f"gate_image: {answer}", file=sys.stderr)
    return 0


def main(argv: list[str]) -> int:
    """The questions in the header."""
    shapes = {"address": 1, "images": 0, "build-parameters": 0, "epoch": 1, "predicate": 5,
              "verified": 1, "standing": 3, "platform-manifest": 1, "cosign": 0,
              "missing": 0}
    if not argv or argv[0] not in shapes or len(argv) - 1 != shapes[argv[0]]:
        print("usage: gate_image.py address <containerfile> | images | build-parameters"
              " | epoch <containerfile>"
              " | predicate <containerfile> <address> <commit> <builder-id>"
              " <invocation> | verified <containerfile>"
              " | standing <containerfile> <address> <repository>@sha256:<digest>"
              " | platform-manifest <repository>@sha256:<digest> | cosign | missing",
              file=sys.stderr)
        return 2
    question, args = argv[0], argv[1:]
    root = Path.cwd()
    if question in ("address", "epoch", "verified", "predicate") \
            and not (root / args[0]).is_file():
        print(f"gate_image: there is no {args[0]} under {root}", file=sys.stderr)
        return 2
    try:
        if question == "address":
            print(address(root, args[0]))
        elif question == "images":
            for name, containerfile in images(_gate_table().load_table()):
                print(f"{name} {containerfile} {address(root, containerfile)}")
        elif question == "build-parameters":
            print("\n".join(build_parameters()))
        elif question == "epoch":
            print(source_date_epoch((root / args[0]).read_text(encoding="utf-8")))
        elif question == "predicate":
            print(json.dumps(predicate(*args), indent=2, sort_keys=True))
        elif question == "platform-manifest":
            print(platform_manifest(args[0]))
        elif question == "standing":
            return _standing(root, *args)
        elif question == "missing":
            try:
                found = missing(sys.stdin.read().splitlines())
            except Unreachable as error:
                print(f"gate_image: missing: the registry could not be asked: {error}",
                      file=sys.stderr)
                return 3
            for line in found:
                print(line)
        elif question == "cosign":
            program = cosign_program(root)
            if program is None:
                raise ValueError(f"{COSIGN_INSTALL} pins no one cosign release")
            print(program)
        else:
            status, answer = verified(root, args[0])
            if status:
                print(f"gate_image: {answer}", file=sys.stderr)
                return status
            for name, value in answer.items():
                print(f"{name}={value}")
    except (OSError, ValueError, Absent, Unreachable) as error:
        print(f"gate_image: {question}: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

# ADR 0215 — A gate image is named by its inputs, built once by one signed builder, and run only by the digest its reader verified

- Status: Accepted (2026-12-09, by the main session under the owner's standing rule: the long-term correct, textbook
  structure, cost ignored, decided without asking; the reasons and the alternatives are recorded here).
- Date: 2026-12-09
- Amends ADR 0145 (it gains the line "Amended by: ADR 0215"): D2, how an image is addressed, built and pulled. D1, D3
  and D4 stand.
- Related: ADR 0160 (a landing is judged by every gate that can turn main red; a unit that could not run is
  unmeasured, not failed).

## Context

ADR 0145 D2 addressed a gate image by the digest of its build context and let the runner build the image wherever the
registry held none of that digest, inside the unit that judged the gate; a run on `main` pushed what it built. That put
an image build on the judgment path:

- In the judgment of landing item 828, the registry held no host image of the context, so a unit of
  `embed-manifest-failfast` (a gate of four seconds) built the image first. It spent some 4,000 seconds on one build
  machine fetching the image's packages from the snapshot archive before the build failed, the build failed on a second
  machine as well, and the unit ended 3, which the unit did not name as its machine's status and so was counted as a
  failure. A judgment of seconds held the landing for hours and said nothing about the tree.
- Every lane that runs a gate in an image held `packages: write`, since any of them might push, so every hosted job of
  those lanes could move any tag of any gate image.
- Two machines that built one context at different times built it from the network: what a judgment ran in was its
  machine's build, not one image every machine shares, and nothing could show that two builds were the same.

## Decision

**D1. An image's identity is its inputs.** The address of an image is the digest of its build context (the
directory that holds its Containerfile; one line per file, in byte order of the path, with the SHA-256 of its content,
its execute bit and its path, and the SHA-256 of those lines) in its family's repository:
`ghcr.io/newmassrael/sce-gate-<family>:in-<digest>` (`address` in tools/git-hooks/gate_image.py). The tree names the
image it runs in and nothing beside the tree does: there is no lock file to keep in step with the context. The
context's glob, `gate_image.py` and `scripts/install_cosign.sh` are in the key of every unit of a gate in the image,
so an edit of a context is a new address and a new key.

**D2. One trusted builder writes an address, once.** `.github/workflows/gate-images.yml` is the one path that writes
to a gate image's repository and the one workflow that holds `packages: write`, `id-token: write` and
`attestations: write` (`only-the-builder-writes-packages` in the registry's self-test). It is run by hand, on
`main`, for a commit and the families to build:

- It refuses a run from another ref, and a commit that neither `main` nor a landing queue item
  (`refs/bx-land/main/items/*`) reaches, so an image is the image of a tree pushed for a verdict.
- It builds with `docker buildx`, provenance in mode `max` and an SBOM, BuildKit and the SBOM generator pinned by
  digest, `SOURCE_DATE_EPOCH` the commit's time and `rewrite-timestamp` for the layers' files, and pushes the
  image by its digest alone.
- It signs the image's digest without a key (Sigstore; the certificate names the workflow on `main` and the
  GitHub Actions issuer), attests GitHub's own build provenance, and attests its SLSA v1 provenance with cosign, a
  statement whose dependencies name the commit and the build context by its digest (`predicate` in gate_image.py).
- Only then does it write the address, the tag, by the very bytes of the image's index, and read it back
  (`the-builder-names-an-address-last`). So an address the registry holds is a finished build, and a run that
  stops part way leaves an image no address names.
- Before it builds, it asks what the address holds, by its digest (`standing` in gate_image.py). An image that
  verifies is not built, pushed, signed or attested again: a tag is written once. An image this builder signed and
  attested no provenance of, as a run that stopped between the two leaves one, is attested at the digest it has
  and not built again: its signature is what ties those bytes to this builder, and a rebuild need not give them.
  Its provenance names the run's commit and that commit's time, so the image's own time must be that time. An image
  this builder did not sign, or attested as built from other inputs, stops the run: the builder signs only what
  it built and writes over no address (`a-builder-finishes-only-what-it-signed`).
- Nothing of the commit's runs in the job that holds those permissions: its files are read as data, and its
  Containerfile runs inside BuildKit, which is handed no token. A job that holds only `packages: read` then checks
  the image with the commit's own code, as a judgment of the commit will.

There is no other publication path: no script builds and pushes a gate image by hand.

**D3. A judgment only pulls what it verified.** Before it runs anything in an image, the runner asks
`gate_image.py verified` (scripts/gate, `gate_image`):

- the registry's manifest at the address, read anonymously, named by the SHA-256 of the bytes it sent;
- `cosign verify` of that digest, with the certificate identity the builder on `main` and the issuer
  `https://token.actions.githubusercontent.com`;
- `cosign verify-attestation` of that digest for SLSA v1 provenance by the same identity, whose subject is the digest
  and whose dependencies name the build context at the digest the address carries.

It then pulls and runs that digest, never the tag, and writes the address, the digest and the commit its provenance
names to the unit's log, the judgment's record of what it ran in. An image that does not verify ends 1: what the
address holds is not the builder's image of the tree's inputs. An address the registry holds nothing at, a registry,
transparency log or cosign that cannot be asked, and an image that cannot be pulled end 3, could not run, and every
unit names 3 as its machine's status (bx `unmeasured_status`), so bx measures it elsewhere or reports it unmeasured.
A failure cosign reports in words the reader does not know is 3: neither status runs the image, and only a refusal
blames the tree. The judgment path builds no image (`the-runner-builds-no-image`).

The cosign the check runs is the release `scripts/install_cosign.sh` pins, checked against the SHA-256 its release
lists, where that script installs it: bx provisions it on a build machine (`[platform.linux.tools.cosign]`, needed
by every gate in an image and no other), and a hosted job runs the script (`.github/actions/gate-image`).

**D4. A rebuild of the same inputs gives the same bytes, and that is checked.** ADR 0145 D3 pins what a build reads
from the network: base images by digest, packages from a dated snapshot, downloads by checksum. D2 pins the build
itself. `.github/workflows/gate-images-reproduce.yml` rebuilds every image of `main` once a week with the BuildKit,
the jobs and the `SOURCE_DATE_EPOCH` its provenance names, and compares the linux/amd64 image's digest with the
published one; an image that does not reproduce, or does not verify, opens an issue. It judges no change and gates
nothing.

A build reads the dated snapshot through the failures the service answers with when it is loaded (500, 502 and 503,
which apt takes for failures that pass): apt tries each fetch ten times and waits twice as long before each try, up
to two minutes, and the package lists and the fetched packages are cache mounts, which BuildKit keeps beside the
build and never writes into a layer, so the image's bytes do not depend on them. The builder and the weekly
rebuild try a failed build again, twice, on the BuildKit their job started, which goes on from the steps it
finished. No cache outlives the job (`a-gate-image-fetches-the-snapshot-through-its-failures`).

**D5. A lane reads.** Every lane that runs a gate in an image declares `packages: read` and uses
`.github/actions/gate-image`, which installs the pinned cosign and logs in; it pushes nothing.

## Threat model

- **A compromised or misused builder.** The builder signs whatever it builds, so its definition is what is trusted:
  it is the workflow file on `main`, and `main` moves only through the landing queue's judged updates. A dispatch
  from another ref is refused, and its certificate would name that ref, which no reader accepts. Every signature and
  attestation is entered in the public transparency log, so what the builder signed can be audited after the fact,
  and the weekly rebuild catches a builder that put into an image what its inputs do not hold.
- **The commit being built.** Its code does not run where the write token and the signing identity are; its
  Containerfile runs inside BuildKit with neither.
- **A tag moved or overwritten.** A reader never trusts a tag: it resolves it, verifies the digest, and runs the
  digest. A tag moved to an image the builder did not sign is refused (1). A tag moved to a builder-signed image of
  other inputs is refused by its provenance (1). A tag moved to an older builder-signed image of the same inputs runs
  an image of those inputs. Only the builder holds `packages: write`, so moving a tag at all needs the builder or
  the account.
- **A squatted address.** A push to an address that is not the builder's makes every judgment of those inputs refuse
  (1), and the builder will not overwrite it (D2). Recovery is the owner's: delete that version of the package and run
  the builder again.
- **The registry or Sigstore unavailable.** The check cannot be made, so the unit ends 3 and nothing is claimed about
  the tree: an outage delays a verdict and never decides one.
- **Residual.** The trust roots are GitHub's OIDC issuer and Sigstore's (Fulcio, Rekor, their TUF root); the weekly
  rebuild runs on the same hosted infrastructure as the builder, so it shows that a build is repeatable, not that the
  infrastructure is honest.

## Bootstrap

The change lands in two parts, in this order, because the second makes every gate in an image depend on images only
the first can build:

1. The builder, the weekly rebuild, `gate_image.py` and `scripts/install_cosign.sh`, and every unit naming 3 as
   its machine's status. Judgments do not change: the runner still builds and pushes as ADR 0145 D2 had it.
2. Once that has landed, and with the owner's confirmation, the main session runs the builder on `main` for
   `main`'s head with every family (`gh workflow run gate-images.yml --ref main -f commit=<sha> -f
   images="host swift interface-standard"`), checks that its `check` jobs passed, and makes each package
   (`sce-gate-host`, `sce-gate-swift`, `sce-gate-interface-standard`) public, since a judgment reads anonymously.
3. The runner that checks and pulls, the lanes that read, this record, and the cosign tool table.

After that, a change that moves a build context is submitted to the landing queue, the builder is run for its queue
item's commit, and the judgment then measures it; until the image exists, the units of its gates end 3.

## Alternatives

- **A lock file in the tree naming the published image by its digest, written by a publishing script.** It keeps a
  second record of what the context already determines, it must be committed with every context edit, and the script
  that writes it is a human push path with a personal credential and no attested provenance.
- **Building in the judgment when the registry has no image (ADR 0145 D2 as it stood).** The verdict waits on the
  package archive, each machine judges with its own build, and every lane holds a token that can move any tag.
- **Signing with a long-lived key.** A key must be stored, rotated and guarded, and its signature says nothing about
  which workflow on which ref made the image; keyless signing binds the image to the builder's identity and logs it.
- **A build cache shared between runs (the GitHub Actions cache, or a cache image in the registry).** A re-run
  would not fetch again what an earlier run fetched, but a cache another run can write is a way into the bytes the
  builder signs: SLSA Build L3 asks that one build cannot inject what another build reads. The cache a job's own
  BuildKit keeps, and retries inside the job, recover the same failures without it.
- **Signing an image at an address that holds no signature.** It would finish a build that stopped before its
  signature, and it would make an image anyone with write access to the package pushed there the builder's. With
  the address written last, an address the builder made always carries its signature; one that does not is
  deleted by the owner and built again.
- **Verifying GitHub's attestation alone (`gh attestation verify`).** It names the workflow's own commit, not the
  commit and build context the image was built from, and needs GitHub's API at every judgment; the cosign provenance
  names the inputs and is verified from the registry and Sigstore alone.

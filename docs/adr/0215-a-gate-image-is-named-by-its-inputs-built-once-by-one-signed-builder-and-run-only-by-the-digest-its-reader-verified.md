# ADR 0215 — A gate image is named by its inputs, built once by one signed builder, and run only by the digest its reader verified

- Status: Accepted (2026-12-09, by the main session under the owner's standing rule: the long-term correct, textbook
  structure, cost ignored, decided without asking; the reasons and the alternatives are recorded here).
- Date: 2026-12-09; D6 (a cache of the package archives, and the watch over every apt fetch) added 2026-12-10; the
  builder's clock, a sweep of main and of the open queue items, added 2026-12-18 (its amendment below), and
  superseded the same day by the second amendment: the builder runs on the push to main that moves a build context,
  and a judgment whose registry holds nothing at its image's address builds the image where it runs. The third
  amendment, the same day: an image's bytes are a function of its context alone (its epoch is the context's, and a
  build leaves none of its machine in a layer).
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
`attestations: write` (`only-the-builder-writes-packages` in the registry's self-test). It runs on `main`, started
by a push to main that moves a build context, for the images of the pushed commit that the registry holds nothing at
(the second amendment of 2026-12-18), and by hand for a commit and the families to build:

- It refuses a run from another ref, and a commit that neither `main` nor a landing queue item
  (`refs/bx-land/main/items/*`) reaches, so an image is the image of a tree pushed for a verdict.
- It builds with `docker buildx`, provenance in mode `max` and an SBOM, BuildKit and the SBOM generator pinned by
  digest, `SOURCE_DATE_EPOCH` the one its context declares (the third amendment of 2026-12-18) and
  `rewrite-timestamp` for the layers' files, and pushes the
  image by its digest alone. The build is `scripts/build_gate_image.sh --publish`, the one recipe every build of a
  gate image takes (the second amendment of 2026-12-18).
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
  Its own time must be the epoch its context declares (the third amendment of 2026-12-18). An image
  this builder did not sign, or attested as built from other inputs, stops the run: the builder signs only what
  it built and writes over no address (`a-builder-finishes-only-what-it-signed`).
- Nothing of the commit's runs in the job that holds those permissions: its files are read as data, and its
  Containerfile runs inside BuildKit, which is handed no token. A job that holds only `packages: read` then checks
  the image with the commit's own code, as a judgment of the commit will.

There is no other publication path: no script builds and pushes a gate image by hand. A judgment may build an image
no one has published yet, and pushes nothing (the second amendment of 2026-12-18).

**D3. A judgment only pulls what it verified.** Before it runs anything in an image, the runner asks
`gate_image.py verified` (scripts/gate, `gate_image`):

- the registry's manifest at the address, read anonymously, named by the SHA-256 of the bytes it sent;
- `cosign verify` of that digest, with the certificate identity the builder on `main` and the issuer
  `https://token.actions.githubusercontent.com`;
- `cosign verify-attestation` of that digest for SLSA v1 provenance by the same identity, whose subject is the digest
  and whose dependencies name the build context at the digest the address carries.

It then pulls and runs that digest, never the tag, and writes the address, the digest and the commit its provenance
names to the unit's log, the judgment's record of what it ran in. An image that does not verify ends 1: what the
address holds is not the builder's image of the tree's inputs. A registry, transparency log or cosign that cannot be
asked, an address the registry will not show (401, 403), and an image that cannot be pulled end 3, could not run, and
every unit names 3 as its machine's status (bx `unmeasured_status`), so bx measures it elsewhere or reports it
unmeasured. An address the registry answers with 404 holds nothing: `verified` ends 4, and the runner builds the
image where it runs (the second amendment of 2026-12-18; until then it ended 3).
A failure cosign reports in words the reader does not know is 3: neither status runs the image, and only a refusal
blames the tree. The judgment path builds no image but on a 404, and then only with the builder's recipe, pushing
nothing (`the-runner-builds-only-by-the-recipe-and-pushes-nothing`, the second amendment of 2026-12-18).

The cosign the check runs is the release `scripts/install_cosign.sh` pins, checked against the SHA-256 its release
lists, where that script installs it: bx provisions it on a build machine (`[platform.linux.tools.cosign]`, needed
by every gate in an image and no other), and a hosted job runs the script (`.github/actions/gate-image`).

**D4. A rebuild of the same inputs gives the same bytes, and that is checked.** ADR 0145 D3 pins what a build reads
from the network: base images by digest, packages from a dated snapshot, downloads by checksum. D2 pins the build
itself. `.github/workflows/gate-images-reproduce.yml` rebuilds every image of `main` once a week with the BuildKit
and the jobs its provenance names and the `SOURCE_DATE_EPOCH` its context declares (the third amendment of
2026-12-18), and compares the linux/amd64 image's digest with the
published one; an image that does not reproduce, or does not verify, opens an issue. It judges no change and gates
nothing.

A build reads the dated snapshot through the failures the service answers with when it is loaded (500, 502 and 503,
which apt takes for failures that pass): apt tries each fetch ten times and waits twice as long before each try, up
to two minutes, and the package lists and the fetched packages are cache mounts, which BuildKit keeps beside the
build and never writes into a layer, so the image's bytes do not depend on them. The builder and the weekly
rebuild try a failed build again, twice, on the BuildKit their job started, which goes on from the steps it
finished. No cache outlives the job (`a-gate-image-fetches-its-packages-through-failures-and-a-cache`).

**D5. A lane reads.** Every lane that runs a gate in an image declares `packages: read` and uses
`.github/actions/gate-image`, which installs the pinned cosign and logs in; it pushes nothing.

**D6. A build fetches its packages through a cache of the archives when it is given one, and its bytes do not
depend on it (2026-12-10).** Judgments that built the host image in their unit waited hours on the snapshot service's
failing answers (landing items 838 to 840). A machine of the fleet runs a cache of the package archives
(apt-cacher-ng), and every image build that runs on a build machine uses it:

- bx gives a unit the cache's address as `BX_APT_CACHE` (`http://<host>:<port>`); no address is written in the
  tree (ADR 0216). A build hands it to BuildKit as the secret `apt-cache`
  (`--secret id=apt-cache,env=BX_APT_CACHE`), never as a build argument: an `ARG` and its value are kept in the
  image's history. `scripts/gate` did so while a judgment still built the image it ran in, until D3 of this
  record took that build away; since the second amendment of 2026-12-18 the recipe every build takes
  (`scripts/build_gate_image.sh`) hands it, so a judgment that builds an image no one has published yet, and any
  other build a machine of the fleet runs, is given the cache the same way. A build given no secret fetches
  directly; the hosted builder is given none.
- Every instruction that runs apt-get mounts the secret, a tmpfs at `/run/sce-apt` and `apt_through_cache.sh`,
  which stands beside each Containerfile that runs apt-get, and calls it before apt-get. With the secret, it writes in
  that tmpfs alone a copy of the package sources the image keeps with `https://` turned into `http://`, an apt
  configuration that reads only that copy (`Dir::Etc::SourceList`, `Dir::Etc::SourceParts`) and
  `Acquire::http::Proxy-Auto-Detect`, which names the cache while it accepts a connection and `DIRECT` when it does
  not, as squid-deb-proxy-client does; `APT_CONFIG` names that configuration for that instruction's apt alone. The
  cache fetches the http request from the https origin (its `Remap` of the origin) and keeps it. The sources the
  image keeps, in `/etc/apt/sources.list.d`, are the https ones, as before.
- Why the cache cannot change what is installed: a dated snapshot's URL names content that does not change, and apt
  checks the signature of `InRelease` with the keyring the source names (`Signed-By`) and every index and every
  package against the SHA-256 that signed index gives. What the cache delivers is the archive's bytes or a refused
  fetch, and the plain http between apt and the cache stands on the same check, which is what made an http archive
  safe before https. A cache that is down or gone sends apt `DIRECT`, so it makes a build faster and never decides
  what it holds. `interface-standard` reads Debian's archive from `snapshot.debian.org` at a date its
  lists of mirrors name (`mirrors-debian.list`, `mirrors-debian-security.list`), with the keyring the `gcc` base
  image holds as its `Signed-By`, as the Ubuntu images read theirs, so its packages no longer move with the
  archive's day and D4 holds for it too. `Check-Valid-Until: no` is written for it, since a dated snapshot of
  `trixie-security` carries a `Valid-Until` seven days after its date; the signature is still checked. The cache
  serves that snapshot as it serves Ubuntu's, once it maps `snapshot.debian.org` to an origin (a `Remap` line of
  its own).
- What leaves no layer, so the image's bytes are the same with the cache and without it: the address, the copied
  sources, the configuration and the detection script are in the tmpfs `/run/sce-apt`; the logs apt and dpkg
  write (`/var/log/apt/history.log`, `term.log`, `eipp.log.xz`, `/var/log/dpkg.log`, `alternatives.log`),
  which name the build's time and the command line, are in a tmpfs at `/var/log`; the package lists
  (`/var/lib/apt/lists`) and the fetched packages (`/var/cache/apt`) are the instruction's cache mounts. What the
  image keeps of apt is `/etc/apt/sources.list.d` in its https form, `/etc/apt/apt.conf.d/80-retries`, which names
  no proxy, and dpkg's own state, which names packages and versions alone. A RUN's history names the secret's id,
  never its value. The registry's self-test holds each instruction to these mounts and the copies of
  `apt_through_cache.sh` to one file (`a-gate-image-fetches-its-packages-through-failures-and-a-cache`).
- A fetch that stops is ended and tried again, and an install is never ended. apt 2.x, the apt of Ubuntu 24.04 and of
  the snapshot the images read, waits forever when one index file of several from one server fails with a transient
  answer after the others arrived (LP#2003851, fixed in apt 3.1.3): the item is queued again with a retry delay and the
  queue never hands it to the method. A build through the cache measured it: `InRelease` of noble-security answered
  500 after the other pockets arrived, and apt-get waited 26 minutes with every method idle until it was stopped. So
  `/etc/apt/apt.conf.d/80-retries` writes `Acquire::Retries::Delay "false"` (tries at once, which the report gives as
  avoiding the defect), and every apt-get of a build runs through `sce_apt` in `apt_through_cache.sh`: `update`
  under `timeout`, and `install` as a fetch under `timeout` (`--download-only`) followed by an install from what
  was fetched with no fetch and no watch (`--no-download`), so dpkg is never ended half way. A fetch ended runs again
  after a wait that doubles (60 s, up to five tries); what it fetched stays in the cache mounts, so the next try
  fetches the rest. The bound of one try is set from what it fetches at 0.5 MB/s (the indexes, about 35 MB: 300 s; the
  host image's packages with their dependencies, about 530 MB: 1,800 s); the helper gives the arithmetic. The
  registry's self-test refuses an apt-get outside `sce_apt` and a `80-retries` without the line, and runs `sce_apt`
  over a stand-in apt-get (`the-watch-ends-a-fetch-that-stops-and-never-an-install`). **Removal:** when the apt
  the images install carries the fix of LP#2003851 (3.1.3 or later, or an update of the release's apt that names the
  bug), `Acquire::Retries::Delay` goes back to its default, `sce_apt` and its case are removed, and every apt-get is
  run as it is; until then neither is taken away alone.
- The next step, not built now: a lock of the packages themselves, a file in each build context naming every
  `.deb` by its URL and SHA-256, fetched through `sce_fetch` below, would make an image's package set the tree's
  and no archive's, and the package cache a store of those hashes. It is the next step, not a rejected one.

**Hermetic inputs (2026-12-10).** Every input of an image is named by the hash of its content, a machine of the
fleet keeps each one by that hash for good, and an origin is asked for it only the first time:

- The base image is named by its digest (`FROM <name>:<tag>@sha256:<digest>`); the tag only tells a reader what it
  is. A pull goes through the registry mirror bx gives the machine, which keeps what it pulled; a digest is checked
  by the client whatever answers, so the mirror changes no byte. The packages are named by a dated snapshot whose
  signed indexes name every package by its SHA-256 (above).
- Where a package is fetched from (the owner's decision of 2026-12-10: use the mirror in Korea from now on, for
  Ubuntu and Debian alike). Every package source of an image is a list of mirrors that apt's mirror method reads
  (`URIs: mirror+file:/etc/apt/mirrors/mirrors-<archive>.list`, apt-transport-mirror(1)); the list is a file of
  the build context the instruction installs. Each line of it is a URI, a tab, and `priority:<n>` and `type:`
  values. The dated snapshot is the one line of `type:index type:deb`, `priority:2`; `http://mirror.kakao.com/ubuntu/`
  (`/debian/`, `/debian-security/` for `interface-standard`) is `type:deb` alone, `priority:1`. So
  `InRelease` and every index it names come from the snapshot alone, and a `.deb` is asked of the mirror first
  and of the snapshot when the mirror fails or does not hold it: the mirror is the live archive, which keeps a
  package until a newer one replaces it. Measured on 2026-12-10, when `snapshot.ubuntu.com` answered 503 to every
  request: of the 57 packages a build had failed to fetch, 45 were on the mirror at the same version, and 12 had been
  replaced by security updates since the snapshot's date and were in the snapshot alone.
  - Why it changes no byte: apt checks `InRelease` with the keyring `Signed-By` names and holds each package to the
    SHA-256 that signed index gives, whatever URI served it, so the packages an image installs are the snapshot's
    to the byte, over the mirror's plain http as over https, and a rebuild still resolves every package to that
    date (D4). A package the mirror answers with the wrong bytes, or not at all (404), is fetched from the snapshot
    at once: apt 2.7.14
    drops that site and takes the next URI the mirror method gave (`HandleFailure` in
    `apt-pkg/acquire-worker.cc`); a fetch that times out is tried on the mirror again first (`Acquire::Retries`).
  - The syntax and the support: apt-transport-mirror(1) gives the format (metadata after a tab; `priority`, the
    lowest asked first; `type` limits a mirror to the files of that type) and dates it to apt 1.6. Ubuntu 24.04's
    apt 2.7.14 installs the `mirror` method and its `mirror+file` link (`methods/CMakeLists.txt`) and sends
    `Target-Type: index` for every item of a release's transaction, `InRelease` among them, and the file's
    extension, `deb`, for a package (`apt-pkg/acquire-item.cc`), which `methods/mirror.cc` matches against
    `type:`; Debian 13's apt 3.0 has the same method.
  - Through the cache: `sce_apt_through_cache` copies the lists as it copies the sources, with `https://` turned
    into `http://`, under `/run/sce-apt/mirrors`, and the copied sources name the copied lists; the mirror's
    `http` requests pass through the cache as they are, and the snapshot's are the cache's `Remap` of the https
    origin, as before. The lists the image keeps are the ones written.
  - The registry's self-test refuses a source that is not such a list, a list the instruction does not install
    from its context, an index from anything but one dated snapshot, a snapshot that does not serve the packages
    or is asked before a mirror, and a line of no type, of no priority or of no tab (`a-gate-image-is-pinned`),
    and runs `sce_apt_through_cache` over directories of its own
    (`the-cache-reads-the-sources-and-the-mirror-lists-as-written`).
  - The limit: a package the mirror does not hold and the snapshot cannot serve fails the build as before; the
    mirror spares the snapshot service the packages, not the indexes. The hosted builder reads the same lists.
- Everything else an image reads (the Rust release and the crates zenoh-c builds from, the mesh SDKs and zenoh at
  their commits, Go, the JDK, Node, the Arm toolchain, Chrome, Firefox, the npm packages, wasm-bindgen, wasm-pack,
  Bazel, Kotlin, Swift, emsdk, the archives `emsdk install` would fetch and the sources of the ports its compiler
  would, GenMC, the Python wheels) is named in the build context by its SHA-256 and its origin's URL: an
  `ARG <NAME>_SHA256` of the Containerfile, or a line `<sha256> <URL>` of a list beside it (`mesh-crates.txt`,
  `emsdk-ports.txt`, `python-wheels.txt`). A repository is read as the
  archive of one commit (`codeload.github.com/<repo>/tar.gz/<commit>`), never by `git clone`; the crates cargo
  would fetch are unpacked as a directory source, and the crates zenoh-c takes from zenoh's repository are that
  repository's archive at the commit zenoh-c's lock names, given to cargo as a `[patch]` of paths, with
  `net.offline`; pip installs with `--require-hashes` and `--no-index` from the wheels fetched. Each digest
  missing from a publisher's own checksums was measured twice on 2026-12-10 from the origin, and the value is the
  one the pin records.
- One stage of each Containerfile, `fetched`, fetches, and it does nothing else: each of its instructions calls
  `sce_fetch <sha256> <URL> <dest>` or `sce_fetch_list <list> <dir>` of `fetch_by_digest.sh`, which stands
  beside each Containerfile. Given the secret `artifact-cache` (`--secret id=artifact-cache,env=BX_ARTIFACT_CACHE`,
  the address bx gives a unit as `BX_ARTIFACT_CACHE`, `http(s)://<host>[:<port>][/<path>]`; no address is in the
  tree), it asks `GET <cache>/sha256/<hex>?url=<the origin's URL, percent-encoded>` first, then the origin, and
  keeps the bytes only when their SHA-256 is the one named; neither answering so is a failed build. Every other
  instruction but apt's runs with `--network=none` and reads what was fetched from a bind mount of that stage, and
  the image copies nothing from it, so the cache, its address and the fetched archives leave no layer.
- Why this holds: an input named by the hash of its content cannot change under its name, so whatever store
  answers for that name answers with the same bytes or is refused, and the store can keep it forever; the origin
  is needed once, and a fetch from it is what made the store's copy. It is the structure of Bazel's repository
  cache (an `http_archive` named by its `sha256`, kept by that hash) and of the Remote Asset API's `FetchBlob`,
  which asks a store for a URL's blob by the digest the client names, and of Nix's fixed-output derivations. The
  network is a step of its own and the build has none, so a fetch the Containerfile does not name fails the build
  rather than reading something unnamed.
- The registry's self-test refuses a `FROM` without `@sha256:`, an index that is not a dated snapshot's
  (`a-gate-image-is-pinned`), an instruction that runs `curl`, `wget`, `git clone`, `rustup`, `npm install`
  or a `pip install` from an index, one that names a URL outside a fetch, one with the network that is neither a
  fetch nor apt's, a fetch by anything but 64 hexadecimal digits or over `http`, wheels that are not the ones the
  requirements name, and copies of `fetch_by_digest.sh` that differ
  (`a-gate-image-fetches-only-what-it-names-by-digest`); it runs the helper over a stand-in `curl`
  (`the-fetch-asks-the-cache-first-and-keeps-only-the-named-bytes`).
- **Limit.** The hosted builder runs outside the fleet and is given neither cache: it fetches every input from its
  origin, by the same digests, so it builds the same bytes and fails when an origin is down or has moved its file.
  An origin that rewrites an archive in place (a codeload archive is generated, not stored) fails the build where
  the fleet's store does not hold it yet, and its pin is measured again on purpose.

## Threat model

- **A compromised or misused builder.** The builder signs whatever it builds, so its definition is what is trusted:
  it is the workflow file on `main`, and `main` moves only through the landing queue's judged updates. A dispatch
  from another ref is refused (a run a push starts is on `main`, the one branch its filter names), and its
  certificate would name that ref, which no reader accepts. Every signature and attestation is entered in the public
  transparency log, so what the builder signed can be audited after the fact, and the weekly rebuild catches a
  builder that put into an image what its inputs do not hold.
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
  the tree: an outage delays a verdict and never decides one. Only a 404 to the manifest request makes a judgment
  build (the second amendment of 2026-12-18), so an outage, a refusal to show (401, 403) or a network failure never
  turns a published image into a local build.
- **An image built where it is judged (the second amendment of 2026-12-18).** It is built from the candidate's own
  context, with the candidate's own recipe, in the judgment that already runs the candidate's own code: it grants
  the candidate nothing that running its code does not. It is never pushed, signed or attested, so no reader other
  than a judgment on the same machine takes it, and that one takes it only by the address, which a pull never
  writes (a pull is by digest). A candidate whose context makes a bad image fails its own gates and harms no other
  tree's judgment: another context is another address.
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

After that, a change that moves a build context is submitted to the landing queue, and its judgment builds the image
of its own context where each unit of a gate in it runs, unsigned, and measures the gate in it; the push of the
change to main starts the builder, which publishes and signs the image, and every judgment after it pulls that one
(the second amendment of 2026-12-18; before it a sweep on a clock was to build the queue item's image, and before
that a person ran the builder, and until the image existed the units of its gates ended 3).

## Amendment, 2026-12-18: the builder sweeps main and the open queue items on a clock

Superseded the same day by the second amendment below: no sweep fired, and its clock, the reading of the queue's
record and the reading of failed runs are removed. The text stands as the record of what was decided and why it did
not hold.

**What happened.** The builder ran only when the owner dispatched it, and the sessions that submit to the landing
queue hold a token that cannot (GitHub answers 403). A queue item whose change moves a build context names an
address the registry holds nothing at, so every unit of a gate in that image ended 3 on every machine ("the registry
holds no image at ... (404)") and the item was held: items 927 and 931 waited hours for a person. ADR 0237 lists the
same cost under "What it cost on 2026-12-16 and 2026-12-17".

**Decision.** A clock starts the builder every ten minutes (`schedule`, at minute 7 of each ten). Such a run, a sweep:

- takes main's head and the commit of every open item of the landing queue. The open items are read from the queue's
  record, the tree of `refs/bx-land/main/log` (bx RFC 0024, 4.3): an item whose file holds `submit` and none of
  `cancel`, `land` and `return` (`open_items` in gate_image.py). An item's commit is the one its ref
  `refs/bx-land/main/items/<id>` names when the sweep asks, so every commit a sweep builds is reached by main or a
  queue item, as D2 requires;
- names each commit's images with that commit's own code (`gate_image.py images`, in a tree of its own) and asks with
  main's code which of their addresses the registry holds nothing at (`gate_image.py missing`); a registry that does
  not answer stops the sweep, red, rather than reading as empty;
- builds, signs, attests and checks those, one build an address, exactly as a run by hand does, and stops. With
  nothing missing the build and check jobs are skipped and the run ends in about a minute;
- leaves a build that failed twice in the last seven days for the same family and commit, and says so: the build
  job's name carries both, and the sweep reads them from the jobs of the runs that failed. A run by hand builds it.

A run by hand stays as it was, for a commit no sweep takes (a returned item's, say) or a build a sweep left.

**Why these guarantees still hold.**

- *Signed as main.* A scheduled run starts from the default branch's latest commit, so `github.ref` is
  `refs/heads/main` (the first step still refuses anything else), and the certificate names
  `gate-images.yml@refs/heads/main`, the identity a reader takes (`BUILDER_IDENTITY`). The certificate also records
  the event that started the run; no reader asks for one, so a sweep's image and a run by hand's verify alike.
- *Reached by main or a queue item.* By construction: the commits are the targets of those refs.
- *One run at a time.* The concurrency group is unchanged, so a sweep never races a build to an address. A sweep that
  waits behind a run in flight is replaced by a newer one, which loses nothing, since a sweep reads the queue and the
  registry when it starts. A run by hand that waits can be replaced by a sweep too: when it names main's head or an
  open item the sweep builds it, and otherwise it is run again once the builder is idle.
- *Only the builder writes packages.* The plan job gains `actions: read`, to read the jobs of the runs that failed,
  and nothing that writes; the token is that step's alone, and no commit's code runs in it.
- *The commits a sweep reads.* A queue item's code now runs in the plan job without a person choosing it, as the code
  of the commit a person dispatched did: with `contents: read` and no secret, and what it names is read again with
  main's code over the commit's files in the build job (the address must agree), whose BuildKit is handed no token.
  Pushing a queue item needs write access to the repository, the same trust a dispatch needs.

**Why a clock and not an event.** GitHub starts `push` for branches and tags alone, so a push to
`refs/bx-land/main/items/*` starts no workflow. `repository_dispatch` and `workflow_dispatch` need a token allowed
to start workflows, which the integrator and the sessions do not hold, and giving them one would let them start any
workflow on any ref. `workflow_run` follows another workflow, and no workflow runs for a queue item. A reconciling
loop that compares what should exist (the images of main and of the open items) with what does (the registry) is the
textbook form for state with no event of its own, and it repairs a missed run by itself: a sweep that did not happen
is done by the next.

**Why the record and not the refs.** On 2026-12-18 the remote held 337 refs under `refs/bx-land/main/items/`, of 324
commits back to 2026-11-07; the record named two open items. The integrator deletes an item's ref when it lands, and
the ref of an item that was returned or cancelled stays (83 of the record's 202 items), as do refs of items the
record no longer lists (252). A sweep of every ref would build the images of hundreds of trees no judgment will read.

**Limits.**

- GitHub may start a scheduled run late, or drop it, under load, most at the top of the hour (hence minute 7), and
  disables the schedules of a public repository with no activity for 60 days. A late or dropped sweep delays an
  image by one interval; a person can always run the builder by hand.
- A sweep waits behind a build in flight: an item submitted while the host image of another is building waits for
  that run to end, as D2's one run at a time requires.
- The integrator judges a candidate, the item put on main as it is then. When main moved the same build context
  after the item was submitted, the candidate's address is neither the item's nor main's, its tree is pushed nowhere
  before it lands, and no build can be made for it; the item is returned or submitted again on the new main, whose
  sweep builds its image.
- Reading the record ties this repository to the record's form in bx RFC 0024, 4.3; a record that cannot be read
  stops the sweep, red, rather than building nothing in silence.

## Amendment, 2026-12-18 (second): the image is published on the push that needs it, and built where it is judged until then

Supersedes the amendment of the same morning above. Owner's decision of 2026-12-18: no token, no polling, no human
step.

**What happened.** The clock of the morning's amendment did not start the builder once in the four hours it stood.
GitHub does not promise a scheduled run, delays and drops them under load, and runs a schedule of less than an hour
least reliably of all; a poll is late by its interval at best and silent when it is dropped. The sessions' token
cannot dispatch the builder (GitHub answers 403), and a push to `refs/bx-land/*` starts no workflow, since GitHub
starts `push` for branches and tags alone. So a queue item whose change moves a build context still waited for a
person, which the clock was to end.

**D1 of this amendment: a judgment builds the image it needs when none is published.** When `gate_image.py
verified` finds the registry answering the manifest request at the address with 404, it ends 4 (`ABSENT_STATUS`),
not 3. The runner then (`gate_image_build` in scripts/gate):

- builds the image from the tree's own context with `scripts/build_gate_image.sh --load <address>`, the one recipe
  every build of a gate image takes: the builder's `--publish` and the weekly rebuild's `--rebuild` are the same
  build with another output. The recipe fixes what two builds of a context share: the context and nothing else of
  the tree, `BUILD_JOBS` as `gate_image.py build-parameters` pins it, `SOURCE_DATE_EPOCH` (here the time of the
  tree's HEAD commit, as the builder takes its commit's), `rewrite-timestamp`, OCI media types, the caches of D6 as
  secrets, and three tries on the BuildKit that goes on from what it finished;
- loads it into the machine's docker under the address (the output `type=docker`, what `--load` is short for),
  never pushes it, and holds a lock on the address so two units on one machine build it once; a later unit on the
  machine takes the image under the address without building, since a pull is by digest and never writes the address;
- says in the unit's log that the image at the address was built here from `<commit>`'s context (or from the working
  tree's, when it differs from the commit's), not pulled, and not signed, and runs the gate in it by its id;
- ends 1, the gate's failure, with the build's log above it, when the build fails: the tree's context does not build.
  A machine whose docker has no buildx, or a tree with no commit to take the time of, ends 3.

A registry that will not show the address (401, 403), one that does not answer, and any other failure to ask end 3
as before: only a definite 404 builds.

On a build machine of the fleet the run creates and chooses no builder: bx routes a run's builds to a BuildKit of its
own at a version the fleet pins, and refuses `docker buildx create`, `--builder` and `BUILDX_BUILDER` (bx RFC 0014,
4.3), and it holds no registry token. So `--load` takes no BuildKit, and the claim that a local build is the
published image rests on the inputs alone: base images by digest, packages from a dated snapshot, every other input
by its SHA-256, the same epoch and `rewrite-timestamp`. A BuildKit of another version can lay the same inputs out
in other bytes; a hosted lane's docker driver may ignore `rewrite-timestamp`. Neither changes what the gate runs
with, which the inputs decide, and neither is claimed away: the image is not signed, and is said to be built here.

**Why the candidate may build its own image.** The judgment already runs the candidate's own code, every gate of it,
with whatever that code reads. An image built from the candidate's own context, by the recipe the candidate's own
tree holds, grants the candidate nothing more: it is the environment the candidate itself names. What the signature
protects is a reader that runs an image it did not build, and a judgment that builds runs only what it built. The
verdict is measured in the image of the candidate's inputs, which is what a judgment of the candidate is.

**Why this answers what D3 and the Alternatives refused.** The build in the judgment that D3 removed (ADR 0145 D2 as
it stood) waited on the snapshot archive with no cache, ran on any answer but a pulled image, had no recipe of the
builder's, and pushed from main with a token every lane held. This one starts only on a 404, which until the builder
publishes happens on the commits that move a context and on no other; it reads the fleet's caches (D6), and its
inputs are all named by hash (Hermetic inputs), so a second machine fetches nothing the first did not name; it is the
builder's own recipe; and it pushes nothing, so no lane holds a token that can write. That each machine judges with
its own build stays true for those units, and is said in their logs.

**D2 of this amendment: the builder runs on the push that makes the image needed by everyone.** `gate-images.yml`
starts on `push` to `main` filtered by `paths:` to the build contexts the gates name (what `gate_image.py images`
hashes), the reader of addresses, the recipe and its own file, and builds, signs and attests each image of the pushed
commit that the registry lacks (`missing`), whichever context the push changed. The landing queue's integrator
moves main with a deploy key, and a push by a deploy key starts workflows. The clock, the reading of the queue's
record (`open-items`), the reading of failed runs and `actions: read` are removed; `workflow_dispatch` stays for a
run by hand. The registry's self-test holds the trigger, the filter against every context and the absence of a clock
(`the-builder-builds-on-the-push-that-needs-it`), and every build to the recipe
(`the-runner-builds-only-by-the-recipe-and-pushes-nothing`). A push that waits behind a build in flight and is
replaced by a newer one loses nothing, since the newer commit's run builds every image of its commit the registry
lacks.

**D3 of this amendment: the hosted lanes build the same way.** A lane that runs a gate in an image runs it through
scripts/gate, so on the push to main that moves a context, before the builder has published, the lane builds the
image in its job with the recipe and runs the gate in it, unsigned. Its `packages: read` is unchanged: it pushes
nothing.

**D4 of this amendment: what ties a local build to the signed image.** `gate-images-reproduce.yml` rebuilds each
published image every week with the same recipe (`--rebuild`), on the BuildKit and with the jobs and the epoch its
provenance names, and compares the linux/amd64 image's digest with the published one. That the comparison holds is
the guarantee that the recipe over the same inputs gives the signed bytes; a local build is that recipe over the same
inputs, on the fleet's BuildKit and its commit's time, so it gives the signed bytes when both match the provenance's.
A difference opens an issue, as before.

**A unit asks for the build's memory.** A unit of a gate in an image asks bx for at least `IMAGE_BUILD_PEAK_GB` (5
GiB, the figure of a gate that compiles, an estimate until a build is read; `unit_peak_gb` in gate_registry.py),
since it builds the image where none is published, and it names `needs = ["docker"]`, as every gate in an image
already did (`a-gate-in-an-image-says-so-everywhere`). `scripts/build_gate_image.sh` is in the key of every unit of
a gate in an image (`GATE_IMAGE_INPUTS`).

**Limits.**

- The first unit on each machine that needs an image no one has published builds it, and a build of the host image
  is long: a judgment of a change that moves a context is slow once per machine, until the builder publishes.
- A hosted lane that builds may run past its `timeout-minutes`, which were set for a pull
  (`IMAGE_PULL_MINUTES` in gate_registry.py); the push that moves a context can then leave such a lane red for its
  time and not for its tree. Its next run pulls the published image.
- Each machine keeps the images it built under their addresses until its docker prunes them.
- Every lane that runs a gate in an image builds the image on that push, beside the builder: the hosted minutes of
  one push are spent several times over, once.

## Amendment, 2026-12-18 (third): an image's bytes are a function of its context alone

Issues #2, #3 and #4 of the repository, opened by `gate-images-reproduce.yml` on 2026-12-16: the interface-standard,
swift and host images do not reproduce. Owner's standing decision: fix each cause where it arises.

**What happened.** A rebuild of the host context on a build machine, with the `SOURCE_DATE_EPOCH` the published
image's provenance named (1797557674), gave another image: of 21 layers, 15 were the same by `diff_id` and 6 were
not. A comparison of those six, file by file, found three causes:

1. `rewrite-timestamp` lowers a time later than `SOURCE_DATE_EPOCH` to it and leaves an earlier one as it is. The
   rebuild took the step that writes the package sources from its BuildKit's cache, from a build a week older than
   the epoch, so 286 of the 449 files of that layer kept that build's times.
2. The epoch was the time of a commit: the builder's commit's, and in a judgment the time of the tree's HEAD. An
   address names the context, so two commits that hold one context named one address and built it at two times.
3. Programs and the packages' scripts left in the layers what records the machine and the moment of the build: the
   machine id (`/etc/machine-id`, `/var/lib/dbus/machine-id`), fontconfig's caches and ldconfig's `aux-cache` in
   the packages' step; Go's telemetry under root's home in Go's; Node's compile cache under `/tmp`, named by a hash
   of the machine, in TypeScript's, whose `tsc` turns it on; Swift's `TemporaryDirectory.*` under `/tmp` in
   Swift's; and in the Python step 1,099 `.pyc` files, each stamped with the time pip wrote its source.

**D1 of this amendment: the epoch is the context's.** Each Containerfile declares `ARG SOURCE_DATE_EPOCH=<seconds>`
before its first stage: the time of the dated snapshot its packages are read at (2026-11-26 for host and swift,
2026-12-09 for interface-standard). The recipe reads it (`gate_image.py epoch`) and hands it to the build; no caller
gives one, and nothing reads a commit's time for a build. The recipe's `--epoch` is removed, and
`source_date_epoch` with it from the provenance the builder attests and from what `verified` reads of one: the
context's digest, which the address carries, names the epoch. The builder's check of an image it signed and did not
attest compares the image's time with the context's epoch. This supersedes what the second amendment says of the
epoch: a judgment's build at the time of its tree's HEAD, a tree with no commit ending 3, and the weekly rebuild's
epoch taken from the provenance.

**D2: the epoch is in the key of every step.** Every stage declares it again, bare, before it runs anything. A step a
builder's cache holds from a build of another epoch is then built again, and a step it holds from a build of this
one ran after this time, since the snapshot's date is past when it is written; so `rewrite-timestamp` lowers every
time such a step wrote to the epoch, whichever build ran it. The declaration puts the epoch in every instruction's
environment too, where Python compiles what pip installs by the hash of each source (`checked-hash`), not its time.

**D3: a build leaves none of its machine in a layer.** Every instruction of the stages an image is made of (the last
and each it is built on) runs with a tmpfs over `/tmp` and over root's home, so nothing a program keeps there for
its next run reaches a layer. A build that needs room for a tree of its own builds in a stage of its own, whose
result the image copies: GenMC moves into one, as the mesh SDKs and the Zenoh router were built. Every instruction
that installs packages runs `sce_apt_settle` (`apt_through_cache.sh`) after its last install: it gives a machine id
an install wrote one fixed value, and removes ldconfig's `aux-cache` and fontconfig's caches, which held the
build's inodes and times.

The registry's self-test holds D1 and D2 (`a-gate-image-takes-its-time-from-its-context`: the declarations, the
snapshot's date, the recipe's reading, and no caller handing a time) and D3
(`a-gate-image-keeps-no-state-of-its-build`: the tmpfs of every instruction of the image's stages, the settling
after every install, and the settling run over a root of its own).

**What it changes.** Every context changes, so every image has a new address. Since the second amendment the push
to main that lands this publishes them, and a judgment before that builds them where it runs; nothing is dispatched
by hand. No tree on main names the images at the old addresses, so the weekly rebuild compares the new ones, and
#2 to #4 are judged by its next run.

**Limits.**

- One machine id is every gate image's. Docker gives a container no id, so every container of an image shared the
  build's already; the empty file machine-id(5) asks of an image would end a program in libdbus, which aborts on
  an empty id.
- A BuildKit of another version may still lay the same inputs out in other bytes; that remains what the weekly
  rebuild checks (D4 of the second amendment), and a cause other than these three is found the same way.

## Alternatives

- **A lock file in the tree naming the published image by its digest, written by a publishing script.** It keeps a
  second record of what the context already determines, it must be committed with every context edit, and the script
  that writes it is a human push path with a personal credential and no attested provenance.
- **Building in the judgment when the registry has no image (ADR 0145 D2 as it stood).** The verdict waits on the
  package archive, each machine judges with its own build, and every lane holds a token that can move any tag. The
  second amendment of 2026-12-18 builds in the judgment again in a narrower form, and why it answers each of these
  is given there.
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
- **An epoch taken from the last commit that changed the context** (`git log -1 --format=%ct -- <context>`, the third
  amendment of 2026-12-18). It is a function of the history, not of the bytes the address names: a context edited
  and edited back, or rebased, gets another time under the same address, and a shallow checkout cannot read it. A
  time the context declares is in the bytes the address is the digest of.
- **Setting every file of a layer to the epoch, rather than lowering later times to it.** BuildKit's
  `rewrite-timestamp` only lowers, and a step that set every file's time itself would write every file it touched
  into its layer; declaring the epoch in every stage puts it in the key of every step, so a cached step's times are
  ones it lowers.
- **Verifying GitHub's attestation alone (`gh attestation verify`).** It names the workflow's own commit, not the
  commit and build context the image was built from, and needs GitHub's API at every judgment; the cosign provenance
  names the inputs and is verified from the registry and Sigstore alone.

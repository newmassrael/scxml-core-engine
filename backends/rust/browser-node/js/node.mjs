// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The page's half of a browser node (docs/adr/0117, D2): the shell of the platform's own parts
// around the module's client core. It carries an exchange with `fetch`, signs with an Ed25519
// key of the Web Cryptography API that cannot leave (D3), keeps what the node accepted in the
// page's store before the page is told so (D6), waits with the page's timers, and lets one page of
// the origin speak for all of them, by the node's Web Lock (D5). It decides nothing of the
// binding: every decision is the core's, which answers each input with the effects this module
// carries out (`sce_rust_mesh::https::browser`).
//
//   const node = await startNode({
//     settings: { base, own, server, verify, ... },   // as BrowserClient::start reads them;
//                                                      // `instance` for an instance of the open
//                                                      // machine `own`, whose id the page keeps
//     platform: pagePlatform(),                        // or the platform a host builds
//     Client,                                          // the module's class
//     onEvent: (event) => { ... },
//     machine,                                         // optional: the module's constructor of
//                                                      // the machine the node hosts
//   });
//   await node.accept(envelope);   // resolves once the store holds it
//
// An instance may act for a person (docs/adr/0117, the amendment of 2026-12-27): `person` of the
// settings says what the deployment does, "required" or "accepted". The page gives `startNode` what
// `takeRedirect()` answered, which it calls before any other script of its own; sends the person to
// the address `node.signIn()` answers, where nothing the node keeps depends on which tab does; and
// signs them out with `node.signOut()`. Nothing of a person's is shown before the server has answered
// for them since this node started, nor after their time.
//
// A node may host the machine its page is written against (D11): `machine(settings, seed, now)`
// makes it, the module's constructor of a `Machine` of one document (`kitMachine` in the kit),
// and the page that speaks runs it beside the core, as the machine's link. What the machine
// sends its server the node accepts, as a page's `accept`; what the node is told reaches the
// machine; a value it subscribes to is the node's subscription. The page reaches it through the
// port the node serves, `node.port()`, the `MachinePort` the page's surface binds to
// (`sce-codegen surface`): `raise`, `subscribe` (each snapshot) and `subscribeValue` (each
// value the node presents). Every page of the origin has the port; a page that does not speak
// hands what it raises to the page that does, and is told what that page's machine publishes.
//
// A page moves blobs (docs/adr/0153, D6) beside the node's exchanges, whether or not it speaks:
// `node.upload(file)` gives the server a `File` and answers the reference an event then carries;
// `node.download(reference).fetch()` answers the bytes of one as a `Blob`, and goes on where it stood
// when it is asked again after a cut; `node.release(handle)` ends the node's hold of one. Each takes a
// `signal`, by which the page bounds or stops it. It is refused as a `NodeRefused` whose `code` is
// `refused` (with the server's `status`, `retry_after_ms` and whether its key `proved` it),
// `unreachable`, `cut`, `changed` (the bytes are not the reference's), `unproved` (no answer of the
// server's says so), `unjoined` or `no-handle`.
//
// What a node publishes reaches every page of the origin that opened it:
//   { tell: "leading" }                       this page holds the lock and speaks (this page only)
//   { tell: "persisted", value }              whether the store is persistent (null: no manager)
//   { tell: "ready" | "restarted", peer }
//   { tell: "lost" | "interrupted" | "unauthenticated", peer, words }
//   { tell: "arrived", peer, envelope, mark } envelope a Uint8Array; report what was kept with
//                                             node.held(mark)
//   { tell: "carried", count }                the server holds that many more accepted envelopes
//   { tell: "refused", peer, envelope, status }
//                                             the server refused an accepted envelope for good, by
//                                             a status asking again does not change; the store
//                                             let it go, and no page carries it again
//   { tell: "expired", peer, envelope }       the deadline of an accepted request passed before the
//                                             server took it in; the store let it go, and no page
//                                             carries it again
//   { tell: "joined", incarnation }           an instance: the store took this incarnation, under
//                                             which what the node keeps is kept from now on
//   { tell: "fenced", peer, envelopes, values }
//                                             an instance: its server ended the incarnation the
//                                             store held; the store let go of it and of what was
//                                             accepted under it, these envelopes, whose outcome is
//                                             unknown (D6), and of what it presented of these
//                                             values, which the page drops; the node joins anew
//   { tell: "notified", peer, value, data }   an instance: the value `value` it subscribed to is
//                                             now `data` (ADR 0152, D6), told once the store kept
//                                             it with the cursor it moved (D7); and, as the node
//                                             speaks, each value the store kept, as it kept it
//   { tell: "unsubscribed", peer, value, words }
//                                             an instance: its subscription to `value` ended, by
//                                             the reason `words`, told once the store let it go
//
// and of the person behind an instance:
//   { tell: "person_needed", peer }           nobody is joined for until the page asks (`signIn`)
//   { tell: "signed_in", peer, incarnation, for_ms }
//                                             the server answers for the person, for `for_ms` more
//                                             by the page's clock; null where that clock had their
//                                             time over and the server does not
//   { tell: "cancelled" | "not_signed_in", peer, error }
//                                             the person came back without a code: they declined,
//                                             or for the reason `error` names (RFC 6749, 4.1.2.1)
//   { tell: "stale", peer }                   the page was returned to by no trip that stands (this
//                                             page only)
//   { tell: "proof_refused" | "not_fresh" | "offer_ended", peer }
//                                             the server refused the proof; it was of an older
//                                             authentication than was asked for; or it came too late
//   { tell: "provider_away", peer }           the server cannot have the proof judged now, and is
//                                             asked again
//   { tell: "person_ended", peer, by, envelopes, values }
//                                             the person's time is over, by the word of the
//                                             "server", of the "clock" of the page or of the next
//                                             person's "confirmation": what the store let go of, as
//                                             in `fenced`. The machine told its last snapshot
//                                             before, and the port gives null
//   { tell: "signed_out", peer, envelopes, values }
//                                             they signed out, the same way
//
// The lock is a convenience of one storage bucket and no fence (D5): a page may go on as the node
// after another took the lock, and what must be one is therefore the store's, each changed in one
// transaction of it: the outbox, numbered by the store, from which the page that speaks takes
// what any page accepted; and, for an instance, the nonce of its join, drawn by whichever page
// keeps it first, so that two pages that join are offered one incarnation, and the incarnation,
// written only where the store holds none and waits on the join its offer answers, so that a page
// that did not notice does not bring back one that ended; and the number of each request, given
// within the incarnation from one in the transaction that accepts it, which accepts nothing while
// the store holds no incarnation (BrowserNode.tla's `PAccept` and `PTake`). What was accepted is
// kept under the incarnation, and a fence deletes it with the incarnation (D6). Two pages that
// both speak carry an accepted envelope twice, which the receiver's window drops (SCE_MESH.md
// section 10.5), and lose nothing but time.

/** Why a node was not started or an input was not taken: `code` names the refusal. */
export class NodeRefused extends Error {
  constructor(code, message) {
    super(message);
    this.name = "NodeRefused";
    this.code = code;
  }
}

/** The algorithm of the node's key (D3): WebCrypto's Ed25519, and no other. */
const KEY_ALGORITHM = { name: "Ed25519" };

/**
 * The platform of the page this module runs in, from its own globals: a secure context, its
 * origin, and the parts the node is made of. A page without one of them is refused by name.
 */
export function pagePlatform(scope = globalThis) {
  if (!scope.isSecureContext) {
    throw new NodeRefused("secure-context", "a browser node runs only in a secure context");
  }
  for (const [part, present] of [
    ["web-locks", scope.navigator?.locks],
    ["indexeddb", scope.indexedDB],
    ["broadcast-channel", scope.BroadcastChannel],
    ["webcrypto", scope.crypto?.subtle],
  ]) {
    if (!present) {
      throw new NodeRefused(part, `this page has no ${part}, which a browser node is made of`);
    }
  }
  return {
    origin: scope.location.origin,
    fetch: scope.fetch.bind(scope),
    // D9: the binding is to the origin that served the page, and the platform holds it there:
    // a request to another origin is refused by `fetch` itself, and no credential of the page's
    // and no cached answer goes with an exchange.
    fetchInit: { mode: "same-origin", credentials: "same-origin", cache: "no-store" },
    crypto: scope.crypto,
    locks: scope.navigator.locks,
    storage: scope.navigator.storage,
    openStore: (name) => openIndexedDbStore(scope.indexedDB, name),
    BroadcastChannel: scope.BroadcastChannel,
    setTimeout: scope.setTimeout.bind(scope),
    clearTimeout: scope.clearTimeout.bind(scope),
    now: () => Date.now(),
  };
}

/**
 * Start a node of `settings` on `platform`; it speaks once it holds the node's lock. With
 * `machine`, the module's constructor of the machine the node hosts (D11), it runs that machine
 * as it speaks and serves it to the page by `node.port()`. `redirect` is what `takeRedirect()`
 * answered as the page was loaded.
 */
export async function startNode({ settings, platform, Client, onEvent, machine = null, redirect = null }) {
  const node = new BrowserNode(settings, platform, Client, onEvent, machine);
  await node.open(redirect);
  return node;
}

/**
 * What a person who comes back from their identity provider brings, for `startNode`, or null where
 * nobody does (docs/adr/0117, point 4 of the amendment of 2026-12-27). A page calls it before any
 * other script of its own: once it answers, the address and the entry of the history are without
 * the query that held the code. The provider's `error_description` is text of whoever made the
 * address, and is dropped with it.
 */
export function takeRedirect(scope = globalThis) {
  const { location, history } = scope;
  const query = new URLSearchParams(location.search);
  const state = query.get("state");
  const code = query.get("code");
  const error = query.get("error");
  if (state === null || (code === null && error === null)) return null;
  history.replaceState(history.state, "", location.pathname + location.hash);
  return error === null ? { state, code, iss: query.get("iss") } : { state, error };
}

// ── The store (D6): IndexedDB, each write one transaction of durability `strict` ──────────────

const STORE_VERSION = 2;
const STRICT = { durability: "strict" };

/** The key of the membership's one row, and what a store that holds none holds. */
const JOIN = "join";
/** The key of the one row of what an instance holds of its subscriptions (ADR 0152, D7). */
const HELD = "held";
const NO_MEMBERSHIP = Object.freeze({
  incarnation: null,
  nonce: null,
  next: 1,
  // Of the person behind the incarnation (docs/adr/0117, the amendment of 2026-12-27): whether a
  // proof confirmed it, until when they stand by the page's clock and for how long a proof is good,
  // where the provider signs them out, and whether the last one here signed out.
  person: false,
  until: null,
  person_ms: null,
  logout: null,
  left: false,
  // The trip of whoever is to stand next (point 2), `null` while there is none.
  proving: null,
});

/** What the row `row` of the membership holds; an older one, and none, lack what they do not say. */
export function membershipOf(row) {
  return { ...NO_MEMBERSHIP, ...row };
}

/** `held` without its incarnation, and without the person behind it. */
function withoutIncarnation(held) {
  const { proving, left } = held;
  return { ...NO_MEMBERSHIP, proving, left };
}

/**
 * The changes of an instance's membership, each made in one transaction of the store
 * (`change(step)`), which hands it what the store holds and how many envelopes it accepted under the
 * incarnation that the server does not hold yet. A step answers what it did, `answer`; the
 * membership from now on, `membership`, where it changes it; and `letsGo` where what was kept under
 * the incarnation held before goes with it (D6). It waits for nothing and keeps nothing itself, so
 * every store of a node, the kit's in memory too, makes the same change.
 */
export const steps = Object.freeze({
  /** PNonce: the nonce of a join is kept where the store holds neither an incarnation nor one. */
  nonce: (nonce) => (held) =>
    held.incarnation === null && held.nonce === null
      ? { answer: true, membership: { ...held, nonce } }
      : { answer: false },

  /**
   * PTake: an offer is kept where the store holds no incarnation and waits on the join of
   * `nonce`, and the requests of the incarnation are numbered from one.
   */
  offer: (incarnation, nonce) => (held) =>
    held.incarnation === null && held.nonce === nonce
      ? { answer: true, membership: { ...withoutIncarnation(held), incarnation } }
      : { answer: false },

  /**
   * PFenced and D6: a fence lets go of the incarnation where the store holds it, with what was
   * accepted under it. The answer says whether it acted for a person, and is `null` where the store
   * holds another.
   */
  fenced: (incarnation) => (held) =>
    held.incarnation === incarnation
      ? { answer: { person: held.person }, membership: withoutIncarnation(held), letsGo: true }
      : { answer: null },

  // ── The trip of a person (docs/formal/BrowserPerson.tla), each step a row of point 2 ──

  /**
   * *ask*: the trip whose address is good for whoever asks at `now`, or a new one, which waits on the
   * join of `nonce`; `null` where a new one is needed and `login`, what a person signs in with, was
   * not given. One whose code waits for its answer comes first, one whose offer's time is over is
   * replaced, and so is one that asks for no new authentication where one is asked now: by the page
   * (`fresh`), or since the last person here signed out. After a refusal the offer has another
   * `state` and another `verifier`.
   */
  ask:
    ({ nonce, state, verifier, fresh, now, login }) =>
    (held) => {
      const asked = fresh || held.left;
      const trip = held.proving;
      if (trip !== null) {
        if (trip.code !== null) return { answer: trip };
        const over = trip.offered_ms !== null && now >= trip.offered_ms + trip.login.offer_ms;
        if (!over && (trip.fresh || !asked)) {
          if (trip.incarnation === null || trip.state !== null) return { answer: trip };
          const again = { ...trip, state, verifier };
          return { answer: again, membership: { ...held, proving: again } };
        }
      }
      if (login === null) return { answer: null };
      const made = {
        nonce,
        fresh: asked,
        login,
        incarnation: null,
        challenge: null,
        offered_ms: null,
        state: null,
        verifier: null,
        code: null,
        iss: null,
        proved_ms: null,
      };
      return { answer: made, membership: { ...held, proving: made } };
    },

  /** *offered*: the server offered `incarnation` to the join of `nonce` the trip waits on. */
  offered:
    ({ nonce, incarnation, challenge, state, verifier, now }) =>
    (held) => {
      const trip = held.proving;
      if (trip === null || trip.incarnation !== null || trip.nonce !== nonce) return { answer: false };
      const proving = { ...trip, incarnation, challenge, state, verifier, offered_ms: now };
      return { answer: true, membership: { ...held, proving } };
    },

  /**
   * *returned*: a person came back at `now` with `state`, which is spent, and with `code`, or with
   * none, which keeps the offer. The answer is whether the trip is the one they left on.
   */
  returned:
    ({ state, code, iss, now }) =>
    (held) => {
      const trip = held.proving;
      if (trip === null || trip.state === null || trip.state !== state) return { answer: false };
      const proving =
        code === null
          ? { ...trip, state: null, verifier: null }
          : { ...trip, state: null, code, iss, proved_ms: now };
      return { answer: true, membership: { ...held, proving } };
    },

  /**
   * *confirmed*: the server took the proof made for `incarnation`: it is the store's from now on,
   * and what was kept under the one before goes. The answer is the person's incarnation as it stands
   * and the one before, `null` where there was none; and `null` where the trip is of no such
   * incarnation, as after a sign-out.
   */
  confirmed: (incarnation) => (held) => {
    const trip = held.proving;
    if (trip === null || trip.incarnation !== incarnation) return { answer: null };
    const { person_ms, logout } = trip.login;
    const membership = {
      ...NO_MEMBERSHIP,
      incarnation,
      person: true,
      until: trip.proved_ms + person_ms,
      person_ms,
      logout,
    };
    const before = held.incarnation === null ? null : { person: held.person };
    return { answer: { before }, membership, letsGo: true };
  },

  /** *refused*: the proof of `incarnation` was; the offer stands for another. */
  refused: (incarnation) => (held) => {
    const trip = held.proving;
    if (trip === null || trip.incarnation !== incarnation) return { answer: false };
    const spent = { state: null, verifier: null, code: null, iss: null, proved_ms: null };
    return { answer: true, membership: { ...held, proving: { ...trip, ...spent } } };
  },

  /** *ended*: the offer of `incarnation` is over. */
  ended: (incarnation) => (held) =>
    held.proving !== null && held.proving.incarnation === incarnation
      ? { answer: true, membership: { ...held, proving: null } }
      : { answer: false },

  /**
   * Point 9: a person signs out. Refused, `uncarried` saying how many, where the server does not
   * hold everything the store accepted and `discard` does not say that it may go; and nothing is
   * done, `null`, where neither a person nor a trip stands. Otherwise the answer says which
   * incarnations are to be given up, the one that stands and one whose proof is out, and where the
   * provider signs the person out.
   */
  signedOut:
    ({ discard }) =>
    (held, uncarried) => {
      const trip = held.proving;
      if (!held.person && trip === null) return { answer: null };
      if (uncarried > 0 && !discard) return { answer: { uncarried } };
      const proved = trip !== null && trip.code !== null ? trip.incarnation : null;
      const incarnations = [held.incarnation, proved].filter((each) => each !== null);
      const membership = { ...NO_MEMBERSHIP, left: true };
      return { answer: { uncarried: 0, incarnations, logout: held.logout }, membership, letsGo: true };
    },
});

/**
 * What is held of the subscriptions once `held` and `changes` are kept under `incarnation` (ADR
 * 0152, D7), over `row`, what was kept before: what it presented is carried over from a row of the
 * same incarnation alone, and each change, `[value, data]`, presents `data` or, when it is null,
 * nothing more of `value`.
 */
export function heldWith(row, incarnation, held, changes) {
  const presented = row && row.incarnation === incarnation ? { ...row.presented } : {};
  for (const [value, data] of changes) {
    if (data === null) delete presented[value];
    else presented[value] = data;
  }
  return { incarnation, held, presented };
}

/**
 * What `restored`, a store's `restored()`, kept presented of the values under the incarnation it
 * holds; `null` where it kept none under it.
 */
function presentedOf(restored) {
  const values = restored?.values;
  if (!values || values.incarnation !== restored.membership.incarnation) return null;
  return values.presented;
}

function requested(request) {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

function finished(transaction) {
  return new Promise((resolve, reject) => {
    transaction.oncomplete = () => resolve();
    transaction.onerror = () => reject(transaction.error);
    transaction.onabort = () =>
      reject(transaction.error ?? new DOMException("the transaction was aborted", "AbortError"));
  });
}

/**
 * The node's store in the IndexedDB database `name`: its key pair, kept as the platform's
 * `CryptoKey`s; the outbox of what the node accepted, numbered by the store, each with the
 * incarnation the store held when it was accepted and its number within it; an instance's
 * membership (`membershipOf`): the incarnation it took, the next number of a request within it and
 * the nonce of the join it waits on (D5), each `null` for none, an incarnation the text of its
 * digits, and the person behind it with the trip of the next one; and what it holds of its
 * subscriptions (ADR 0152, D7), under the incarnation the store held when it was kept: the text of
 * the core's holding and the data it presented of each value. Every write is one transaction,
 * completed with durability `strict` before it resolves.
 */
export async function openIndexedDbStore(factory, name) {
  const opening = factory.open(name, STORE_VERSION);
  opening.onupgradeneeded = (event) => {
    const db = opening.result;
    if (!db.objectStoreNames.contains("key")) db.createObjectStore("key");
    if (!db.objectStoreNames.contains("outbox")) db.createObjectStore("outbox", { autoIncrement: true });
    if (!db.objectStoreNames.contains("membership")) db.createObjectStore("membership");
    if (!db.objectStoreNames.contains("values")) db.createObjectStore("values");
    // The first version kept an accepted envelope as its bytes alone, of a node that was no
    // instance: each is kept under no incarnation.
    if (event.oldVersion === 1) {
      const cursor = opening.transaction.objectStore("outbox").openCursor();
      cursor.onsuccess = () => {
        const at = cursor.result;
        if (!at) return;
        at.update({ bytes: new Uint8Array(at.value), incarnation: null });
        at.continue();
      };
    }
  };
  const db = await requested(opening);
  /** The membership `membership` holds, read in the transaction it belongs to, then `then`. */
  const readMembership = (membership, then) => {
    const reading = membership.get(JOIN);
    reading.onsuccess = () => then(membershipOf(reading.result));
  };
  return {
    async key() {
      const transaction = db.transaction("key", "readonly");
      const done = finished(transaction);
      const pair = await requested(transaction.objectStore("key").get("pair"));
      await done;
      return pair;
    },
    // The pair stored first is the node's: one page's write, or another's that came before it.
    async keepKey(pair) {
      const transaction = db.transaction("key", "readwrite", STRICT);
      const done = finished(transaction);
      const keys = transaction.objectStore("key");
      let kept;
      const reading = keys.get("pair");
      reading.onsuccess = () => {
        kept = reading.result;
        if (kept === undefined) {
          keys.put(pair, "pair");
          kept = pair;
        }
      };
      await done;
      return kept;
    },
    // The outbox's number of what it keeps, or null where it keeps nothing. An instance's request
    // (`numbered` given) is PAccept: kept only while the store holds an incarnation, under it, and
    // numbered within it by the store, `numbered(bytes, n)` writing the number into the envelope,
    // in the transaction that reads the incarnation and its next number; and under a person's only
    // where it is `standing`, the one the server answered for. Another node's is kept as it is.
    async accept(envelope, numbered = null, standing = null) {
      const transaction = db.transaction(["membership", "outbox"], "readwrite", STRICT);
      const done = finished(transaction);
      const membership = transaction.objectStore("membership");
      let number = null;
      let failure = null;
      readMembership(membership, (held) => {
        let row = { bytes: envelope, incarnation: null, sequence: null };
        if (numbered !== null) {
          if (held.incarnation === null || (held.person && held.incarnation !== standing)) return;
          const { next } = held;
          let stamped;
          try {
            stamped = numbered(envelope, next);
          } catch (error) {
            failure = error;
            transaction.abort();
            return;
          }
          row = { bytes: envelope, incarnation: held.incarnation, sequence: null };
          if (stamped !== undefined) {
            row = { bytes: stamped, incarnation: held.incarnation, sequence: next };
            membership.put({ ...held, next: next + 1 }, JOIN);
          }
        }
        const adding = transaction.objectStore("outbox").add(row);
        adding.onsuccess = () => {
          number = adding.result;
        };
      });
      try {
        await done;
      } catch (error) {
        throw failure ?? error;
      }
      return number;
    },
    async outbox() {
      const transaction = db.transaction("outbox", "readonly");
      const done = finished(transaction);
      const entries = [];
      const cursor = transaction.objectStore("outbox").openCursor();
      cursor.onsuccess = () => {
        const at = cursor.result;
        if (!at) return;
        entries.push({
          number: at.key,
          bytes: new Uint8Array(at.value.bytes),
          incarnation: at.value.incarnation,
          sequence: at.value.sequence ?? null,
        });
        at.continue();
      };
      await done;
      return entries;
    },
    async membership() {
      const transaction = db.transaction("membership", "readonly");
      const done = finished(transaction);
      let kept;
      readMembership(transaction.objectStore("membership"), (held) => {
        kept = held;
      });
      await done;
      return { ...kept };
    },
    // The membership and what is held of the subscriptions, read together.
    async restored() {
      const transaction = db.transaction(["membership", "values"], "readonly");
      const done = finished(transaction);
      let membership;
      let values;
      readMembership(transaction.objectStore("membership"), (held) => {
        membership = held;
      });
      const reading = transaction.objectStore("values").get(HELD);
      reading.onsuccess = () => {
        values = reading.result ?? null;
      };
      await done;
      return { membership: { ...membership }, values };
    },
    // D7: what the core holds of its subscriptions, with `changes` to what was presented of the
    // values (each `[value, data]`, `data` null for a subscription that ended), kept under the
    // incarnation the store holds, in the transaction that reads it; nothing is kept while it
    // holds none, as nothing is accepted (PAccept).
    async keepValues(held, changes) {
      const transaction = db.transaction(["membership", "values"], "readwrite", STRICT);
      const done = finished(transaction);
      const values = transaction.objectStore("values");
      readMembership(transaction.objectStore("membership"), ({ incarnation }) => {
        if (incarnation === null) return;
        const reading = values.get(HELD);
        reading.onsuccess = () => {
          values.put(heldWith(reading.result, incarnation, held, changes), HELD);
        };
      });
      await done;
    },
    // Make the change `step` of the membership (`steps`) in one transaction. What the store holds
    // after it, `kept`; what it answered, `answer`; and what went with the incarnation it let go
    // of: the envelopes accepted under it, `dropped`, and the names of the values it presented.
    async change(step) {
      const transaction = db.transaction(["membership", "outbox", "values"], "readwrite", STRICT);
      const done = finished(transaction);
      const membership = transaction.objectStore("membership");
      const outbox = transaction.objectStore("outbox");
      const presented = transaction.objectStore("values");
      const changed = { kept: null, answer: null, dropped: [], values: [] };
      let failure = null;
      readMembership(membership, (held) => {
        const under = [];
        const cursor = outbox.openCursor();
        cursor.onsuccess = () => {
          const at = cursor.result;
          if (at) {
            if (at.value.incarnation === held.incarnation) {
              under.push({ number: at.key, bytes: new Uint8Array(at.value.bytes) });
            }
            at.continue();
            return;
          }
          let made;
          try {
            made = step(held, under.length);
          } catch (error) {
            failure = error;
            transaction.abort();
            return;
          }
          changed.answer = made.answer;
          changed.kept = made.membership ?? held;
          if (made.membership) membership.put(made.membership, JOIN);
          if (!made.letsGo || held.incarnation === null) return;
          changed.dropped = under;
          for (const { number } of under) outbox.delete(number);
          const reading = presented.get(HELD);
          reading.onsuccess = () => {
            if (reading.result?.incarnation !== held.incarnation) return;
            changed.values = Object.keys(reading.result.presented);
            presented.delete(HELD);
          };
        };
      });
      try {
        await done;
      } catch (error) {
        throw failure ?? error;
      }
      return changed;
    },
    async release(numbers) {
      if (numbers.length === 0) return;
      const transaction = db.transaction("outbox", "readwrite", STRICT);
      const done = finished(transaction);
      const outbox = transaction.objectStore("outbox");
      for (const number of numbers) outbox.delete(number);
      await done;
    },
    close() {
      db.close();
    },
  };
}

// ── Bytes as the module writes them ─────────────────────────────────────────────────────────────

export function toBase64(bytes) {
  let text = "";
  for (let at = 0; at < bytes.length; at += 0x8000) {
    text += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
  }
  return btoa(text);
}

export function fromBase64(text) {
  const binary = atob(text);
  const bytes = new Uint8Array(binary.length);
  for (let at = 0; at < binary.length; at += 1) bytes[at] = binary.charCodeAt(at);
  return bytes;
}

function sameBytes(a, b) {
  if (a.length !== b.length) return false;
  for (let at = 0; at < a.length; at += 1) if (a[at] !== b[at]) return false;
  return true;
}

/** `bytes` as base64url without padding (RFC 4648, section 5). */
function toBase64Url(bytes) {
  return toBase64(bytes).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

// ── A person's trip to their identity provider (the amendment of 2026-12-27) ────────────────────

/** What the core reads of the membership `held`: nothing of the trip, which is the shell's. */
function keptOf({ incarnation, nonce, person }) {
  return { incarnation, nonce, person };
}

/** Whether `text` is an address a person can be sent to. */
function isWebAddress(text) {
  try {
    return ["https:", "http:"].includes(new URL(text).protocol);
  } catch {
    return false;
  }
}

/**
 * What the server answered of how a person signs in, `answer`, as the trip keeps it; or null where
 * it is not that.
 */
function signInOf(answer) {
  const { authorization_endpoint, parameters, offer_ms, person_ms, logout } = answer ?? {};
  const known =
    isWebAddress(authorization_endpoint) &&
    parameters !== null &&
    typeof parameters === "object" &&
    Object.values(parameters).every((value) => typeof value === "string") &&
    Number.isFinite(offer_ms) &&
    Number.isFinite(person_ms) &&
    (logout === null || isWebAddress(logout));
  return known ? { authorization_endpoint, parameters, offer_ms, person_ms, logout } : null;
}

/**
 * The address the person of `trip`, whose offer the server made, is sent to: what the server gave of
 * the provider, and what is this trip's: the offer's challenge as the `nonce`, `state`, the
 * challenge of the verifier (RFC 7636, section 4.2), and where a new authentication is asked for,
 * the two parameters that ask for it (OpenID Connect Core 1.0, section 3.1.2.1).
 */
async function addressOf(trip, subtle) {
  const address = new URL(trip.login.authorization_endpoint);
  const digest = await subtle.digest("SHA-256", new TextEncoder().encode(trip.verifier));
  const parameters = {
    ...trip.login.parameters,
    nonce: trip.challenge,
    state: trip.state,
    code_challenge: toBase64Url(new Uint8Array(digest)),
    ...(trip.fresh ? { prompt: "login", max_age: "0" } : {}),
  };
  for (const [name, value] of Object.entries(parameters)) address.searchParams.set(name, value);
  return address.href;
}

/** The bytes the server reads of the code `trip` came back with (docs/adr/0116). */
function proofOf({ code, verifier, iss }) {
  const proof = { code, code_verifier: verifier, ...(iss === null ? {} : { iss }) };
  return new TextEncoder().encode(JSON.stringify(proof));
}

/** The tells that say what became of a proof. */
const OUTCOMES = ["signed_in", "proof_refused", "not_fresh", "offer_ended", "signed_out"];

/** The longest a page waits for its clock to be read again while a person stands, since a device
 * that slept wakes with its timers late. */
const CLOCK_MS = 10_000;

/** How long after a person's time a page that does not speak waits for the page that does. */
const SPEAKS_MS = 2_000;

/** How long a node that closes waits for the leave of whoever signed out. */
const LEAVES_MS = 2_000;

// ── The key (D3) ────────────────────────────────────────────────────────────────────────────────

/**
 * The node's key pair: the one its store holds, or one made now, not extractable, and kept unless
 * another page kept one first. A platform without Ed25519 is refused by name: a key in the page's
 * own memory could leave it, and the node does not fall back to one.
 */
async function nodeKey(platform, store) {
  let pair = await store.key();
  if (pair === undefined) {
    let made;
    try {
      made = await platform.crypto.subtle.generateKey(KEY_ALGORITHM, false, ["sign", "verify"]);
    } catch (error) {
      if (error?.name === "NotSupportedError") {
        throw new NodeRefused(
          "ed25519",
          "this platform's Web Cryptography API makes no Ed25519 key, and a browser node does " +
            "not keep a key the page's own memory holds",
        );
      }
      throw error;
    }
    pair = await store.keepKey(made);
  }
  if (pair.privateKey.extractable) {
    throw new NodeRefused("extractable", "the node's stored key can leave the platform");
  }
  return pair;
}

// ── Blobs (docs/adr/0153, D6) ───────────────────────────────────────────────────────────────────

/** Hand `take` each piece `reader` reads, to the end, unless `stop` is aborted or `take` throws. */
async function eachPiece(reader, stop, take) {
  const giveUp = () => reader.cancel(stop.reason).catch(() => {});
  stop.addEventListener("abort", giveUp, { once: true });
  try {
    for (;;) {
      stop.throwIfAborted();
      const { done, value } = await reader.read();
      stop.throwIfAborted();
      if (done) return;
      take(value);
    }
  } finally {
    stop.removeEventListener("abort", giveUp);
    // What was not read is not waited for.
    giveUp();
  }
}

/** Why a transfer came to nothing, as the module told it. */
function transferRefused({ failed, words, status, retry_after_ms, proved }) {
  const refused = new NodeRefused(failed, words);
  return failed === "refused" ? Object.assign(refused, { status, retry_after_ms, proved }) : refused;
}

/**
 * A download of one blob (`node.download`), over as many answers as it takes. What it took is kept
 * as the platform's `Blob`s and not in the page's own memory.
 */
class BlobDownload {
  #transfer;
  #carry;
  #parts = [];
  #at = 0;
  #blob = null;
  #going = false;

  constructor(transfer, carry) {
    this.#transfer = transfer;
    this.#carry = carry;
  }

  /** How many bytes are here. */
  get at() {
    return this.#at;
  }

  /**
   * The blob, once every byte is here and they are the reference's: until then none is shown. Refused
   * as `cut`, `unreachable` or `refused`, it may be asked again, and asks the server for what is not
   * here yet; refused as `changed`, it is over. The type of the `Blob` is of bytes nobody knows: what a
   * reference says they are is its sender's word, which a page that shows them judges.
   */
  async fetch({ signal = null } = {}) {
    if (this.#blob !== null) return this.#blob;
    if (this.#going) throw new NodeRefused("busy", "the download is under way");
    this.#going = true;
    try {
      await this.#carry(this.#transfer, signal, (bytes) => this.#parts.push(bytes));
      this.#blob = new Blob(this.#parts, { type: "application/octet-stream" });
      this.#at = this.#blob.size;
      this.#parts = [];
      this.#transfer.free();
      return this.#blob;
    } catch (error) {
      this.#at = this.#transfer.at();
      if (error instanceof NodeRefused && error.code === "changed") this.#parts = [];
      throw error;
    } finally {
      this.#going = false;
    }
  }
}

// ── The node ────────────────────────────────────────────────────────────────────────────────────

const LANES = ["poll", "send"];

class BrowserNode {
  #settings;
  #platform;
  #Client;
  #listeners = new Set();
  #store = null;
  #key = null;
  #channel = null;
  #names;
  #client = null;
  #lanes = new Map();
  /** What the core was given, by the store's number, until its server holds it. */
  #given = new Map();
  /** The inputs the core is given, one at a time, each step's effects before the next's. */
  #inputs = [];
  #stepping = false;
  /** Reads of the outbox and its releases, one at a time. */
  #storeWork = Promise.resolve();
  #release = null;
  #lockRequest = null;
  #lockHeld = null;
  #closed = false;
  #stopping = false;
  #lanesOver = null;
  /**
   * What the core told of the values in the step being taken, each an event and the change it
   * makes to what was presented: published once the store kept them with the holding they moved
   * (ADR 0152, D7).
   */
  #presenting = [];
  /**
   * The machine the node hosts (D11): its constructor, the machine as this page speaks, its
   * inputs one at a time, each step's effects before the next's, and its one timer.
   */
  #makeMachine;
  #machine = null;
  #machineInputs = [];
  #machineStepping = false;
  #machineTimer = null;
  /** The machine's person is over: what it sends as it is told so goes nowhere. */
  #ending = false;
  /** Whether the core has the link to its server ready, which a machine that starts later is told. */
  #ready = false;
  /** What the machine sent its server, oldest first, until the store accepted it; the work that
   * hands it over, while there is any; and whether that was asked for since it handed the last. */
  #outgoing = { envelopes: [], sending: null, asked: false };
  /** The machine's last snapshot, its JSON text, and the listeners of the page's port. */
  #snapshot = null;
  #snapshotListeners = new Set();
  /** The data of each value the node presents, its JSON text, and the listeners of each. */
  #values = new Map();
  #valueListeners = new Map();
  /**
   * The person whose values this page shows (docs/adr/0117, the amendment of 2026-12-27): the
   * incarnation the server answered for since the node that speaks started, and until when by this
   * page's clock, `null` where that clock was wrong; `null` while there is none.
   */
  #standing = null;
  #standingTimer = null;
  /** Whether the page is to ask for a person, which one that opens is told. */
  #needed = false;
  /** Until when the person of the store's incarnation stands, and for how long a proof is good. */
  #person = { until: null, person_ms: null };
  /** What this page waits to be told, each a test of an event with whom to tell. */
  #waiters = new Set();
  /** Whether this page asked the one that speaks what it shows, and has not heard. */
  #asking = false;
  /** The last sign-out this page told, which is told once whoever says it. */
  #signedOut = null;
  /** What gives up each transfer of a blob this page makes now. */
  #transfers = new Set();

  leading = false;
  persisted = null;

  constructor(settings, platform, Client, onEvent, machine = null) {
    this.#settings = settings;
    this.#platform = platform;
    this.#Client = Client;
    this.#makeMachine = machine;
    if (onEvent) this.#listeners.add(onEvent);
    // The node's name: what its lock, its store and its channel are named by, one per pair of a
    // server and a machine, and per instance of an open machine.
    const node =
      settings.instance === undefined
        ? `sce-node/${settings.server}/${settings.own}`
        : `sce-node/${settings.server}/${settings.own}/${settings.instance}`;
    this.#names = { lock: node, store: node, channel: node };
  }

  /** Listen to what the node publishes; answers a function that stops listening. */
  on(listener) {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  }

  async open(redirect = null) {
    const platform = this.#platform;
    this.#store = await platform.openStore(this.#names.store);
    try {
      this.#key = await nodeKey(platform, this.#store);
    } catch (error) {
      this.#store.close();
      throw error;
    }
    const publicKey = new Uint8Array(await platform.crypto.subtle.exportKey("raw", this.#key.publicKey));
    this.#settings = {
      ...this.#settings,
      origin: platform.origin,
      public_key: toBase64Url(publicKey),
      durable: true,
    };
    // The settings are the module's to judge, here as they will be when this page speaks: a page
    // whose settings the core refuses is refused at once, whichever page speaks.
    try {
      this.#makeClient(NO_MEMBERSHIP).free();
    } catch (error) {
      this.#store.close();
      throw new NodeRefused("settings", String(error?.message ?? error));
    }
    // D11: so are they the machine's, which reads the server, the instance and the values the
    // node subscribes to from them.
    if (this.#makeMachine) {
      try {
        this.#newMachine().free();
      } catch (error) {
        this.#store.close();
        throw new NodeRefused("machine", String(error?.message ?? error));
      }
    }
    this.persisted = await persistedNow(platform.storage);
    this.#channel = new platform.BroadcastChannel(this.#names.channel);
    this.#channel.onmessage = (message) => this.#heard(message.data);
    // Before the lock, so that the page that speaks, this one or another, finds the code as it reads
    // the trip.
    if (redirect !== null) await this.#returned(redirect);
    // Whatever the page that speaks shows, this one does too.
    this.#asking = true;
    this.#channel.postMessage({ kind: "who" });
    // D5: the page that holds the exclusive lock of the node's name is the node; the others wait
    // for it in the lock's queue, and one of them takes it when this page ends.
    this.#lockRequest = new AbortController();
    this.#lockHeld = platform.locks
      .request(
        this.#names.lock,
        { mode: "exclusive", signal: this.#lockRequest.signal },
        () => this.#lead(),
      )
      .catch((error) => {
        if (error?.name !== "AbortError") console.error("the node's lock was not granted", error);
      });
  }

  /**
   * Keep `envelope` in the store, and resolve with the number the store gave it once the write is
   * complete: only then is it accepted (D6). The page that speaks carries it. An instance's store
   * accepts only while it holds an incarnation, and numbers the request within it (D5,
   * BrowserNode.tla's `PAccept`): before the node publishes `joined`, or after a `fenced`, the
   * request is refused, nothing of it is kept, and the page hands it again once it is joined.
   * Under a person's incarnation it is refused the same way until `signed_in`.
   */
  async accept(envelope) {
    if (this.#closed) throw new NodeRefused("closed", "the node was closed");
    const numbered =
      this.#settings.instance === undefined ? null : (bytes, n) => this.#Client.numbered(bytes, n);
    this.#watch();
    const standing = this.#standing?.over === false ? this.#standing.incarnation : null;
    const number = await this.#store.accept(Uint8Array.from(envelope), numbered, standing);
    if (number === null) {
      throw new NodeRefused(
        "unjoined",
        "an instance's store holds no incarnation, or a person's the server did not answer for " +
          "since the node started, and accepts nothing until the node is joined",
      );
    }
    if (this.leading) this.#pull();
    else this.#channel.postMessage({ kind: "accepted" });
    return number;
  }

  /** The page's store holds what arrived up to `mark`, the mark of an `arrived` event. */
  held(mark) {
    if (this.#closed) return;
    if (this.leading && this.#client) this.#step(() => this.#client.held(JSON.stringify(mark)));
    else this.#channel.postMessage({ kind: "held", mark });
  }

  /**
   * Subscribe to the value `value` of the server, of the session `sessionKey` where its publisher
   * keys its sessions by a field of the subscribe's data (ADR 0152, D6). What the subscription
   * presents is published as `notified`. A page that does not speak hands it to the page that
   * does, as it hands what it held.
   */
  subscribe(value, sessionKey = null) {
    this.#subscribe(value, sessionKey, false);
  }

  /** End the subscription to the value `value` of the session `sessionKey` (ADR 0152, D6). */
  unsubscribe(value, sessionKey = null) {
    this.#subscribe(value, sessionKey, true);
  }

  #subscribe(value, sessionKey, ends) {
    if (this.#closed) throw new NodeRefused("closed", "the node was closed");
    if (!(this.#settings.subscribed ?? []).some((listed) => listed.value === value)) {
      throw new NodeRefused(
        "not-subscribable",
        `the binding to ${this.#settings.server} carries no subscription to ${value}`,
      );
    }
    if (this.leading && this.#client) this.#step(() => this.#client.subscribe(value, sessionKey, ends));
    else this.#channel.postMessage({ kind: "subscribe", value, sessionKey, ends });
  }

  /**
   * Give the server `file`, a `File` or a `Blob`, and answer the reference it grants the node:
   * `{ handle, size, sha256 }`, which an event then carries to the machine with what the page says of
   * the bytes. The file is read twice, once to count it and once as the browser sends it, a piece at a
   * time. Uploaded again, it is the same reference, whose time begins anew.
   */
  upload(file, { signal = null } = {}) {
    return this.#transferring(signal, async (stop) => {
      const transfer = this.#Client.uploading();
      try {
        await eachPiece(file.stream().getReader(), stop, (bytes) => transfer.counted(bytes));
        return (await this.#move(transfer, stop, { body: file })).reference;
      } finally {
        transfer.free();
      }
    });
  }

  /** A download of the blob `reference` names, of which nothing is here yet (`BlobDownload`). */
  download(reference) {
    let transfer;
    try {
      transfer = this.#Client.downloading(JSON.stringify(reference));
    } catch (error) {
      throw new NodeRefused("no-reference", String(error?.message ?? error));
    }
    return new BlobDownload(transfer, (asked, signal, took) =>
      this.#transferring(signal, (stop) => this.#move(asked, stop, { took })),
    );
  }

  /**
   * End the node's hold of the blob `handle` names: what the machine holds it holds on. Asked again it
   * is no failure.
   */
  release(handle, { signal = null } = {}) {
    return this.#transferring(signal, async (stop) => {
      const transfer = this.#Client.releasing(handle);
      try {
        await this.#move(transfer, stop, {});
      } finally {
        transfer.free();
      }
    });
  }

  /** The `keyid` of the node's key, once this page speaks. */
  keyId() {
    return this.#client ? this.#client.keyId() : null;
  }

  /**
   * The port the page's surface reaches the machine the node hosts by (D11), the `MachinePort`
   * of its declaration: `raise(name, data)` hands the machine an event, `data` the JSON text of
   * its payload or null; `subscribe(listener)` calls `listener` with the JSON text of the last
   * snapshot and of each one after it; `subscribeValue(value, listener)` with the JSON text of
   * the value the node presents now and of each it presents after it. Either is called with null
   * when the person whose it was is there no more (docs/adr/0117, point 8 of the amendment of
   * 2026-12-27). Each subscription answers a function that ends it.
   */
  port() {
    if (!this.#makeMachine) throw new NodeRefused("no-machine", "the node hosts no machine");
    return Object.freeze({
      raise: (name, data) => this.#raise(name, data),
      subscribe: (listener) => listen(this.#snapshotListeners, this.#snapshot, listener),
      subscribeValue: (value, listener) => {
        let listeners = this.#valueListeners.get(value);
        if (!listeners) {
          listeners = new Set();
          this.#valueListeners.set(value, listeners);
        }
        return listen(listeners, this.#values.get(value) ?? null, listener);
      },
    });
  }

  /** This page stops being the node: its exchanges end, and the lock goes to another page. */
  async close() {
    if (this.#closed) return;
    this.#closed = true;
    if (this.#standingTimer !== null) this.#platform.clearTimeout(this.#standingTimer);
    this.#standingTimer = null;
    this.#endTransfers("closed", "the node was closed");
    for (const waiter of [...this.#waiters]) waiter.reject(new NodeRefused("closed", "the node was closed"));
    this.#endMachine();
    if (this.#client) {
      this.#stopping = true;
      const over = new Promise((resolve) => {
        this.#lanesOver = resolve;
      });
      this.#step(() => this.#client.stop());
      // A leave under way is let go on, for a moment (point 9 of the amendment of 2026-12-27).
      for (const lane of this.#lanes.values()) {
        if (lane.leaves) lane.within?.(LEAVES_MS);
        else lane.abort?.abort(new DOMException("closed", "AbortError"));
      }
      await over;
      this.#client.free();
      this.#client = null;
    }
    this.leading = false;
    this.#channel?.close();
    this.#channel = null;
    if (this.#release) this.#release();
    else this.#lockRequest?.abort();
    await this.#lockHeld;
    await this.#storeWork;
    this.#store?.close();
  }

  // ── Speaking (D5) ──────────────────────────────────────────────────────────────────────────

  /**
   * A client of the node's settings. An instance's starts from what its store kept, `restored`:
   * its membership (D5), and what it held of its subscriptions under the incarnation it holds
   * (ADR 0152, D7); a store that kept none, `null`, holds neither.
   */
  #makeClient(restored) {
    const seed = this.#platform.crypto.getRandomValues(new Uint8Array(32));
    let settings = this.#settings;
    if (settings.instance !== undefined) {
      const kept = keptOf(restored?.membership ?? NO_MEMBERSHIP);
      const values = presentedOf(restored) === null ? null : restored.values.held;
      settings = { ...settings, kept, values };
    }
    return new this.#Client(JSON.stringify(settings), seed);
  }

  /**
   * This page holds the lock: it reads the membership the store holds (D5), restores what was
   * accepted from the store and speaks.
   */
  async #lead() {
    if (this.#closed) return;
    const released = new Promise((resolve) => {
      this.#release = resolve;
    });
    const restored = this.#settings.instance === undefined ? null : await this.#store.restored();
    if (this.#closed) return;
    const { person, until, person_ms, proving } = restored?.membership ?? NO_MEMBERSHIP;
    this.leading = true;
    this.#asking = false;
    this.#person = { until, person_ms };
    this.#client = this.#makeClient(restored);
    for (const lane of LANES) {
      this.#lanes.set(lane, { timer: null, abort: null, within: null, leaves: false, over: false });
    }
    this.#emit({ tell: "leading" });
    // Point 7 of the amendment of 2026-12-27: a person's values are shown once the server has
    // answered for them since this node started, and the page that spoke before is not this node.
    if (person || this.#standing !== null) this.#showNothing();
    this.#goOn(proving);
    this.#step(() => this.#client.started());
    // D11: the machine the node hosts starts as this page speaks, its state this page's; where it
    // acts for a person, once they stand (`#stands`).
    if (!person && this.#settings.person !== "required") {
      this.#startMachine();
      // ADR 0152, D7: what the store kept of the values is presented as the node speaks, as its
      // subscriptions resume from the cursors kept with it, to the machine too.
      this.#presentKept(restored);
    }
    // D6: what any page accepted and the server does not hold yet is carried by this page now;
    // and the node asks for a persistent bucket, and publishes which it has, while it speaks.
    await this.#pull();
    // A trip another page moved while this one took the lock over.
    await this.#followTrip();
    const value = await persistence(this.#platform.storage);
    if (!this.#closed) this.#publish({ tell: "persisted", value });
    await released;
  }

  /** Publish what `restored`, a store's `restored()`, kept presented of the values. */
  #presentKept(restored) {
    for (const [value, data] of Object.entries(presentedOf(restored) ?? {})) {
      this.#publish({ tell: "notified", peer: this.#settings.server, value, data });
    }
  }

  /**
   * Run `work` on the store after the work before it, whatever came of that; answers whether it
   * was done.
   */
  #storeTask(work) {
    this.#storeWork = this.#storeWork.then(work).then(
      () => true,
      (error) => {
        console.error("the node's store failed", error);
        return false;
      },
    );
    return this.#storeWork;
  }

  /** Give the core what the store holds that it was not given, oldest first. */
  #pull() {
    return this.#storeTask(async () => {
      if (!this.#client || this.#stopping) return;
      for (const { number, bytes } of await this.#store.outbox()) {
        if (this.#given.has(number)) continue;
        this.#given.set(number, bytes);
        this.#step(() => this.#client.transmitted(bytes));
      }
    });
  }

  #heard(message) {
    if (!message || this.#closed) return;
    if (message.kind === "accepted" && this.leading) this.#pull();
    else if (message.kind === "held" && this.leading && this.#client) {
      this.#step(() => this.#client.held(JSON.stringify(message.mark)));
    } else if (message.kind === "subscribe" && this.leading && this.#client) {
      const { value, sessionKey, ends } = message;
      this.#step(() => this.#client.subscribe(value, sessionKey, ends));
    } else if (message.kind === "event") {
      // The page that speaks hears what became of a return, and of a sign-out it did not answer in
      // time, from the page it was made in; what the node does, it says itself.
      if (!this.leading || !message.leads) this.#tell(message.event, message.ends, message.id);
    } else if (message.kind === "raise" && this.leading) {
      try {
        this.#raise(message.name, message.data);
      } catch (error) {
        console.error("the node did not take what another page raised", error);
      }
    } else if (message.kind === "snapshot" && !this.leading) this.#show(message.snapshot);
    else if (message.kind === "trip" && this.leading) this.#followTrip();
    else if (message.kind === "offered") this.#wakeWaiters({ tell: "offered" });
    else if (message.kind === "freshen" && this.leading && this.#client) {
      this.#channel.postMessage({ kind: "fresh", value: this.#client.fresh() ?? null });
    } else if (message.kind === "fresh") this.#wakeWaiters({ tell: "fresh", value: message.value });
    else if (message.kind === "signed-out" && this.leading) {
      this.#storeTask(async () => this.#leave(message.out));
    } else if (message.kind === "who" && this.leading) this.#sayWhatIsShown();
    else if (message.kind === "shown" && this.#asking) this.#showWhatIsShown(message);
  }

  /**
   * Publish `event` to every page of the origin and to the machine. `ends` where whoever the values
   * shown are of is there no more; `id` names a sign-out, which two pages may tell.
   */
  #publish(event, ends = false, id = null) {
    this.#tell(event, ends, id);
    this.#channel?.postMessage({ kind: "event", event, ends, id, leads: this.leading });
    this.#toMachine(event);
  }

  #tell(event, ends = false, id = null) {
    if (id !== null) {
      if (this.#signedOut === id) return;
      this.#signedOut = id;
    }
    // This page's clock may have said so already, where the one that speaks was late to.
    if (event.tell === "person_ended" && event.by === "clock" && this.#standing === null) return;
    if (ends) {
      this.#showNothing();
      this.#endTransfers("unjoined", "whoever the transfer was made for is there no more");
    }
    if (event.tell === "persisted") this.persisted = event.value;
    // D11: the values the node presents are what the port gives the page of each.
    if (event.tell === "notified") this.#present(event.value, JSON.stringify(event.data));
    else if (event.tell === "unsubscribed") this.#values.delete(event.value);
    else if (event.tell === "fenced") for (const value of event.values ?? []) this.#values.delete(value);
    else if (event.tell === "signed_in") {
      const until = event.for_ms === null ? null : this.#platform.now() + event.for_ms;
      this.#standing = { incarnation: event.incarnation, until, over: false };
      this.#needed = false;
      this.#watch();
    } else if (event.tell === "person_needed" || event.tell === "person_ended" || event.tell === "signed_out") {
      this.#needed = true;
    }
    this.#emit(event);
    this.#wakeWaiters(event);
  }

  #emit(event) {
    for (const listener of this.#listeners) {
      try {
        listener(event);
      } catch (error) {
        console.error("a listener of the node threw", error);
      }
    }
  }

  // ── The core's inputs and effects ──────────────────────────────────────────────────────────

  /** Give the core the input `give` makes, after every input before it and its effects. */
  #step(give) {
    this.#inputs.push(give);
    if (this.#stepping) return;
    this.#stepping = true;
    try {
      while (this.#inputs.length > 0) {
        const next = this.#inputs.shift();
        if (!this.#client) continue;
        let effects;
        try {
          effects = JSON.parse(next());
        } catch (error) {
          console.error("the node's core did not take an input", error);
          continue;
        }
        for (const effect of effects) this.#effect(effect);
        // What was told of the values with no holding after it is kept nowhere: it is published
        // after what waits on the store.
        const told = this.#presenting.splice(0);
        if (told.length > 0) {
          this.#storeTask(async () => {}).then(() => {
            for (const { event } of told) this.#publish(event);
          });
        }
      }
    } finally {
      this.#stepping = false;
    }
  }

  #effect(effect) {
    if (effect.count !== undefined) return;
    if (effect.tell !== undefined) return this.#told(effect);
    const lane = this.#lanes.get(effect.lane);
    switch (effect.ask) {
      case "draw":
        return this.#draw(effect.lane, effect.bytes);
      case "sign":
        return this.#sign(effect.lane, effect.base);
      case "carry":
        return this.#carry(lane, effect);
      case "within":
        return lane.within?.(effect.ms);
      case "wake":
        return this.#wake(lane, effect);
      case "stop":
        return this.#stopLane(lane);
      case "keep":
        return this.#keep(effect);
    }
  }

  /**
   * Make the change `step` of the membership in one transaction of the store: what it answers, with
   * what the store let go of forgotten here too.
   */
  async #change(step) {
    const changed = await this.#store.change(step);
    for (const { number } of changed.dropped) this.#given.delete(number);
    return changed;
  }

  /**
   * Make the change of the membership the core asked in one transaction of the store (D5), and
   * give the core what the store holds after it. What the store did is published once it is
   * written: an incarnation it took, or one it let go of with what was accepted under it (D6).
   * A store that failed is read again, and the core goes on under what it holds.
   */
  #keep({ lane, keep, nonce, incarnation }) {
    this.#storeTask(async () => {
      let kept;
      try {
        const step = {
          nonce: () => steps.nonce(nonce),
          offer: () => steps.offer(incarnation, nonce),
          fenced: () => steps.fenced(incarnation),
          confirmed: () => steps.confirmed(incarnation),
        }[keep]();
        const changed = await this.#change(step);
        kept = changed.kept;
        this.#kept(keep, incarnation, changed);
      } catch (error) {
        console.error("the node's store did not keep a change of the membership", error);
        kept = await this.#store.membership();
      }
      this.#step(() => this.#client.kept(lane, JSON.stringify(keptOf(kept))));
    });
    // What the store holds that its core does not, after a fence of an incarnation another page
    // took the place of, goes to the core under the store's.
    if (keep === "fenced") this.#pull();
  }

  /** Publish what the store did as it kept `keep` of `incarnation`: `changed`. */
  #kept(keep, incarnation, { kept, answer, dropped, values }) {
    if (!answer || keep === "nonce") return;
    const peer = this.#settings.server;
    const letGo = { envelopes: dropped.map(({ bytes }) => bytes), values };
    if (keep === "fenced") {
      // Point 8 of the amendment of 2026-12-27: a person's time is over, and so is the machine's
      // that acted for them.
      if (answer.person) this.#end({ tell: "person_ended", peer, by: "server", ...letGo });
      else this.#publish({ tell: "fenced", peer, ...letGo });
      return;
    }
    if (keep === "confirmed") {
      // Whoever stood is over before the next one is told, and a machine that ran for nobody too.
      if (answer.before?.person) this.#end({ tell: "person_ended", peer, by: "confirmation", ...letGo });
      else if (answer.before !== null || this.#machine) this.#end({ tell: "fenced", peer, ...letGo });
      this.#person = { until: kept.until, person_ms: kept.person_ms };
    }
    this.#publish({ tell: "joined", incarnation });
  }

  // ── The person behind the instance (docs/adr/0117, the amendment of 2026-12-27) ─────────────

  /** Whether the instance may act for a person, as the settings say of its deployment. */
  #actsForPeople() {
    return typeof this.#settings.person === "string";
  }

  #refuseWithoutPeople() {
    if (this.#closed) throw new NodeRefused("closed", "the node was closed");
    if (!this.#actsForPeople()) {
      throw new NodeRefused("no-person", `no instance of ${this.#settings.own} acts for a person`);
    }
  }

  /** 256 bits of the platform's random source, as an address carries them. */
  #secret() {
    return toBase64Url(this.#platform.crypto.getRandomValues(new Uint8Array(32)));
  }

  /**
   * Wait for the first event `test` passes: its `event`, and `cancel()` for whoever waits no more.
   * Closing the node refuses the wait.
   */
  #next(test) {
    const waiter = { test };
    const event = new Promise((resolve, reject) => Object.assign(waiter, { resolve, reject }));
    this.#waiters.add(waiter);
    // Whoever waits on two reads one of them.
    event.catch(() => {});
    return { event, cancel: () => this.#waiters.delete(waiter) };
  }

  #wakeWaiters(event) {
    for (const waiter of [...this.#waiters]) {
      if (!waiter.test(event)) continue;
      this.#waiters.delete(waiter);
      waiter.resolve(event);
    }
  }

  /** What the server gives a page to sign a person in with, asked of nobody the server knows. */
  async #signInWith() {
    const { base, own, exchange_timeout_ms: within = 30_000 } = this.#settings;
    const abort = new AbortController();
    const timer = this.#platform.setTimeout(() => abort.abort(), within);
    let status;
    let answer = null;
    try {
      const response = await this.#platform.fetch(`${base.replace(/\/+$/, "")}/sce-mesh/login/${own}`, {
        ...this.#platform.fetchInit,
        method: "GET",
        redirect: "error",
        signal: abort.signal,
      });
      status = response.status;
      if (status === 200) answer = await response.json();
    } catch (error) {
      throw new NodeRefused("unreachable", `the server did not answer: ${error?.message ?? error}`);
    } finally {
      this.#platform.clearTimeout(timer);
    }
    if (status === 503) {
      throw new NodeRefused("provider-away", "the server does not reach its identity provider now");
    }
    const login = signInOf(answer);
    if (login === null) {
      throw new NodeRefused("no-sign-in", `the server answered ${status} and nothing to sign a person in with`);
    }
    return login;
  }

  /**
   * The address to send a person to, `{ address }`, for the first person and for the next: whoever
   * stands goes on until the new proof is confirmed (points 1 to 3). It is the same in every page of
   * the origin for as long as the offer waits, and the node goes nowhere itself. `fresh` asks for a
   * new authentication, as after a sign-out. While a code waits for the server's word it answers what
   * becomes of that one instead, `{ event }`.
   */
  async signIn({ fresh = false } = {}) {
    this.#refuseWithoutPeople();
    let login = null;
    for (;;) {
      const outcome = this.#next(({ tell }) => OUTCOMES.includes(tell));
      const moved = this.#next(({ tell }) => tell === "offered" || tell === "signed_out");
      try {
        const drawn = { nonce: this.#secret(), state: this.#secret(), verifier: this.#secret() };
        const now = this.#platform.now();
        const { answer: trip } = await this.#change(steps.ask({ ...drawn, fresh, now, login }));
        if (trip === null) {
          login = await this.#signInWith();
          continue;
        }
        this.#moveTrip();
        // The core is asked again each time, by whichever page speaks now: a trip it has it goes on with.
        if (trip.code !== null) return { event: await outcome.event };
        if (trip.incarnation !== null) {
          return { address: await addressOf(trip, this.#platform.crypto.subtle) };
        }
        await moved.event;
      } finally {
        outcome.cancel();
        moved.cancel();
      }
    }
  }

  /**
   * How many envelopes the store holds that the server does not (point 9), what this page's machine
   * sent before it was asked among them.
   */
  async uncarried() {
    if (this.#closed) throw new NodeRefused("closed", "the node was closed");
    await this.#outgoing.sending;
    return (await this.#store.outbox()).length;
  }

  /**
   * Sign the person out (point 9): the store lets go of the incarnation, of the trip and of all it
   * kept under them, in any page and without a network; the machine and what the page shows end;
   * and the server is told, which nothing waits for. Refused as `uncarried`, with their `count`,
   * while the store holds envelopes the server does not, unless `discard` says that they may go.
   * Answers the address that signs them out at their provider, or null: whether to go there is the
   * page's to decide.
   */
  async signOut({ discard = false } = {}) {
    this.#refuseWithoutPeople();
    const id = this.#secret();
    const told = this.#next(({ tell }) => tell === "signed_out");
    try {
      // What the machine sent before is accepted first, and so counted.
      await this.#outgoing.sending;
      let changed;
      const done = await this.#storeTask(async () => {
        changed = await this.#change(steps.signedOut({ discard }));
      });
      if (!done) throw new NodeRefused("store", "the node's store did not let go of the person");
      const { answer, dropped, values } = changed;
      if (answer === null) return null;
      if (answer.uncarried > 0) {
        const refused = new NodeRefused(
          "uncarried",
          `the server does not hold ${answer.uncarried} of the envelopes the node accepted`,
        );
        refused.count = answer.uncarried;
        throw refused;
      }
      const out = {
        id,
        incarnations: answer.incarnations,
        envelopes: dropped.map(({ bytes }) => bytes),
        numbers: dropped.map(({ number }) => number),
        values,
      };
      if (this.leading) this.#leave(out);
      else {
        this.#channel.postMessage({ kind: "signed-out", out });
        // The page that speaks tells it, with the snapshot its machine ends with. Where it does not
        // answer, or this page speaks by now, this one does.
        const late = this.#platform.setTimeout(() => {
          if (this.leading) this.#leave(out);
          else this.#publish(this.#signedOutOf(out), true, id);
        }, SPEAKS_MS);
        await told.event.catch(() => {});
        this.#platform.clearTimeout(late);
      }
      return answer.logout;
    } finally {
      told.cancel();
    }
  }

  /** The tell of the sign-out `out`. */
  #signedOutOf({ envelopes, values }) {
    return { tell: "signed_out", peer: this.#settings.server, envelopes, values };
  }

  /**
   * This page speaks, and the store let go of `out`: the machine and what is shown end, and the
   * server is told of each incarnation, an exchange that goes on past the page.
   */
  #leave(out) {
    if (!this.#client || this.#stopping) return;
    for (const number of out.numbers) this.#given.delete(number);
    this.#end(this.#signedOutOf(out), out.id);
    this.#step(() => this.#client.leave(JSON.stringify(out.incarnations)));
  }

  /**
   * A person came back with `redirect`, what `takeRedirect()` answered (point 4): the store compares
   * and spends its `state`, and the page that speaks sends the code.
   */
  async #returned({ state, code = null, iss = null, error = null }) {
    const peer = this.#settings.server;
    let ours = false;
    if (this.#actsForPeople()) {
      const back = { state, code, iss, now: this.#platform.now() };
      ours = (await this.#change(steps.returned(back))).answer;
    }
    if (!ours) this.#emit({ tell: "stale", peer });
    else if (code !== null) this.#moveTrip();
    else if (error === "access_denied") this.#publish({ tell: "cancelled", peer });
    else this.#publish({ tell: "not_signed_in", peer, error });
  }

  /** The trip in the store moved: the page that speaks goes on with it, and whoever waits reads it. */
  #moveTrip() {
    if (this.leading) this.#followTrip();
    else this.#channel.postMessage({ kind: "trip" });
  }

  /** Give the core what the trip in the store waits for. */
  #followTrip() {
    return this.#storeTask(async () => {
      if (this.#actsForPeople()) this.#goOn((await this.#store.membership()).proving);
    });
  }

  /** What `trip` waits for is the core's to ask: its join, or the server's word on its code. */
  #goOn(trip) {
    if (!this.#client || this.#stopping || !trip || !this.#actsForPeople()) return;
    if (trip.code !== null) {
      this.#step(() => this.#client.prove(trip.incarnation, proofOf(trip), this.#platform.now()));
    } else if (trip.incarnation === null) {
      this.#step(() => this.#client.signIn(trip.nonce, trip.fresh));
    }
  }

  /** The core was offered `incarnation` for the join of `nonce`, and `challenge` is its proof's. */
  #offered({ nonce, incarnation, challenge }) {
    this.#storeTask(async () => {
      const drawn = { state: this.#secret(), verifier: this.#secret(), now: this.#platform.now() };
      await this.#change(steps.offered({ nonce, incarnation, challenge, ...drawn }));
      this.#wakeWaiters({ tell: "offered" });
      this.#channel?.postMessage({ kind: "offered" });
    });
  }

  /** The server's word on the proof of `incarnation`, `tell`: the store has it before the page. */
  #judged(tell, incarnation) {
    const step = tell === "offer_ended" ? steps.ended(incarnation) : steps.refused(incarnation);
    this.#storeTask(() => this.#change(step)).then(() =>
      this.#publish({ tell, peer: this.#settings.server }),
    );
  }

  /**
   * The server answered for the person of `incarnation` for the first time since this node started,
   * or since the page's clock had their time over (point 7): what the store kept of theirs is shown,
   * by a machine made for them.
   */
  #stands(incarnation) {
    const { until, person_ms } = this.#person;
    const left = until - this.#platform.now();
    const for_ms = left > 0 ? Math.min(left, person_ms) : null;
    this.#publish({ tell: "signed_in", peer: this.#settings.server, incarnation, for_ms });
    if (!this.#machine) this.#startMachine();
    this.#storeTask(async () => {
      const restored = await this.#store.restored();
      if (this.#standing?.incarnation === restored.membership.incarnation) this.#presentKept(restored);
    });
  }

  /**
   * Whoever the values shown are of is there no more (point 8), and the store let go already, but
   * where the page's clock alone says so. The machine takes the fence, what it sends then going
   * nowhere; the snapshot it ends with is told; it is ended and the port gives null; and `event` is
   * told, `id` naming a sign-out.
   */
  #end(event, id = null, unknown = event.envelopes) {
    if (this.#machine) {
      this.#ending = true;
      this.#tellMachine({ tell: "fenced", peer: event.peer, envelopes: unknown.map(toBase64) });
      this.#ending = false;
    }
    this.#endMachine();
    this.#publish(event, true, id);
  }

  /** Nothing is shown from now on, and no clock runs for whoever was. */
  #showNothing() {
    this.#standing = null;
    this.#watch();
    if (this.#snapshot !== null) this.#show(null);
    for (const value of [...this.#values.keys()]) this.#present(value, null);
  }

  /**
   * Hold the person shown to the time they have by the page's clock (point 7), which is read again
   * every while: a timer of a device that slept is late. The page that speaks ends it, and another
   * one a little later, should the first not answer.
   */
  #watch() {
    if (this.#standingTimer !== null) this.#platform.clearTimeout(this.#standingTimer);
    this.#standingTimer = null;
    const until = this.#standing?.until ?? null;
    if (until === null || this.#closed) return;
    const left = until + (this.leading ? 0 : SPEAKS_MS) - this.#platform.now();
    if (left > 0) {
      this.#standingTimer = this.#platform.setTimeout(() => {
        this.#standingTimer = null;
        this.#watch();
      }, Math.min(left, CLOCK_MS));
      return;
    }
    const over = { tell: "person_ended", peer: this.#settings.server, by: "clock", envelopes: [], values: [] };
    if (!this.leading) {
      this.#tell(over, true);
      return;
    }
    const { incarnation } = this.#standing;
    this.#standing = { incarnation, until: null, over: true };
    this.#storeTask(async () => {
      const waiting = (await this.#store.outbox()).map(({ bytes }) => bytes);
      if (this.#standing?.incarnation !== incarnation || !this.#client) return;
      this.#step(() => this.#client.lapsed());
      this.#end(over, null, waiting);
    });
  }

  /** Tell a page that opened what this one, which speaks, shows. */
  #sayWhatIsShown() {
    const standing = this.#standing?.over === false ? this.#standing : null;
    this.#channel?.postMessage({
      kind: "shown",
      standing,
      needed: this.#needed && standing === null,
      snapshot: this.#snapshot,
      values: [...this.#values],
    });
  }

  /** What the page that speaks shows as this one opened, this one shows too. */
  #showWhatIsShown({ standing, needed, snapshot, values }) {
    this.#asking = false;
    const peer = this.#settings.server;
    if (needed) this.#tell({ tell: "person_needed", peer });
    if (standing !== null && standing.incarnation !== this.#standing?.incarnation) {
      const for_ms = standing.until === null ? null : Math.max(0, standing.until - this.#platform.now());
      this.#tell({ tell: "signed_in", peer, incarnation: standing.incarnation, for_ms });
    }
    if (snapshot !== null) this.#show(snapshot);
    for (const [value, data] of values) {
      this.#tell({ tell: "notified", peer, value, data: JSON.parse(data) });
    }
  }

  /**
   * The core will not carry `envelopes` again: a fence ended the incarnation they were carried
   * under. Those the store still holds go to it again under the store's incarnation (`#pull`).
   */
  #forget(envelopes) {
    for (const envelope of envelopes) {
      for (const [number, bytes] of this.#given) {
        if (sameBytes(bytes, envelope)) {
          this.#given.delete(number);
          break;
        }
      }
    }
  }

  #told(effect) {
    switch (effect.tell) {
      case "arrived":
        return this.#publish({
          tell: "arrived",
          peer: effect.peer,
          envelope: fromBase64(effect.envelope),
          mark: JSON.parse(this.#client.received()),
        });
      case "carried":
        return this.#carried(effect.envelopes.map(fromBase64));
      // Published once the store let go of the incarnation (`#keep`), whose answer says what
      // was accepted under it.
      case "fenced":
        return this.#forget(effect.envelopes.map(fromBase64));
      case "notified": {
        const { peer, value } = effect;
        const data = JSON.parse(effect.data);
        this.#presenting.push({ event: { tell: "notified", peer, value, data }, change: [value, data] });
        return;
      }
      case "unsubscribed": {
        const { peer, value, words } = effect;
        this.#presenting.push({ event: { tell: "unsubscribed", peer, value, words }, change: [value, null] });
        return;
      }
      case "offered":
        return this.#offered(effect);
      case "signed_in":
        return this.#stands(effect.incarnation);
      case "proof_refused":
      case "not_fresh":
      case "offer_ended":
        return this.#judged(effect.tell, effect.incarnation);
      // Published once the store let go of the incarnation too (`#kept`).
      case "person_ended":
        return;
      case "held":
        return this.#keepHeld(effect.held);
      case "refused":
        return this.#carriedNoMore(effect.envelope, (envelope) => ({
          tell: "refused",
          peer: effect.peer,
          envelope,
          status: effect.status,
        }));
      case "expired":
        return this.#carriedNoMore(effect.envelope, (envelope) => ({
          tell: "expired",
          peer: effect.peer,
          envelope,
        }));
      case "unsent": {
        // What the page accepted stays the node's to carry until its server holds it (D6): it
        // goes to the core again, which carries it after the lane's wait. A node that stops
        // leaves it in the store for the page that speaks next.
        // One the store let go of since goes nowhere.
        if (this.#stopping) return;
        const bytes = fromBase64(effect.envelope);
        if (![...this.#given.values()].some((given) => sameBytes(given, bytes))) return;
        return this.#step(() => this.#client.transmitted(bytes));
      }
      default: {
        const { tell, peer, words } = effect;
        if (tell === "ready") this.#ready = true;
        else if (tell === "interrupted" || tell === "lost") this.#ready = false;
        return this.#publish(words === undefined ? { tell, peer } : { tell, peer, words });
      }
    }
  }

  /**
   * ADR 0152, D7: the core holds `held` of its subscriptions now, after what it told of the values
   * in this step. The store keeps both in one write, under the incarnation it holds, and then
   * they are published, so that a page shows nothing the store would not present again.
   */
  #keepHeld(held) {
    const told = this.#presenting.splice(0);
    this.#storeTask(() => this.#store.keepValues(held, told.map(({ change }) => change))).then(() => {
      for (const { event } of told) this.#publish(event);
    });
  }

  /** The server holds `envelopes`: the store releases the oldest accepted ones they are. */
  #carried(envelopes) {
    const released = [];
    for (const envelope of envelopes) {
      for (const [number, bytes] of this.#given) {
        if (!released.includes(number) && sameBytes(bytes, envelope)) {
          released.push(number);
          break;
        }
      }
    }
    for (const number of released) this.#given.delete(number);
    this.#storeTask(() => this.#store.release(released)).then((done) => {
      if (done) this.#publish({ tell: "carried", count: released.length });
    });
  }

  /**
   * The core carries `envelope` no more: the server refused it for good (ADR 0181, D13), or it is
   * a request whose deadline passed (SCE_MESH.md section 22.4). The store lets the oldest accepted
   * one it is go, so no page carries it again, and once that is written the node publishes what
   * `event` makes of its bytes, once.
   */
  #carriedNoMore(envelope, event) {
    const bytes = fromBase64(envelope);
    const released = [];
    for (const [number, given] of this.#given) {
      if (sameBytes(given, bytes)) {
        released.push(number);
        break;
      }
    }
    for (const number of released) this.#given.delete(number);
    this.#storeTask(() => this.#store.release(released)).then((done) => {
      if (done) this.#publish(event(bytes));
    });
  }

  // ── The machine the node hosts (D11) ────────────────────────────────────────────────────────

  /** A machine of the node's settings, as the module's constructor makes it. */
  #newMachine() {
    const seed = this.#platform.crypto.getRandomValues(new Uint8Array(32));
    return this.#makeMachine(JSON.stringify(this.#settings), seed, this.#platform.now());
  }

  /** Start the machine as this page speaks, and carry out what its start did. */
  #startMachine() {
    if (!this.#makeMachine) return;
    try {
      this.#machine = this.#newMachine();
    } catch (error) {
      // The settings were the machine's when the node opened, and are the same now.
      console.error("the node's machine did not start", error);
      return;
    }
    this.#machineStep(() => this.#machine.woken(this.#platform.now()));
    // The link was told ready to whichever machine ran then, and is told once.
    if (this.#ready) this.#tellMachine({ tell: "ready", peer: this.#settings.server });
  }

  /** The event `name` with `data`, the JSON text of its payload or null, raised by a page. */
  #raise(name, data) {
    if (this.#closed) throw new NodeRefused("closed", "the node was closed");
    if (this.leading && this.#machine) {
      this.#machineStep(() => this.#machine.raise(name, data ?? "", this.#platform.now()));
    } else if (this.leading || (this.#actsForPeople() && this.#snapshot === null)) {
      throw new NodeRefused("unjoined", "the node runs no machine until the person it acts for stands");
    } else {
      this.#channel.postMessage({ kind: "raise", name, data });
    }
  }

  /** The machine runs no more, and what it had to send goes nowhere. */
  #endMachine() {
    if (this.#machineTimer !== null) this.#platform.clearTimeout(this.#machineTimer);
    this.#machineTimer = null;
    this.#machine?.free();
    this.#machine = null;
    this.#outgoing = { envelopes: [], sending: null, asked: false };
  }

  /** Give the machine the input `give` makes, after every input before it and its effects. */
  #machineStep(give) {
    this.#machineInputs.push(give);
    if (this.#machineStepping) return;
    this.#machineStepping = true;
    try {
      while (this.#machineInputs.length > 0) {
        const next = this.#machineInputs.shift();
        if (!this.#machine) continue;
        let effects;
        try {
          effects = JSON.parse(next());
        } catch (error) {
          console.error("the node's machine did not take an input", error);
          continue;
        }
        for (const effect of effects) this.#machineEffect(effect);
      }
    } finally {
      this.#machineStepping = false;
    }
  }

  /** Carry out one effect of the machine's step (`sce_rust_mesh::page`). */
  #machineEffect(effect) {
    if (this.#ending && effect.snapshot === undefined) return;
    if (effect.send !== undefined) {
      this.#outgoing.envelopes.push(fromBase64(effect.send));
      this.#sendOutgoing();
    } else if (effect.subscribe !== undefined) {
      const { value, session_key: sessionKey, ends } = effect.subscribe;
      try {
        this.#subscribe(value, sessionKey, ends);
      } catch (error) {
        console.error("the node did not take the machine's subscription", error);
      }
    } else if (effect.snapshot !== undefined) {
      this.#show(effect.snapshot);
      this.#channel?.postMessage({ kind: "snapshot", snapshot: effect.snapshot });
    } else if (effect.wake !== undefined) {
      if (this.#machineTimer !== null) this.#platform.clearTimeout(this.#machineTimer);
      this.#machineTimer = null;
      if (effect.wake === null) return;
      this.#machineTimer = this.#platform.setTimeout(() => {
        this.#machineTimer = null;
        this.#machineStep(() => this.#machine.woken(this.#platform.now()));
      }, effect.wake);
    }
  }

  /**
   * Accept what the machine sent, oldest first, as a page's `accept`. An instance's store
   * accepts nothing while it holds no incarnation (D5): what it refused waits, in its order,
   * until the node is joined again.
   */
  #sendOutgoing() {
    const outgoing = this.#outgoing;
    outgoing.asked = true;
    // With nothing to hand over no work is begun: what the machine sends next, in the same turn,
    // would take it for work that still goes on, and would not be handed over.
    if (outgoing.sending !== null || outgoing.envelopes.length === 0) return;
    const sending = async () => {
      // A machine that was ended has nothing more to send.
      while (outgoing.envelopes.length > 0 && outgoing === this.#outgoing && !this.#closed) {
        outgoing.asked = false;
        try {
          await this.accept(outgoing.envelopes[0]);
        } catch (error) {
          if (error instanceof NodeRefused && error.code === "unjoined") {
            // The node may have joined while the store's refusal was on its way here.
            if (outgoing.asked) continue;
            break;
          }
          console.error("the node did not accept what its machine sent", error);
        }
        outgoing.envelopes.shift();
      }
      // In the turn that found nothing more to do, so that nothing is sent between the two.
      outgoing.sending = null;
    };
    outgoing.sending = sending();
  }

  /**
   * Tell the machine what the node published, in the JSON its client core tells it
   * (`sce_rust_mesh::page::link_event`), each envelope in base64 and a value's data as its JSON
   * text. What arrived is held once the machine took it in, as a page that kept it reports it.
   */
  #toMachine(event) {
    if (!this.#machine) return;
    let tell;
    switch (event.tell) {
      case "arrived":
        tell = { tell: "arrived", peer: event.peer, envelope: toBase64(event.envelope) };
        break;
      case "fenced":
        tell = { tell: "fenced", peer: event.peer, envelopes: event.envelopes.map(toBase64) };
        break;
      case "refused":
        tell = {
          tell: "refused",
          peer: event.peer,
          envelope: toBase64(event.envelope),
          status: event.status,
        };
        break;
      case "expired":
        tell = { tell: "expired", peer: event.peer, envelope: toBase64(event.envelope) };
        break;
      case "notified":
        tell = { tell: "notified", peer: event.peer, value: event.value, data: JSON.stringify(event.data) };
        break;
      case "ready":
      case "restarted":
      case "lost":
      case "interrupted":
      case "unauthenticated":
      case "unsubscribed":
        tell = event;
        break;
      case "joined":
        this.#sendOutgoing();
        return;
      default:
        return;
    }
    this.#tellMachine(tell);
    if (event.tell === "arrived") this.held(event.mark);
  }

  #tellMachine(tell) {
    this.#machineStep(() => this.#machine.told(JSON.stringify(tell), this.#platform.now()));
  }

  /** The machine's snapshot `snapshot`, its JSON text, is the one the port gives; null for none. */
  #show(snapshot) {
    this.#snapshot = snapshot;
    for (const listener of this.#snapshotListeners) {
      try {
        listener(snapshot);
      } catch (error) {
        console.error("a listener of the node's port threw", error);
      }
    }
  }

  /** The node presents `data`, the JSON text, of the value `value`, or with null nothing of it. */
  #present(value, data) {
    if (data === null) this.#values.delete(value);
    else this.#values.set(value, data);
    for (const listener of this.#valueListeners.get(value) ?? []) {
      try {
        listener(data);
      } catch (error) {
        console.error("a listener of the node's port threw", error);
      }
    }
  }

  #draw(lane, count) {
    let random = new Uint8Array(0);
    try {
      random = this.#platform.crypto.getRandomValues(new Uint8Array(count));
    } catch (error) {
      console.error("the page's random source gave nothing", error);
    }
    const moment = this.#platform.now();
    this.#step(() => this.#client.drawn(lane, random, moment));
  }

  #sign(lane, base) {
    this.#platform.crypto.subtle.sign(KEY_ALGORITHM, this.#key.privateKey, fromBase64(base)).then(
      (signature) => this.#step(() => this.#client.signed(lane, new Uint8Array(signature))),
      (error) => {
        console.error("the node's key did not sign", error);
        this.#step(() => this.#client.signed(lane, new Uint8Array(0)));
      },
    );
  }

  #carry(lane, { lane: name, method, url, headers, body, timeout_ms }) {
    const abort = new AbortController();
    lane.abort = abort;
    // A node that stops carries nothing more: an exchange its core began while it stopped ends
    // at once, and the core then ends the lane.
    lane.leaves = method === "DELETE";
    if (this.#stopping && !lane.leaves) abort.abort(new DOMException("closed", "AbortError"));
    let timedOut = false;
    const over = () => {
      timedOut = true;
      abort.abort(new DOMException("the exchange took longer than its bound", "TimeoutError"));
    };
    // The leave of whoever signed out keeps a node that closes for a moment and no longer.
    const bound = this.#stopping ? Math.min(timeout_ms, LEAVES_MS) : timeout_ms;
    let timer = this.#platform.setTimeout(over, bound);
    const ends = this.#platform.now() + bound;
    // The core may shorten the bound of an exchange under way (`within`), and never lengthens it.
    lane.within = (ms) => {
      if (this.#platform.now() + ms >= ends) return;
      this.#platform.clearTimeout(timer);
      timer = this.#platform.setTimeout(over, ms);
    };
    const ended = () => {
      this.#platform.clearTimeout(timer);
      lane.abort = null;
      lane.within = null;
      lane.leaves = false;
    };
    const init = {
      ...this.#platform.fetchInit,
      method,
      headers,
      signal: abort.signal,
      redirect: "error",
    };
    // A leave carries nothing and is to outlive the page (docs/adr/0117, point 9 of the amendment
    // of 2026-12-27).
    if (lane.leaves) init.keepalive = true;
    else init.body = fromBase64(body);
    this.#platform
      .fetch(url, init)
      .then(async (response) => {
        const answer = new Uint8Array(await response.arrayBuffer());
        return { status: response.status, headers: [...response.headers], body: answer };
      })
      .then(
        (response) => {
          ended();
          this.#step(() =>
            this.#client.answered(name, response.status, JSON.stringify(response.headers), response.body),
          );
        },
        (error) => {
          ended();
          const kind = timedOut ? "timeout" : "other";
          this.#step(() => this.#client.failed(name, kind, `fetch failed: ${error?.message ?? error}`));
        },
      );
  }

  // ── Blobs (docs/adr/0153, D6) ──────────────────────────────────────────────────────────────

  /** Run `move` with a signal that `signal`, the page's own, aborts, as the node's end does. */
  async #transferring(signal, move) {
    if (this.#closed) throw new NodeRefused("closed", "the node was closed");
    const abort = new AbortController();
    const given = () => abort.abort(signal.reason);
    if (signal?.aborted) given();
    else signal?.addEventListener("abort", given, { once: true });
    this.#transfers.add(abort);
    try {
      abort.signal.throwIfAborted();
      return await move(abort.signal);
    } catch (error) {
      abort.signal.throwIfAborted();
      throw error;
    } finally {
      signal?.removeEventListener("abort", given);
      this.#transfers.delete(abort);
    }
  }

  #endTransfers(code, words) {
    for (const abort of [...this.#transfers]) abort.abort(new NodeRefused(code, words));
  }

  /**
   * What a transfer is made under now: the settings, with the membership the store holds. A page that
   * does not speak reads the same store. Under a person's incarnation nothing is asked until the server
   * answered for them, and nothing after their time, as the store accepts nothing.
   */
  async #transfersUnder() {
    if (this.#settings.instance === undefined) return this.#settings;
    const held = await this.#store.membership();
    this.#watch();
    const standing = this.#standing?.over === false ? this.#standing.incarnation : null;
    if (held.person && held.incarnation !== standing) {
      throw new NodeRefused("unjoined", "the server did not answer for the person since the node started");
    }
    return { ...this.#settings, kept: keptOf(held) };
  }

  /**
   * The last value of the freshness step the server gave the page that speaks, or null. A transfer
   * that signs it is not refused for it first, which for an upload would be a body sent in vain.
   */
  async #fresh() {
    if (this.leading && this.#client) return this.#client.fresh() ?? null;
    const said = this.#next(({ tell }) => tell === "fresh");
    let late;
    const nobody = new Promise((resolve) => {
      late = this.#platform.setTimeout(() => resolve({ value: null }), SPEAKS_MS);
    });
    try {
      this.#channel.postMessage({ kind: "freshen" });
      return (await Promise.race([said.event, nobody])).value;
    } finally {
      this.#platform.clearTimeout(late);
      said.cancel();
    }
  }

  /**
   * Carry out what `transfer` asks until it is made, and answer what it came to: `body` is what an
   * upload sends, and `took` is given each piece of a download, a `Blob`, once it is counted in.
   */
  async #move(transfer, stop, { body = null, took = null }) {
    const under = JSON.stringify(await this.#transfersUnder());
    let told = JSON.parse(transfer.begin(under, (await this.#fresh()) ?? undefined));
    let response = null;
    for (;;) {
      stop.throwIfAborted();
      if (told.failed !== undefined) throw transferRefused(told);
      if (told.done !== undefined) return told;
      switch (told.ask) {
        case "draw": {
          const random = this.#platform.crypto.getRandomValues(new Uint8Array(told.bytes));
          told = JSON.parse(transfer.drawn(random, this.#platform.now()));
          break;
        }
        case "sign": {
          const { subtle } = this.#platform.crypto;
          const signature = await subtle.sign(KEY_ALGORITHM, this.#key.privateKey, fromBase64(told.base));
          told = JSON.parse(transfer.signed(new Uint8Array(signature)));
          break;
        }
        case "carry": {
          response = await this.#request(told, body, stop);
          told = JSON.parse(transfer.answered(response.status, JSON.stringify([...response.headers])));
          // The body of an answer that says no more is not waited for.
          if (told.ask !== "read") response.body?.cancel().catch(() => {});
          break;
        }
        case "read":
          told = await this.#receive(response, transfer, stop, took);
          break;
        default:
          throw new Error(`the module asked for ${told.ask} of a transfer`);
      }
    }
  }

  /** The head of the answer to one request of a transfer. The browser says how long `body` is. */
  async #request({ method, url, headers }, body, stop) {
    const init = { ...this.#platform.fetchInit, method, headers, signal: stop, redirect: "error" };
    if (method === "POST") init.body = body;
    try {
      return await this.#platform.fetch(url, init);
    } catch (error) {
      stop.throwIfAborted();
      throw new NodeRefused("unreachable", `fetch failed: ${error?.message ?? error}`);
    }
  }

  /** Give `transfer` what `response` carries, and answer what it says at the end, or where it broke off. */
  async #receive(response, transfer, stop, took) {
    const take = (bytes) => {
      const part = took === null ? null : new Blob([bytes]);
      const told = JSON.parse(transfer.take(bytes));
      if (told.failed !== undefined) throw transferRefused(told);
      took?.(part);
    };
    try {
      if (response.body !== null) await eachPiece(response.body.getReader(), stop, take);
    } catch (error) {
      stop.throwIfAborted();
      // The bytes before the break are counted, and the module says that they are not all.
      if (error instanceof NodeRefused) throw error;
    }
    return JSON.parse(transfer.ended());
  }

  #wake(lane, { lane: name, ms, until_ms }) {
    const delay = ms !== undefined ? ms : Math.max(0, until_ms - this.#platform.now());
    // A wait asked of a lane that still waits takes the place of that wait.
    if (lane.timer !== null) this.#platform.clearTimeout(lane.timer);
    lane.timer = this.#platform.setTimeout(() => {
      lane.timer = null;
      this.#step(() => this.#client.woken(name));
    }, delay);
  }

  #stopLane(lane) {
    if (lane.timer !== null) this.#platform.clearTimeout(lane.timer);
    lane.timer = null;
    lane.over = true;
    if ([...this.#lanes.values()].every((each) => each.over) && this.#lanesOver) this.#lanesOver();
  }
}

/** Add `listener` to `listeners`, telling it `last` at once when there is one; answers its end. */
function listen(listeners, last, listener) {
  listeners.add(listener);
  if (last !== null) listener(last);
  return () => {
    listeners.delete(listener);
  };
}

/** Whether the store's bucket is persistent: null without a storage manager. */
async function persistedNow(storage) {
  if (!storage?.persisted) return null;
  try {
    return await storage.persisted();
  } catch (error) {
    console.error("the storage manager did not answer", error);
    return false;
  }
}

/** Ask for a persistent bucket and answer which the store has (D6): null without a manager. */
async function persistence(storage) {
  if (!storage?.persist || !storage?.persisted) return null;
  try {
    if (await storage.persisted()) return true;
    return await storage.persist();
  } catch (error) {
    console.error("the storage manager did not answer", error);
    return false;
  }
}

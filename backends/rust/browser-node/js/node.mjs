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
 * as it speaks and serves it to the page by `node.port()`.
 */
export async function startNode({ settings, platform, Client, onEvent, machine = null }) {
  const node = new BrowserNode(settings, platform, Client, onEvent, machine);
  await node.open();
  return node;
}

// ── The store (D6): IndexedDB, each write one transaction of durability `strict` ──────────────

const STORE_VERSION = 2;
const STRICT = { durability: "strict" };

/** The key of the membership's one row, and what a store that holds none holds. */
const JOIN = "join";
/** The key of the one row of what an instance holds of its subscriptions (ADR 0152, D7). */
const HELD = "held";
const NO_MEMBERSHIP = Object.freeze({ incarnation: null, nonce: null });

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
 * membership, the incarnation it took, the next number of a request within it and the nonce of
 * the join it waits on (D5), each `null` for none, an incarnation the text of its digits; and what it holds of its subscriptions (ADR 0152, D7), under the incarnation
 * the store held when it was kept: the text of the core's holding and the data it presented of
 * each value. Every write is one transaction, completed with durability `strict` before it
 * resolves.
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
    reading.onsuccess = () => then(reading.result ?? NO_MEMBERSHIP);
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
    // in the transaction that reads the incarnation and its next number. Another node's is kept
    // as it is.
    async accept(envelope, numbered = null) {
      const transaction = db.transaction(["membership", "outbox"], "readwrite", STRICT);
      const done = finished(transaction);
      const membership = transaction.objectStore("membership");
      let number = null;
      let failure = null;
      readMembership(membership, (held) => {
        let row = { bytes: envelope, incarnation: null, sequence: null };
        if (numbered !== null) {
          if (held.incarnation === null) return;
          const next = held.next ?? 1;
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
    // PNonce: the nonce of a join is kept where the store holds neither an incarnation nor one.
    async keepNonce(nonce) {
      const transaction = db.transaction("membership", "readwrite", STRICT);
      const done = finished(transaction);
      const membership = transaction.objectStore("membership");
      let kept;
      readMembership(membership, (held) => {
        kept = held;
        if (held.incarnation === null && held.nonce === null) {
          kept = { incarnation: null, nonce };
          membership.put(kept, JOIN);
        }
      });
      await done;
      return { ...kept };
    },
    // PTake: an offer is kept where the store holds no incarnation and waits on the join of
    // `nonce`, and the requests of the incarnation are numbered from one.
    async keepOffer(incarnation, nonce) {
      const transaction = db.transaction("membership", "readwrite", STRICT);
      const done = finished(transaction);
      const membership = transaction.objectStore("membership");
      let kept;
      let recorded = false;
      readMembership(membership, (held) => {
        kept = held;
        if (held.incarnation !== null || held.nonce !== nonce) return;
        kept = { incarnation, nonce: null, next: 1 };
        recorded = true;
        membership.put(kept, JOIN);
      });
      await done;
      return { kept: { ...kept }, recorded };
    },
    // PFenced and D6: a fence lets go of the incarnation where the store holds it, and deletes
    // what was accepted under it, which it answers.
    async keepFenced(incarnation) {
      const transaction = db.transaction(["membership", "outbox", "values"], "readwrite", STRICT);
      const done = finished(transaction);
      const membership = transaction.objectStore("membership");
      let kept;
      let ended = false;
      const dropped = [];
      let values = [];
      readMembership(membership, (held) => {
        kept = held;
        if (held.incarnation !== incarnation) return;
        kept = NO_MEMBERSHIP;
        ended = true;
        membership.put(kept, JOIN);
        const presented = transaction.objectStore("values");
        const reading = presented.get(HELD);
        reading.onsuccess = () => {
          if (reading.result?.incarnation !== incarnation) return;
          values = Object.keys(reading.result.presented);
          presented.delete(HELD);
        };
        const cursor = transaction.objectStore("outbox").openCursor();
        cursor.onsuccess = () => {
          const at = cursor.result;
          if (!at) return;
          if (at.value.incarnation === incarnation) {
            dropped.push({ number: at.key, bytes: new Uint8Array(at.value.bytes) });
            at.delete();
          }
          at.continue();
        };
      });
      await done;
      return { kept: { ...kept }, ended, dropped, values };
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
  /** What the machine sent its server, oldest first, until the store accepted it. */
  #outgoing = [];
  #sending = false;
  /** The machine's last snapshot, its JSON text, and the listeners of the page's port. */
  #snapshot = null;
  #snapshotListeners = new Set();
  /** The data of each value the node presents, its JSON text, and the listeners of each. */
  #values = new Map();
  #valueListeners = new Map();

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

  async open() {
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
      public_key: toBase64(publicKey).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, ""),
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
   */
  async accept(envelope) {
    if (this.#closed) throw new NodeRefused("closed", "the node was closed");
    const numbered =
      this.#settings.instance === undefined ? null : (bytes, n) => this.#Client.numbered(bytes, n);
    const number = await this.#store.accept(Uint8Array.from(envelope), numbered);
    if (number === null) {
      throw new NodeRefused(
        "unjoined",
        "an instance's store holds no incarnation, and accepts nothing until the node is joined",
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

  /** The `keyid` of the node's key, once this page speaks. */
  keyId() {
    return this.#client ? this.#client.keyId() : null;
  }

  /**
   * The port the page's surface reaches the machine the node hosts by (D11), the `MachinePort`
   * of its declaration: `raise(name, data)` hands the machine an event, `data` the JSON text of
   * its payload or null; `subscribe(listener)` calls `listener` with the JSON text of the last
   * snapshot and of each one after it; `subscribeValue(value, listener)` with the JSON text of
   * the value the node presents now and of each it presents after it. Each subscription answers
   * a function that ends it.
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
    if (this.#machineTimer !== null) this.#platform.clearTimeout(this.#machineTimer);
    this.#machineTimer = null;
    this.#machine?.free();
    this.#machine = null;
    if (this.#client) {
      this.#stopping = true;
      const over = new Promise((resolve) => {
        this.#lanesOver = resolve;
      });
      this.#step(() => this.#client.stop());
      for (const lane of this.#lanes.values()) lane.abort?.abort(new DOMException("closed", "AbortError"));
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
      const kept = restored?.membership ?? NO_MEMBERSHIP;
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
    this.leading = true;
    this.#client = this.#makeClient(restored);
    for (const lane of LANES) this.#lanes.set(lane, { timer: null, abort: null, within: null, over: false });
    this.#emit({ tell: "leading" });
    this.#step(() => this.#client.started());
    // D11: the machine the node hosts starts as this page speaks, its state this page's.
    this.#startMachine();
    // ADR 0152, D7: what the store kept of the values is presented as the node speaks, as its
    // subscriptions resume from the cursors kept with it, to the machine too.
    for (const [value, data] of Object.entries(presentedOf(restored) ?? {})) {
      this.#publish({ tell: "notified", peer: this.#settings.server, value, data });
    }
    // D6: what any page accepted and the server does not hold yet is carried by this page now;
    // and the node asks for a persistent bucket, and publishes which it has, while it speaks.
    await this.#pull();
    const value = await persistence(this.#platform.storage);
    if (!this.#closed) this.#publish({ tell: "persisted", value });
    await released;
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
    } else if (message.kind === "event" && !this.leading) this.#tell(message.event);
    else if (message.kind === "raise" && this.leading) this.#raise(message.name, message.data);
    else if (message.kind === "snapshot" && !this.leading) this.#show(message.snapshot);
  }

  #publish(event) {
    this.#tell(event);
    this.#channel?.postMessage({ kind: "event", event });
    this.#toMachine(event);
  }

  #tell(event) {
    if (event.tell === "persisted") this.persisted = event.value;
    // D11: the values the node presents are what the port gives the page of each.
    if (event.tell === "notified") this.#present(event.value, JSON.stringify(event.data));
    else if (event.tell === "unsubscribed") this.#values.delete(event.value);
    else if (event.tell === "fenced") for (const value of event.values ?? []) this.#values.delete(value);
    this.#emit(event);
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
   * Make the change of the membership the core asked in one transaction of the store (D5), and
   * give the core what the store holds after it. What the store did is published once it is
   * written: an incarnation it took, or one it let go of with what was accepted under it (D6).
   * A store that failed is read again, and the core goes on under what it holds.
   */
  #keep({ lane, keep, nonce, incarnation }) {
    this.#storeTask(async () => {
      let kept;
      let published = null;
      try {
        if (keep === "nonce") {
          kept = await this.#store.keepNonce(nonce);
        } else if (keep === "offer") {
          const offered = await this.#store.keepOffer(incarnation, nonce);
          kept = offered.kept;
          if (offered.recorded) published = { tell: "joined", incarnation };
        } else {
          const fenced = await this.#store.keepFenced(incarnation);
          kept = fenced.kept;
          for (const { number } of fenced.dropped) this.#given.delete(number);
          if (fenced.ended) {
            published = {
              tell: "fenced",
              peer: this.#settings.server,
              envelopes: fenced.dropped.map(({ bytes }) => bytes),
              values: fenced.values,
            };
          }
        }
      } catch (error) {
        console.error("the node's store did not keep a change of the membership", error);
        kept = await this.#store.membership();
      }
      this.#step(() => this.#client.kept(lane, JSON.stringify(kept)));
      if (published) this.#publish(published);
    });
    // What the store holds that its core does not, after a fence of an incarnation another page
    // took the place of, goes to the core under the store's.
    if (keep === "fenced") this.#pull();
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
      case "held":
        return this.#keepHeld(effect.held);
      case "refused":
        return this.#refused(effect);
      case "unsent": {
        // What the page accepted stays the node's to carry until its server holds it (D6): it
        // goes to the core again, which carries it after the lane's wait. A node that stops
        // leaves it in the store for the page that speaks next.
        if (this.#stopping) return;
        const bytes = fromBase64(effect.envelope);
        return this.#step(() => this.#client.transmitted(bytes));
      }
      default: {
        const { tell, peer, words } = effect;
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
   * The server refused `envelope` for good (ADR 0181, D13): it is a dead letter. The store lets
   * the oldest accepted one it is go, so no page carries it again, and once that is written the
   * node publishes the refusal, once.
   */
  #refused({ peer, envelope, status }) {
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
      if (done) this.#publish({ tell: "refused", peer, envelope: bytes, status });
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
  }

  /** The event `name` with `data`, the JSON text of its payload or null, raised by a page. */
  #raise(name, data) {
    if (this.#closed) throw new NodeRefused("closed", "the node was closed");
    if (this.leading && this.#machine) {
      this.#machineStep(() => this.#machine.raise(name, data ?? "", this.#platform.now()));
    } else {
      this.#channel.postMessage({ kind: "raise", name, data });
    }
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
    if (effect.send !== undefined) {
      this.#outgoing.push(fromBase64(effect.send));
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
    if (this.#sending) return;
    this.#sending = true;
    (async () => {
      try {
        while (this.#outgoing.length > 0 && !this.#closed) {
          try {
            await this.accept(this.#outgoing[0]);
          } catch (error) {
            if (error instanceof NodeRefused && error.code === "unjoined") return;
            console.error("the node did not accept what its machine sent", error);
          }
          this.#outgoing.shift();
        }
      } finally {
        this.#sending = false;
      }
    })();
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
    this.#machineStep(() => this.#machine.told(JSON.stringify(tell), this.#platform.now()));
    if (event.tell === "arrived") this.held(event.mark);
  }

  /** The machine's snapshot `snapshot`, its JSON text, is the one the port gives. */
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

  /** The node presents `data`, the JSON text, of the value `value`. */
  #present(value, data) {
    this.#values.set(value, data);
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
    if (this.#stopping) abort.abort(new DOMException("closed", "AbortError"));
    let timedOut = false;
    const over = () => {
      timedOut = true;
      abort.abort(new DOMException("the exchange took longer than its bound", "TimeoutError"));
    };
    let timer = this.#platform.setTimeout(over, timeout_ms);
    const ends = this.#platform.now() + timeout_ms;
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
    if (method === "DELETE") init.keepalive = true;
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

// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A deployment kept in step with another system both ways (docs/adr/0243;
//! tests/server/deployments/outside, whose documents are tests/server/documents/outside): what it
//! brings that is no document, the other system it is run against, and what reads its store back.
//!
//! - **What the deployment brings.** [`Body`] is the body of the seam `tracker`: it reads what the
//!   tracker answered and says what became of the call. [`World`] is the world below it: it writes
//!   the requests of the tracker's interface and hands them to the exchange the server gives it
//!   (`exchanges: true`), under the call they are made for. Neither keeps, repeats, keys or
//!   authenticates a request: the reference host does (docs/adr/0150).
//! - **The other system.** [`TrackerServer`] is a tracker that speaks HTTP in the scenario's
//!   process, so that it goes on while the server is killed. It asks for a token, makes an item for
//!   a `POST` once per idempotency key, answers a repeat from its record, says what changed after a
//!   cursor, and has people of its own who make items and work on them. Until it is told to settle
//!   ([`TrackerServer::settle`]) it is busy, drops a request, or loses an answer after it did what it
//!   was asked, by chance.
//! - **What is read back.** [`Kept`] opens the server's sealed store and reads the stream of the
//!   tracker's changes, the answers said back, the requests still kept, and the read model.

use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use sce_forge_runtime::portable::{Inline, SceBytes, SceString};
use sce_rust_crypto::keyring::Keyring;
use sce_rust_crypto::random::SystemRandom;
use sce_rust_crypto::sealed::{Sealed, SealingKeys};
use sce_rust_crypto::wrap::KeyEncryptionKey;
use sce_rust_mesh::checkpoint;
use sce_rust_runtime::json::{self, Value};
use sce_rust_runtime::record_cbor;
use sce_rust_runtime::saved_state::SavedState;
use sce_rust_server::{CallIdentity, Exchange, ExchangingWorld, Params};
use sce_rust_session_store::{ExchangeStore, JournalStore, KeptIdentity, SqliteStore, Stream};

use crate::clock::wall_ms;
use crate::draw::Draw;
use crate::servers::outside::program::answered::Answered;
use crate::servers::outside::program::create_answer::CreateAnswerPayload;
use crate::servers::outside::program::create_outcome::CreateOutcome;
use crate::servers::outside::program::item_changed::ItemChangedPayload;
use crate::servers::outside::program::pull_outcome::PullOutcome;
use crate::servers::outside::program::pulled::PulledPayload;
use crate::servers::outside::program::tracker::{
    Tracker, TrackerBytesJournalCursor, TrackerChangesChange, TrackerChangesEntry,
    TrackerChangesPage, TrackerText32, TrackerText64, TrackerText8192, TrackerWorld,
};

/// The machine a client places orders with, the one that carries them out, and the read model.
pub const ORDERS: &str = "orders";
pub const ORDER_OUT: &str = "order_out";
pub const BOARD: &str = "board";

/// The seam, as the server's configuration names it, and the credential its requests present.
pub const SEAM: &str = "tracker";
pub const CREDENTIAL: &str = "tracker";

/// The observed stream of the tracker's changes.
pub const ITEMS: &str = "items";

/// The request that places an order (`{"order", "title"}`), which is answered `{"order"}`.
pub const PLACE: &str = "service.request.place";

/// The data of a [`PLACE`] request.
pub fn place_data(order: &str, title: &str) -> String {
    format!(
        r#"{{"order":{},"title":{}}}"#,
        json::quote(order),
        json::quote(title)
    )
}

/// The one address the deployment lets the server's requests reach (`destinations:`), where the
/// tracker of a scenario listens.
const ADDRESS: &str = "127.0.0.1:9461";

/// What the configuration states for the seam: where the tracker is.
pub fn seam_values() -> String {
    format!(r#"{{"url": "http://{ADDRESS}"}}"#)
}

/// How long an exchange may take with its attempts, below the `<sce:returns within>` of the
/// operations it is made for.
const WITHIN_MS: u64 = 20_000;

/// The world below the seam: where the tracker is.
#[derive(Debug, Clone)]
pub struct World {
    url: Arc<str>,
}

impl ExchangingWorld for World {
    type OfSession = Asking;

    /// The tracker the configuration states, `{"url": <where its interface is>}`.
    fn open(values: &Value) -> Result<World, String> {
        match values.member("url") {
            Some(Value::Text(url)) => Ok(World {
                url: Arc::from(url.trim_end_matches('/')),
            }),
            other => Err(format!("`url` is {other:?}, not where the tracker is")),
        }
    }

    fn of_session(&self, exchange: Exchange) -> Asking {
        Asking {
            url: Arc::clone(&self.url),
            exchange,
            answer: SceString::new(),
        }
    }
}

/// The world of one session: its exchange with the tracker, and what the tracker said last.
#[derive(Debug)]
pub struct Asking {
    url: Arc<str>,
    exchange: Exchange,
    answer: TrackerText8192,
}

impl Asking {
    /// Ask the tracker `method` of `path`, with `body` in JSON where there is one, for the call
    /// `asked`. `keyed` is whether the tracker is to do it once however often it is asked, which a
    /// request that reads needs no key for.
    fn ask(&mut self, asked: &CallIdentity, method: &str, path: &str, body: &str) -> Answered {
        let keyed = !body.is_empty();
        let url = format!("{}{path}", self.url);
        let request: Params = [
            ("method", method),
            ("url", url.as_str()),
            (
                "headers",
                if keyed {
                    "Content-Type: application/json"
                } else {
                    ""
                },
            ),
            ("body", body),
            ("retry_max", "2"),
            ("retry_initial_ms", "50"),
            ("retry_max_ms", "500"),
            ("retry_multiplier_milli", "2000"),
            ("idempotent", if keyed { "true" } else { "false" }),
            ("credential", CREDENTIAL),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
        let made = self.exchange.make(asked, &request, Some(WITHIN_MS));
        let Ok(answer) = SceString::from_text(&made.body) else {
            return Answered::Refused;
        };
        self.answer = answer;
        answered(&made.error, made.status)
    }
}

/// How the tracker answered an exchange that ended with `error`, empty where a server answered, and
/// `status`.
fn answered(error: &str, status: u16) -> Answered {
    match (error, status) {
        ("", 200..=299) => Answered::Served,
        ("", 410) => Answered::Gone,
        ("", 408 | 409 | 429 | 502..=504) => Answered::Unavailable,
        ("outcome_unknown", _) => Answered::Unknown,
        ("network" | "unavailable" | "credential_unavailable", _) => Answered::Unavailable,
        _ => Answered::Refused,
    }
}

impl TrackerWorld for Asking {
    type Call = CallIdentity;

    fn call(&mut self, identity: &[u8]) -> CallIdentity {
        CallIdentity::read(identity).expect("the engine names every call it makes")
    }

    fn read_changes(
        &mut self,
        asked: CallIdentity,
        cursor: &TrackerBytesJournalCursor,
        most: u16,
    ) -> Answered {
        // The tracker's cursors are digits, and the empty one reads its log from the start.
        let Ok(after) = std::str::from_utf8(cursor.as_slice()) else {
            return Answered::Refused;
        };
        self.ask(
            &asked,
            "GET",
            &format!("/changes?after={after}&most={most}"),
            "",
        )
    }

    fn post_item(
        &mut self,
        asked: CallIdentity,
        order: &TrackerText32,
        title: &TrackerText64,
    ) -> Answered {
        self.ask(
            &asked,
            "POST",
            "/items",
            &place_data(order.as_str(), title.as_str()),
        )
    }

    fn answer(&mut self) -> TrackerText8192 {
        self.answer.clone()
    }
}

/// The seam's body: what the tracker's answers say, as the seam's records.
#[derive(Debug, Default)]
pub struct Body;

impl<W: TrackerWorld> Tracker<W> for Body {
    fn changes(
        &mut self,
        world: &mut W,
        call: W::Call,
        page: &mut TrackerChangesPage,
        cursor: &TrackerBytesJournalCursor,
        most: u16,
    ) -> PulledPayload<Inline> {
        let outcome = match world.read_changes(call, cursor, most) {
            Answered::Served => match read_page(world.answer().as_str(), usize::from(most)) {
                Some(read) => {
                    let changes = u16::try_from(read.entries.len())
                        .expect("a page of at most `most` changes is counted in 16 bits");
                    for entry in read.entries {
                        page.push(entry)
                            .expect("the document asks for no more than a page of the journal");
                    }
                    return PulledPayload {
                        outcome: PullOutcome::Pulled,
                        next: read.next,
                        more: read.more,
                        changes,
                    };
                }
                None => PullOutcome::Malformed,
            },
            Answered::Gone => PullOutcome::CursorExpired,
            Answered::Unavailable => PullOutcome::Unavailable,
            Answered::Refused | Answered::Unknown => PullOutcome::Refused,
        };
        PulledPayload {
            outcome,
            next: SceBytes::new(),
            more: false,
            changes: 0,
        }
    }

    fn create(
        &mut self,
        world: &mut W,
        call: W::Call,
        order: &TrackerText32,
        title: &TrackerText64,
    ) -> CreateAnswerPayload<Inline> {
        let outcome = match world.post_item(call, order, title) {
            Answered::Served => {
                let said = json::parse(world.answer().as_str()).ok();
                match said.as_ref().and_then(|said| text(said, "item")) {
                    Some(item) => {
                        return CreateAnswerPayload {
                            outcome: CreateOutcome::Created,
                            item,
                        }
                    }
                    None => CreateOutcome::Refused,
                }
            }
            Answered::Unavailable => CreateOutcome::Unavailable,
            Answered::Unknown => CreateOutcome::Unknown,
            Answered::Refused | Answered::Gone => CreateOutcome::Refused,
        };
        CreateAnswerPayload {
            outcome,
            item: SceString::new(),
        }
    }
}

/// A page of the tracker's log, as its answer says it.
struct ReadPage {
    entries: Vec<TrackerChangesEntry>,
    next: TrackerBytesJournalCursor,
    more: bool,
}

/// The page `answer` says, of at most `most` changes; `None` for a text that is none, or that holds
/// a change of no schema of the stream.
fn read_page(answer: &str, most: usize) -> Option<ReadPage> {
    let said = json::parse(answer).ok()?;
    let Some(Value::Array(changes)) = said.member("changes") else {
        return None;
    };
    let entries: Vec<TrackerChangesEntry> = changes.iter().map(entry_of).collect::<Option<_>>()?;
    let (Some(Value::Text(next)), Some(Value::Bool(more))) =
        (said.member("next"), said.member("more"))
    else {
        return None;
    };
    (entries.len() <= most).then_some(ReadPage {
        entries,
        next: SceBytes::from_slice(next.as_bytes()).ok()?,
        more: *more,
    })
}

/// A change as the page of a call carries it: named by the tracker's id of the item and its
/// revision of the log.
fn entry_of(change: &Value) -> Option<TrackerChangesEntry> {
    let Some(Value::Number(revision)) = change.member("revision") else {
        return None;
    };
    let Some(Value::Number(at)) = change.member("at") else {
        return None;
    };
    Some(TrackerChangesEntry {
        origin: text(change, "item")?,
        version: SceBytes::from_slice(revision.as_bytes()).ok()?,
        change: TrackerChangesChange::Changed(ItemChangedPayload {
            item: text(change, "item")?,
            order: text(change, "order")?,
            title: text(change, "title")?,
            state: text(change, "state")?,
            at: at.parse().ok()?,
        }),
    })
}

/// The text the member `name` of `value` holds, within its bound.
fn text<const N: usize>(value: &Value, name: &str) -> Option<SceString<N, Inline>> {
    match value.member(name) {
        Some(Value::Text(text)) => SceString::from_text(text).ok(),
        _ => None,
    }
}

/// An item of the tracker as it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The tracker's id of it.
    pub item: String,
    /// The order it was made for, empty for one the tracker's people made.
    pub order: String,
    pub title: String,
    pub state: String,
}

/// What an item's state goes through, by the hands of the tracker's people.
const STATES: [&str; 3] = ["open", "started", "done"];

/// A change of the tracker's log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The item as the change left it.
    pub to: Item,
    /// The place of the change in the log, from 1, which it states as the change's version.
    pub revision: u64,
    pub at_ms: i64,
}

/// What a [`TrackerServer`] did, for the line a scenario ends with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    pub requests: u64,
    pub busy: u64,
    pub dropped: u64,
    pub lost: u64,
    /// The requests under a key it had done what it asked of.
    pub repeats: u64,
}

/// How many items the tracker's people make.
const OF_ITS_PEOPLE: usize = 4;

/// How many changes a page of the tracker's log holds at most.
const PAGE: usize = 4;

/// How long the tracker waits for its address, which the deployment fixes: another run of a
/// scenario on the machine holds it for as long as it runs.
const ADDRESS_PATIENCE: Duration = Duration::from_secs(900);

/// How long the tracker waits for the rest of a request.
const REQUEST_PATIENCE: Duration = Duration::from_secs(30);

/// The tracker's books.
struct Books {
    draw: Draw,
    /// The value of the `Authorization` it takes.
    presented: String,
    settled: bool,
    log: Vec<Change>,
    items: Vec<Item>,
    /// What it did under each idempotency key: the body it was asked with, and its answer.
    done: BTreeMap<String, (String, String)>,
    tally: Tally,
    /// What a client of it did that it must not.
    wrongs: Vec<String>,
}

impl Books {
    fn new(seed: u64, token: &str) -> Books {
        Books {
            draw: Draw::new(seed),
            presented: format!("Bearer {token}"),
            settled: false,
            log: Vec::new(),
            items: Vec::new(),
            done: BTreeMap::new(),
            tally: Tally::default(),
            wrongs: Vec::new(),
        }
    }

    /// Answer `request` with a status and a body, or with none: the connection is then closed.
    fn take(&mut self, request: &Request) -> Option<(u16, String)> {
        self.tally.requests += 1;
        if request.header("authorization") != Some(self.presented.as_str()) {
            self.wrongs
                .push(format!("{} without the token", request.line()));
            return Some((401, "{}".to_string()));
        }
        // Of a hundred requests until it settles, twelve find it busy, six reach it for nothing,
        // and of twelve the answer is lost.
        let fate = if self.settled {
            100
        } else {
            self.draw.below(100)
        };
        match fate {
            0..=11 => {
                self.tally.busy += 1;
                return Some((503, "{}".to_string()));
            }
            12..=17 => {
                self.tally.dropped += 1;
                return None;
            }
            _ => {}
        }
        let answer = match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/changes") => self.changes(request),
            ("POST", "/items") => self.make(request),
            _ => {
                self.wrongs
                    .push(format!("{} is no request", request.line()));
                (404, "{}".to_string())
            }
        };
        if (18..=29).contains(&fate) {
            self.tally.lost += 1;
            return None;
        }
        Some(answer)
    }

    /// The changes after the cursor the request names, the tracker's people having done some of
    /// their work before.
    fn changes(&mut self, request: &Request) -> (u16, String) {
        self.work();
        let asked = |name: &str| request.query(name).unwrap_or_default();
        let after = match asked("after") {
            "" => Ok(0),
            digits => digits.parse::<usize>(),
        };
        let (Ok(after), Ok(most)) = (after, asked("most").parse::<usize>()) else {
            self.wrongs.push(format!("{} asks nothing", request.line()));
            return (400, "{}".to_string());
        };
        let start = after.min(self.log.len());
        let end = (start + most.min(PAGE)).min(self.log.len());
        let changes: Vec<String> = self.log[start..end].iter().map(written).collect();
        let answer = format!(
            r#"{{"changes": [{}], "next": "{end}", "more": {}}}"#,
            changes.join(", "),
            end < self.log.len()
        );
        (200, answer)
    }

    /// Make the item the request asks for, once for its key.
    fn make(&mut self, request: &Request) -> (u16, String) {
        let Some(key) = request.header("idempotency-key").map(str::to_string) else {
            self.wrongs
                .push("an item asked for under no key".to_string());
            return (400, "{}".to_string());
        };
        if let Some((body, answer)) = self.done.get(&key) {
            if *body == request.body {
                self.tally.repeats += 1;
                return (200, answer.clone());
            }
            self.wrongs.push(format!(
                "one key asks with {body} and with {}",
                request.body
            ));
            return (422, "{}".to_string());
        }
        let said = json::parse(&request.body).unwrap_or(Value::Null);
        let (Some(Value::Text(order)), Some(Value::Text(title))) =
            (said.member("order"), said.member("title"))
        else {
            self.wrongs
                .push(format!("an item asked for by {}", request.body));
            return (400, "{}".to_string());
        };
        let item = self.add(order.clone(), title.clone());
        let answer = format!(r#"{{"item": {}}}"#, json::quote(&item));
        self.done
            .insert(key, (request.body.clone(), answer.clone()));
        (201, answer)
    }

    /// A new item, open; its id.
    fn add(&mut self, order: String, title: String) -> String {
        let item = Item {
            item: format!("T-{}", self.items.len() + 1),
            order,
            title,
            state: STATES[0].to_string(),
        };
        self.items.push(item.clone());
        self.log(item.clone());
        item.item
    }

    fn log(&mut self, to: Item) {
        let revision = self.log.len() as u64 + 1;
        let at_ms = i64::try_from(wall_ms()).unwrap_or(i64::MAX);
        self.log.push(Change {
            to,
            revision,
            at_ms,
        });
    }

    /// What the tracker's people do between two readings of its log: make an item of their own, or
    /// take one a step further. Once it settles they finish what is there, a step at a time.
    fn work(&mut self) {
        let own = self
            .items
            .iter()
            .filter(|item| item.order.is_empty())
            .count();
        if !self.settled {
            if own < OF_ITS_PEOPLE && self.draw.chance(20) {
                self.add(String::new(), format!("a matter of the tracker's, {own}"));
                return;
            }
            if self.draw.chance(50) {
                return;
            }
        }
        let open: Vec<usize> = (0..self.items.len())
            .filter(|at| !self.items[*at].is_done())
            .collect();
        if open.is_empty() {
            return;
        }
        let at = *self.draw.pick(&open);
        let item = &mut self.items[at];
        let step = STATES.iter().position(|state| *state == item.state);
        item.state = STATES[step.map_or(0, |step| step + 1)].to_string();
        let to = item.clone();
        self.log(to);
    }
}

impl Item {
    fn is_done(&self) -> bool {
        self.state == STATES[STATES.len() - 1]
    }
}

/// `change` as the tracker's log writes it.
fn written(change: &Change) -> String {
    let Item {
        item,
        order,
        title,
        state,
    } = &change.to;
    format!(
        r#"{{"item": {}, "order": {}, "title": {}, "state": {}, "revision": {}, "at": {}}}"#,
        json::quote(item),
        json::quote(order),
        json::quote(title),
        json::quote(state),
        change.revision,
        change.at_ms
    )
}

/// A tracker that serves HTTP in the scenario's process. See the module documentation.
pub struct TrackerServer {
    books: Arc<Mutex<Books>>,
    closing: Arc<AtomicBool>,
    serving: Option<JoinHandle<()>>,
}

impl TrackerServer {
    /// A tracker that takes the requests that present `token` and draws what it does from `seed`,
    /// once its address is free.
    pub fn open(seed: u64, token: &str) -> TrackerServer {
        let deadline = Instant::now() + ADDRESS_PATIENCE;
        let listener = loop {
            match TcpListener::bind(ADDRESS) {
                Ok(listener) => break listener,
                Err(error)
                    if error.kind() == io::ErrorKind::AddrInUse && Instant::now() < deadline =>
                {
                    thread::sleep(Duration::from_millis(200));
                }
                Err(error) => panic!("the tracker's address {ADDRESS} was not taken: {error}"),
            }
        };
        let books = Arc::new(Mutex::new(Books::new(seed, token)));
        let closing = Arc::new(AtomicBool::new(false));
        let serving = {
            let (books, closing) = (Arc::clone(&books), Arc::clone(&closing));
            thread::spawn(move || {
                for stream in listener.incoming() {
                    if closing.load(Ordering::SeqCst) {
                        return;
                    }
                    let Ok(stream) = stream else { continue };
                    let books = Arc::clone(&books);
                    // A client that was killed leaves its request half written, or its answer
                    // unread: neither is the tracker's to report.
                    thread::spawn(move || {
                        let _ = serve(&stream, &books);
                    });
                }
            })
        };
        TrackerServer {
            books,
            closing,
            serving: Some(serving),
        }
    }

    fn books(&self) -> MutexGuard<'_, Books> {
        lock(&self.books)
    }

    /// From now on it answers every request, and its people make no item more and finish what is
    /// there.
    pub fn settle(&self) {
        self.books().settled = true;
    }

    /// Whether it settled and its people finished every item.
    pub fn is_settled(&self) -> bool {
        let books = self.books();
        books.settled && books.items.iter().all(Item::is_done)
    }

    /// Every item, in the order made.
    pub fn items(&self) -> Vec<Item> {
        self.books().items.clone()
    }

    /// Its whole log.
    pub fn log(&self) -> Vec<Change> {
        self.books().log.clone()
    }

    pub fn tally(&self) -> Tally {
        self.books().tally
    }

    /// What the deployment asked that it must not: without the token, under no key, two bodies
    /// under one key.
    pub fn wrongs(&self) -> Vec<String> {
        self.books().wrongs.clone()
    }
}

impl Drop for TrackerServer {
    fn drop(&mut self) {
        self.closing.store(true, Ordering::SeqCst);
        // The one that waits for a connection is given one.
        let _ = TcpStream::connect(ADDRESS);
        if let Some(serving) = self.serving.take() {
            let _ = serving.join();
        }
    }
}

/// No holder of the lock leaves the books half written but one that panicked, whose panic the
/// scenario sees by what the books then lack.
fn lock(books: &Mutex<Books>) -> MutexGuard<'_, Books> {
    books.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Take one request from `stream` and answer it, or close the connection in its place.
fn serve(stream: &TcpStream, books: &Mutex<Books>) -> io::Result<()> {
    stream.set_read_timeout(Some(REQUEST_PATIENCE))?;
    let request = Request::read(&mut BufReader::new(stream))?;
    let Some((status, body)) = lock(books).take(&request) else {
        return Ok(());
    };
    let mut stream = stream;
    write!(
        stream,
        "HTTP/1.1 {status} Answered\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )?;
    stream.flush()
}

/// A request as the tracker reads it: its headers by their names in lower case.
struct Request {
    method: String,
    path: String,
    asked: String,
    headers: BTreeMap<String, String>,
    body: String,
}

impl Request {
    /// The request `from` begins with (RFC 9112), its body of the length it states.
    fn read(from: &mut impl BufRead) -> io::Result<Request> {
        let mut line = String::new();
        from.read_line(&mut line)?;
        let mut words = line.split_ascii_whitespace();
        let (Some(method), Some(target)) = (words.next(), words.next()) else {
            return Err(io::ErrorKind::InvalidData.into());
        };
        let (path, asked) = target.split_once('?').unwrap_or((target, ""));
        let (method, path, asked) = (method.to_string(), path.to_string(), asked.to_string());
        let mut headers = BTreeMap::new();
        loop {
            let mut line = String::new();
            if from.read_line(&mut line)? == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                headers.insert(name.to_ascii_lowercase(), value.trim().to_string());
            }
        }
        let length = headers
            .get("content-length")
            .map_or(Ok(0), |digits| digits.parse())
            .map_err(|_| io::ErrorKind::InvalidData)?;
        let mut body = vec![0; length];
        from.read_exact(&mut body)?;
        Ok(Request {
            method,
            path,
            asked,
            headers,
            body: String::from_utf8(body).map_err(|_| io::ErrorKind::InvalidData)?,
        })
    }

    fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).map(String::as_str)
    }

    /// The value the query gives `name`.
    fn query(&self, name: &str) -> Option<&str> {
        self.asked
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(named, _)| *named == name)
            .map(|(_, value)| value)
    }

    fn line(&self) -> String {
        format!("{} {}?{}", self.method, self.path, self.asked)
    }
}

/// The schemas of the entries read back, and the description of each one's record
/// (`sce_build::forge::payload_record::describe`).
const CHANGED: &str = "tracker.item_changed";
const CHANGED_RECORD: &str = r#"{"record":[["item",false,{"text":16},null],["order",false,{"text":32},null],["title",false,{"text":64},null],["state",false,{"text":16},null],["at",false,{"int":64},null]]}"#;
const CREATED: &str = "item.created";
const CREATED_RECORD: &str =
    r#"{"record":[["order",false,{"text":32},null],["item",false,{"text":16},null]]}"#;

/// The read model as the last durable checkpoint of the board keeps it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Board {
    /// The title of each order placed.
    pub orders: BTreeMap<String, String>,
    /// The item of each order carried out.
    pub carried: BTreeMap<String, String>,
    /// The orders the tracker holds no item for.
    pub not_carried: Vec<String>,
    /// Every item, by its id.
    pub items: BTreeMap<String, Item>,
}

impl Board {
    fn from_state(state: &SavedState) -> Result<Board, String> {
        let mut board = Board::default();
        for (order, title) in entries(state, "orders")? {
            board.orders.insert(as_text(order)?, as_text(title)?);
        }
        for (order, item) in entries(state, "carried")? {
            board.carried.insert(as_text(order)?, as_text(item)?);
        }
        board.not_carried = crate::shape::texts(state, "not_carried")?;
        for (id, item) in entries(state, "items")? {
            board.items.insert(as_text(id)?, item_of(item)?);
        }
        Ok(board)
    }
}

/// The entries of the map variable `name` of `state`, each `[key, value]`.
fn entries<'s>(state: &'s SavedState, name: &str) -> Result<Vec<(&'s Value, &'s Value)>, String> {
    let Ok(Value::Array(saved)) = state.variable(name) else {
        return Err(format!("the board keeps no map {name}"));
    };
    saved
        .iter()
        .map(|entry| match entry {
            Value::Array(pair) if pair.len() == 2 => Ok((&pair[0], &pair[1])),
            other => Err(format!("an entry of {name} is {other:?}")),
        })
        .collect()
}

fn as_text(value: &Value) -> Result<String, String> {
    match value {
        Value::Text(text) => Ok(text.clone()),
        other => Err(format!("{other:?} is no text")),
    }
}

/// The item a record of [`CHANGED`] says.
fn item_of(record: &Value) -> Result<Item, String> {
    let member = |name: &str| as_text(record.member(name).unwrap_or(&Value::Null));
    Ok(Item {
        item: member("item")?,
        order: member("order")?,
        title: member("title")?,
        state: member("state")?,
    })
}

/// The store the server kept, opened by the key its keys are wrapped under.
pub struct Kept {
    file: SqliteStore,
    keys: SealingKeys,
}

impl Kept {
    /// The store at `path`, which a server opened before, wrapped under `wrapping`.
    pub fn open(path: &Path, wrapping: [u8; 32]) -> Result<Kept, String> {
        let file = SqliteStore::open(path).map_err(|failure| failure.to_string())?;
        let ring = Keyring::new(
            Box::new(file.of_machine("")),
            Box::new(KeyEncryptionKey::new(wrapping)),
        );
        let keys = SealingKeys::from_keyring(&ring, wall_ms(), &mut SystemRandom)
            .map_err(|error| error.to_string())?;
        Ok(Kept { file, keys })
    }

    fn of(&self, machine: &str) -> Sealed<SqliteStore> {
        Sealed::new(self.file.of_machine(machine), self.keys.clone())
    }

    /// The read model; empty before the board's first checkpoint.
    pub fn board(&self) -> Result<Board, String> {
        // The one session of a pool that is keyed by nothing has the empty key.
        match checkpoint::load(&self.of(BOARD), "").map_err(|error| error.to_string())? {
            Some(loaded) => Board::from_state(&loaded.checkpoint.state),
            None => Ok(Board::default()),
        }
    }

    /// Every entry of `stream` of the schema `schema`, read by `description`, with its origin, its
    /// version and the moment it holds from; refused for an entry of another schema.
    fn stream(
        &self,
        stream: Stream<'_>,
        schema: &str,
        description: &str,
    ) -> Result<Vec<Entry>, String> {
        let store = self.of(BOARD);
        let mut read = Vec::new();
        let mut after = 0;
        loop {
            let page = store
                .stream(stream, after, 256)
                .map_err(|failure| failure.to_string())?;
            let Some(last) = page.entries.last().map(|entry| entry.position) else {
                return Ok(read);
            };
            for entry in page.entries {
                let at = entry.position;
                if entry.schema != schema {
                    return Err(format!("the entry at {at} is of {}", entry.schema));
                }
                let record = record_cbor::decode(&entry.data, description)
                    .map_err(|refusal| format!("the entry at {at}: {refusal:?}"))?;
                read.push(Entry {
                    record: json::parse(&record).map_err(|error| error.to_string())?,
                    origin: entry.origin.unwrap_or_default(),
                    version: entry.version,
                    valid_ms: entry.valid_ms,
                });
            }
            after = last;
        }
    }

    /// The tracker's changes as the observed stream holds them, in its order: each under the item
    /// and the revision it was appended for.
    pub fn changes(&self) -> Result<Vec<Change>, String> {
        self.stream(Stream::Observed { name: ITEMS }, CHANGED, CHANGED_RECORD)?
            .into_iter()
            .map(|entry| {
                let to = item_of(&entry.record)?;
                if entry.origin != to.item {
                    return Err(format!("{to:?} is an entry of {}", entry.origin));
                }
                let revision = std::str::from_utf8(&entry.version)
                    .ok()
                    .and_then(|digits| digits.parse().ok())
                    .ok_or_else(|| format!("{to:?} is of the version {:?}", entry.version))?;
                Ok(Change {
                    to,
                    revision,
                    at_ms: entry.valid_ms.ok_or("a change holds from no moment")?,
                })
            })
            .collect()
    }

    /// The items the tracker is said to have made for `order`, each as often as it was said.
    pub fn said_of(&self, order: &str) -> Result<Vec<String>, String> {
        let stream = Stream::Session {
            machine: ORDER_OUT,
            key: order,
        };
        self.stream(stream, CREATED, CREATED_RECORD)?
            .iter()
            .map(|entry| as_text(entry.record.member("item").unwrap_or(&Value::Null)))
            .collect()
    }

    /// The operations whose request is still kept.
    pub fn requests(&self) -> Result<Vec<KeptIdentity>, String> {
        let kept = self
            .of("")
            .requests_after(None, usize::MAX)
            .map_err(|failure| failure.to_string())?;
        Ok(kept.into_iter().map(|(identity, _)| identity).collect())
    }
}

/// An entry of a stream read back.
struct Entry {
    record: Value,
    origin: String,
    version: Vec<u8>,
    valid_ms: Option<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tracker of one answer, which says how it answered beside it.
    struct Says(Answered, &'static str);

    impl TrackerWorld for Says {
        type Call = ();

        fn call(&mut self, _: &[u8]) {}

        fn read_changes(&mut self, (): (), _: &TrackerBytesJournalCursor, _: u16) -> Answered {
            self.0
        }

        fn post_item(&mut self, (): (), _: &TrackerText32, _: &TrackerText64) -> Answered {
            self.0
        }

        fn answer(&mut self) -> TrackerText8192 {
            SceString::from_text(self.1).expect("an answer within its bound")
        }
    }

    /// What the body makes of `answered` with `answer` to a pull of at most two changes: the
    /// outcome, how many changes the page holds, the cursor and whether there is more.
    fn pulled(answered: Answered, answer: &'static str) -> (PullOutcome, usize, Vec<u8>, bool) {
        let mut page = TrackerChangesPage::new();
        let record = Body.changes(
            &mut Says(answered, answer),
            (),
            &mut page,
            &SceBytes::new(),
            2,
        );
        assert_eq!(usize::from(record.changes), page.as_slice().len());
        (
            record.outcome,
            page.as_slice().len(),
            record.next.as_slice().to_vec(),
            record.more,
        )
    }

    /// A page is taken whole or not at all: a change of no schema of the stream, or more changes
    /// than were asked for, leave the page and the cursor empty, so the pull stops where it was.
    /// Red if the changes read before the bad one are kept.
    #[test]
    fn a_page_of_the_log_is_taken_whole_or_not_at_all() {
        const ONE: &str = r#"{"changes": [{"item": "T-1", "order": "", "title": "t", "state": "open", "revision": 1, "at": 5}], "next": "1", "more": true}"#;
        assert_eq!(
            pulled(Answered::Served, ONE),
            (PullOutcome::Pulled, 1, b"1".to_vec(), true)
        );
        for bad in [
            "no JSON",
            r#"{"changes": [], "next": 1, "more": false}"#,
            r#"{"changes": [{"item": "T-1", "order": "", "title": "t", "state": "open", "revision": 1, "at": 5}, {"item": "T-1"}], "next": "2", "more": false}"#,
            r#"{"changes": [{"item": "a name past sixteen bytes", "order": "", "title": "t", "state": "open", "revision": 1, "at": 5}], "next": "1", "more": false}"#,
        ] {
            assert_eq!(
                pulled(Answered::Served, bad),
                (PullOutcome::Malformed, 0, Vec::new(), false),
                "{bad}"
            );
        }
        for (answered, outcome) in [
            (Answered::Gone, PullOutcome::CursorExpired),
            (Answered::Unavailable, PullOutcome::Unavailable),
            (Answered::Refused, PullOutcome::Refused),
            (Answered::Unknown, PullOutcome::Refused),
        ] {
            assert_eq!(pulled(answered, ONE), (outcome, 0, Vec::new(), false));
        }
    }

    /// The status and the code of an exchange decide whether the call is made again. Red if a
    /// busy tracker is taken for one that refuses, whose order is then never carried out.
    #[test]
    fn an_answer_that_is_expected_to_pass_is_asked_again() {
        for (error, status, says) in [
            ("", 201, Answered::Served),
            ("", 410, Answered::Gone),
            ("", 401, Answered::Refused),
            ("", 503, Answered::Unavailable),
            ("", 409, Answered::Unavailable),
            ("network", 0, Answered::Unavailable),
            ("credential_unavailable", 0, Answered::Unavailable),
            ("credential_refused", 0, Answered::Refused),
            ("outcome_unknown", 0, Answered::Unknown),
        ] {
            assert_eq!(answered(error, status), says, "{error} {status}");
        }
        let create = |answered, answer| {
            let made = Body.create(
                &mut Says(answered, answer),
                (),
                &SceString::new(),
                &SceString::new(),
            );
            (made.outcome, made.item.as_str().to_string())
        };
        assert_eq!(
            create(Answered::Served, r#"{"item": "T-9"}"#),
            (CreateOutcome::Created, "T-9".to_string())
        );
        assert_eq!(
            create(Answered::Served, "{}"),
            (CreateOutcome::Refused, String::new())
        );
        assert_eq!(
            create(Answered::Unavailable, ""),
            (CreateOutcome::Unavailable, String::new())
        );
    }

    /// The tracker of a scenario does what a key asks once, answers a repeat from its record, and
    /// says what a client of it did wrong; once it settles its people finish every item and each
    /// step is a change of its log. Red if a repeat makes another item: the scenario would then
    /// blame the deployment.
    #[test]
    fn a_tracker_makes_an_item_once_for_its_key() {
        let mut books = Books::new(7, "a-token");
        books.settled = true;
        let request = |line: &str, headers: &[&str], body: &str| {
            let head: String = headers
                .iter()
                .map(|header| format!("{header}\r\n"))
                .collect();
            let text = format!(
                "{line} HTTP/1.1\r\nAuthorization: Bearer a-token\r\n{head}Content-Length: {}\r\n\
                 \r\n{body}",
                body.len()
            );
            Request::read(&mut text.as_bytes()).expect("a request")
        };
        let place = place_data("o1", "a title");
        let asks = request("POST /items", &["Idempotency-Key: k1"], &place);
        let made = r#"{"item": "T-1"}"#.to_string();
        assert_eq!(books.take(&asks), Some((201, made.clone())));
        assert_eq!(books.take(&asks), Some((200, made)));
        assert_eq!(books.items.len(), 1);
        assert_eq!(books.tally.repeats, 1);
        assert!(books.wrongs.is_empty());

        let mut read = Vec::new();
        for _ in 0..4 {
            let line = format!("GET /changes?after={}&most=8", read.len());
            let (status, answer) = books.take(&request(&line, &[], "")).expect("an answer");
            assert_eq!(status, 200);
            let page = read_page(&answer, 8).expect("a page of its log");
            read.extend(page.entries);
        }
        assert!(books.items.iter().all(Item::is_done));
        assert_eq!(read.len(), STATES.len(), "each step is one change");

        let other = request("POST /items", &["Idempotency-Key: k1"], "{}");
        assert_eq!(books.take(&other).map(|(status, _)| status), Some(422));
        let unkeyed = request("POST /items", &[], &place);
        assert_eq!(books.take(&unkeyed).map(|(status, _)| status), Some(400));
        let mut stranger = request("GET /changes?after=&most=1", &[], "");
        stranger.headers.remove("authorization");
        assert_eq!(books.take(&stranger).map(|(status, _)| status), Some(401));
        assert_eq!(books.wrongs.len(), 3, "{:?}", books.wrongs);
    }

    /// The world is opened from where the configuration says the tracker is, and by nothing else.
    #[test]
    fn the_world_is_opened_from_where_the_tracker_is() {
        let opened = |text: &str| {
            World::open(&json::parse(text).expect("JSON")).map(|world| world.url.to_string())
        };
        assert_eq!(opened(&seam_values()), Ok(format!("http://{ADDRESS}")));
        assert_eq!(
            opened(r#"{"url": "https://tracker.example/"}"#),
            Ok("https://tracker.example".to_string())
        );
        assert!(opened("null").is_err());
        assert!(opened(r#"{"url": 9461}"#).is_err());
    }
}

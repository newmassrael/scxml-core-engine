// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The native shell of a client's blob transfers (docs/adr/0153, D6; SCE_MESH.md section 22.10), over
//! the port [`BlobTransport`]: what the module `transfer` decides, this moves, on the thread of the
//! host that asks.

use alloc::boxed::Box;
use alloc::string::{String, ToString};
use alloc::sync::Arc;
use alloc::vec::Vec;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::time::{Duration, Instant};

use sce_rust_crypto::blobs::Reference;
use sce_rust_crypto::random::SystemRandom;
use sha2::{Digest as _, Sha256};

use super::{since_epoch, HttpsClient, Shared};
use crate::https::blobs::{BlobMethod, CONTENT_LENGTH_HEADER, MAX_ANSWER_BYTES};
use crate::https::signature::{draw_nonce, field_value, BlobAsk};
use crate::https::transfer::{BlobFailure, Judged, Received, Transfer, Wanted};
use crate::https::HttpsFailure;

/// How many bytes a transfer moves at a time.
const PIECE: usize = 1 << 16;

/// One request of a blob route, as the binding hands it to the port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlobRequest {
    pub method: BlobMethod,
    /// The full URL.
    pub url: String,
    /// Every header of the request but those the HTTP version itself owns (`Host`,
    /// `Content-Length`), in order.
    pub headers: Vec<(String, String)>,
    /// How many bytes the body is, which the adapter says as `Content-Length`, an empty body's too;
    /// `None` for a request that carries none.
    pub length: Option<u64>,
    /// How long the whole transfer may take, to the last byte of the answer's body.
    pub timeout: Duration,
}

/// What a server answered, whatever the status.
pub struct BlobResponse<'a> {
    pub status: u16,
    /// The headers, in order, each name as the server sent it or in lower case.
    pub headers: Vec<(String, String)>,
    /// The body as it arrives. It is an error, and no end, where the connection ends before the
    /// length the answer said or the server gives the body up; an error of the kind
    /// [`io::ErrorKind::TimedOut`] once the request's `timeout` has passed.
    pub body: Box<dyn Read + 'a>,
}

/// The port of the blob routes (docs/adr/0153, D6): carries one transfer, whose bytes are as many as
/// a blob has, and so are handed over a piece at a time. Beside [`HttpsTransport`], and under its
/// platform policy: an adapter that carries exchanges alone is still one.
///
/// [`HttpsTransport`]: crate::https::HttpsTransport
pub trait BlobTransport: Send + Sync {
    /// Carry `request`, whose body is the next `length` bytes of `body`, and answer as soon as the
    /// head of the response is here, whether or not every byte was sent: a server may refuse an
    /// upload by its head. `body` is read on the calling thread. One that ends or fails early gives
    /// the request up, so that the server takes it for cut, and never for whole.
    fn transfer<'a>(
        &'a self,
        request: BlobRequest,
        body: &mut dyn Read,
    ) -> Result<BlobResponse<'a>, HttpsFailure>;
}

impl<T: BlobTransport + ?Sized> BlobTransport for Arc<T> {
    fn transfer<'a>(
        &'a self,
        request: BlobRequest,
        body: &mut dyn Read,
    ) -> Result<BlobResponse<'a>, HttpsFailure> {
        (**self).transfer(request, body)
    }
}

/// What a host moves the blobs of its client through. Each call is made on the host's own thread, and
/// takes as long as the transfer does; calls may be made at once, as many as the server serves.
#[derive(Clone)]
pub struct BlobClient {
    shared: Arc<Shared>,
    port: Arc<dyn BlobTransport>,
    timeout: Duration,
}

impl HttpsClient {
    /// The client's hold on the blobs of its server's machine, through `port`, each transfer of which
    /// may take `timeout`. A transfer is made in the client's name and under the incarnation it stands
    /// under, and says nothing of the client's readiness.
    pub fn blobs(&self, port: Arc<dyn BlobTransport>, timeout: Duration) -> BlobClient {
        BlobClient {
            shared: Arc::clone(&self.shared),
            port,
            timeout,
        }
    }
}

/// What an upload reads its bytes from: twice, so it can go back.
trait Source: Read + Seek {}

impl<T: Read + Seek> Source for T {}

/// The bytes of a request on their way, and what stopped them.
struct Sending<'a> {
    source: &'a mut dyn Source,
    left: u64,
    failed: Option<String>,
}

impl Read for Sending<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let most = buffer
            .len()
            .min(usize::try_from(self.left).unwrap_or(usize::MAX));
        if most == 0 {
            return Ok(0);
        }
        let read = match self.source.read(&mut buffer[..most]) {
            Ok(0) => Err(io::ErrorKind::UnexpectedEof.into()),
            read => read,
        };
        match &read {
            Ok(count) => self.left -= *count as u64,
            Err(why) if why.kind() == io::ErrorKind::Interrupted => {}
            Err(why) => self.failed = Some(why.to_string()),
        }
        read
    }
}

impl BlobClient {
    /// Give the server the bytes of `source` from where it stands to its end, and take the reference
    /// it grants the client, which the machine then names in an event. The source is read twice, once
    /// for the length and the digest the request declares and once to send, each through one piece.
    /// Asked again, it is taken in again, under the same handle, whose time begins anew; the bytes are
    /// kept once.
    pub fn upload(&self, source: &mut (impl Read + Seek)) -> Result<Reference, BlobFailure> {
        let begin = source.stream_position().map_err(local)?;
        let (size, sha256) = read_through(source).map_err(local)?;
        let wanted = Wanted::Upload { size, sha256 };
        let (transfer, judged, mut response) = self.carry(wanted, source, begin)?;
        let Judged::Uploaded { digest } = judged else {
            return Err(BlobFailure::Unproved);
        };
        let mut answer = Vec::new();
        response
            .body
            .by_ref()
            .take(MAX_ANSWER_BYTES as u64 + 1)
            .read_to_end(&mut answer)
            .map_err(arriving)?;
        transfer.uploaded(digest, &answer)
    }

    /// A download of the blob `reference` names, of which nothing is here yet.
    pub fn download(&self, reference: &Reference) -> Download {
        Download {
            client: self.clone(),
            received: Received::new(reference.clone()),
            over: None,
        }
    }

    /// End the client's hold of `handle`. A handle it does not hold is no failure, so that asking
    /// again after no answer came is safe. What the machine holds it holds on.
    pub fn release(&self, handle: &str) -> Result<(), BlobFailure> {
        let wanted = Wanted::Release {
            handle: handle.to_string(),
        };
        match self.carry(wanted, &mut io::Cursor::new([]), 0)? {
            (_, Judged::Released, _) => Ok(()),
            _ => Err(BlobFailure::Unproved),
        }
    }

    /// Ask for `wanted`, whose body, for an upload, is what `source` holds from `begin` on, and once
    /// more where the server gives a value of the freshness step to sign.
    fn carry(
        &self,
        wanted: Wanted,
        source: &mut dyn Source,
        begin: u64,
    ) -> Result<(Transfer, Judged, BlobResponse<'_>), BlobFailure> {
        let end = Instant::now() + self.timeout;
        let (way, standing) = self.shared.lock().core.blobs_by();
        let mut transfer = Transfer::new(way, standing, wanted)?;
        loop {
            let no_random = || BlobFailure::Local("no random bytes could be drawn".to_string());
            let nonce = draw_nonce(&mut SystemRandom).ok_or_else(no_random)?;
            let (url, asked) = transfer.request(nonce);
            let signature = match transfer.signs() {
                true => self.signature(&asked)?,
                false => Vec::new(),
            };
            let length = field_value(&asked.headers, CONTENT_LENGTH_HEADER)
                .and_then(|length| length.parse().ok());
            let mut headers = asked.headers;
            headers.retain(|(name, _)| name != CONTENT_LENGTH_HEADER);
            headers.extend(signature);
            source.seek(SeekFrom::Start(begin)).map_err(local)?;
            let mut body = Sending {
                source: &mut *source,
                left: length.unwrap_or(0),
                failed: None,
            };
            let request = BlobRequest {
                method: asked.method,
                url,
                headers,
                length,
                timeout: end.saturating_duration_since(Instant::now()),
            };
            let carried = self.port.transfer(request, &mut body);
            let response = match (carried, body.failed) {
                (Ok(response), _) => response,
                (Err(_), Some(why)) => return Err(BlobFailure::Local(why)),
                (Err(failure), None) => return Err(BlobFailure::Transport(failure)),
            };
            match transfer.judge(response.status, &|name| {
                field_value(&response.headers, name)
            }) {
                Judged::Again => {}
                Judged::Failed(failure) => return Err(failure),
                judged => return Ok((transfer, judged, response)),
            }
        }
    }

    fn signature(&self, asked: &BlobAsk) -> Result<Vec<(String, String)>, BlobFailure> {
        let created = i64::try_from(since_epoch().as_secs()).unwrap_or(i64::MAX);
        let signer = self.shared.signer.as_ref();
        signer
            .and_then(|signer| signer.sign_blob(asked, created))
            .map(Vec::from)
            .ok_or_else(|| BlobFailure::Local("the request could not be signed".to_string()))
    }
}

/// A download of one blob, over as many answers as it takes.
pub struct Download {
    client: BlobClient,
    received: Received,
    /// What ended it for good.
    over: Option<BlobFailure>,
}

impl Download {
    /// How many bytes of the blob are written.
    pub fn at(&self) -> u64 {
        self.received.at()
    }

    /// Write the bytes that are not here yet to `to`, to the last. Only `Ok` says that what was
    /// written is the blob: until then no byte of it is proved. After [`BlobFailure::Cut`], or a
    /// failure at the transport, or a refusal, the same download may be asked to go on, and asks for
    /// the bytes from where it stands. After [`BlobFailure::Changed`], or a `to` that failed, it is
    /// over, and says so again: what was written is to be thrown away.
    pub fn fetch(&mut self, to: &mut dyn Write) -> Result<(), BlobFailure> {
        if let Some(over) = &self.over {
            return Err(over.clone());
        }
        let fetched = self.go_on(to);
        if let Err(BlobFailure::Changed) = &fetched {
            self.over = Some(BlobFailure::Changed);
        }
        fetched
    }

    fn go_on(&mut self, to: &mut dyn Write) -> Result<(), BlobFailure> {
        if self.received.at() > 0 && self.received.end().is_ok() {
            return Ok(());
        }
        let client = self.client.clone();
        let wanted = self.received.wanted();
        let (_, _, mut response) = client.carry(wanted, &mut io::Cursor::new([]), 0)?;
        let mut piece = alloc::vec![0; PIECE];
        loop {
            let read = read_piece(&mut response.body, &mut piece).map_err(arriving)?;
            if read == 0 {
                return self.received.end();
            }
            self.received.take(&piece[..read])?;
            if let Err(why) = to.write_all(&piece[..read]) {
                // How much of the piece it took is unknown, so nothing goes on from here.
                let failure = local(why);
                self.over = Some(failure.clone());
                return Err(failure);
            }
        }
    }
}

/// The next bytes of `from`, none once it ended; an interrupted read is made again.
fn read_piece(from: &mut dyn Read, piece: &mut [u8]) -> io::Result<usize> {
    loop {
        match from.read(piece) {
            Err(why) if why.kind() == io::ErrorKind::Interrupted => {}
            read => return read,
        }
    }
}

/// How many bytes `source` holds from here on, and their SHA-256.
fn read_through(source: &mut dyn Read) -> io::Result<(u64, [u8; 32])> {
    let (mut size, mut hash) = (0u64, Sha256::new());
    let mut piece = alloc::vec![0; PIECE];
    loop {
        let read = read_piece(source, &mut piece)?;
        if read == 0 {
            return Ok((size, hash.finalize().into()));
        }
        size += read as u64;
        hash.update(&piece[..read]);
    }
}

/// The failure of the host's own source or destination.
fn local(why: io::Error) -> BlobFailure {
    BlobFailure::Local(why.to_string())
}

/// The failure of a body on its way here.
fn arriving(why: io::Error) -> BlobFailure {
    match why.kind() {
        io::ErrorKind::TimedOut => BlobFailure::Transport(HttpsFailure::Timeout),
        _ => BlobFailure::Cut,
    }
}

#[cfg(test)]
mod tests;

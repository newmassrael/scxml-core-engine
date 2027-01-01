// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The reference adapter's half of the blob routes (docs/adr/0153, D6): [`BlobTransport`] on the
//! connections, the trust and the proxies of its exchanges.
//!
//! A transfer has a connection of its own. Its body is read once, so nothing of it may be lost to a
//! kept connection that had closed; and the bytes of a blob share no window of flow control with the
//! exchange that waits for the server's envelopes.
//!
//! The blob routes of the https binding: SCE_MESH.md §mesh-22.10.

use alloc::boxed::Box;
use alloc::string::ToString;
use core::fmt;
use core::pin::{pin, Pin};
use core::task::{ready, Context, Poll};
use std::io::{self, Read};

use bytes::{Buf, Bytes};
use http_body_util::{BodyExt, Full};
use hyper::body::{Body, Frame, Incoming, SizeHint};
use hyper::header::CONTENT_LENGTH;
use hyper::{Method, Response};
use tokio::runtime::Runtime;
use tokio::sync::mpsc;
use tokio::time::{timeout_at, Instant};

use super::{head_of, headers_of, place_of, HyperTransport, Sender};
use crate::https::blobs::BlobMethod;
use crate::https::client::{BlobRequest, BlobResponse, BlobTransport};
use crate::https::HttpsFailure;

/// How many bytes of an upload are handed to the connection at a time.
const PIECE: usize = 1 << 16;

/// What a request of the adapter carries: all of it, or the bytes of a blob as they are read.
pub(super) enum Carried {
    Whole(Full<Bytes>),
    Pieces {
        pieces: mpsc::Receiver<Bytes>,
        left: u64,
    },
}

/// An upload given up before its last byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct GivenUp;

impl fmt::Display for GivenUp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the upload was given up before its end")
    }
}

impl core::error::Error for GivenUp {}

impl Body for Carried {
    type Data = Bytes;
    type Error = GivenUp;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, GivenUp>>> {
        match self.get_mut() {
            Carried::Whole(whole) => Pin::new(whole)
                .poll_frame(cx)
                .map(|frame| frame.map(|frame| frame.map_err(|never| match never {}))),
            Carried::Pieces { left: 0, .. } => Poll::Ready(None),
            Carried::Pieces { pieces, left } => {
                Poll::Ready(Some(match ready!(pieces.poll_recv(cx)) {
                    Some(piece) => {
                        *left = left.saturating_sub(piece.len() as u64);
                        Ok(Frame::data(piece))
                    }
                    None => Err(GivenUp),
                }))
            }
        }
    }

    fn is_end_stream(&self) -> bool {
        match self {
            Carried::Whole(whole) => whole.is_end_stream(),
            Carried::Pieces { left, .. } => *left == 0,
        }
    }

    fn size_hint(&self) -> SizeHint {
        match self {
            Carried::Whole(whole) => whole.size_hint(),
            Carried::Pieces { left, .. } => SizeHint::with_exact(*left),
        }
    }
}

/// What keeps a transfer's connection open, and its request unfinished, while its answer is read.
type Connection = (Sender, Option<mpsc::Sender<Bytes>>);

impl BlobTransport for HyperTransport {
    fn transfer<'a>(
        &'a self,
        request: BlobRequest,
        body: &mut dyn Read,
    ) -> Result<BlobResponse<'a>, HttpsFailure> {
        let until = Instant::now() + request.timeout;
        let (response, connection) = self.runtime.block_on(async {
            timeout_at(until, self.carry_blob(request, body))
                .await
                .unwrap_or(Err(HttpsFailure::Timeout))
        })?;
        let (head, incoming) = response.into_parts();
        Ok(BlobResponse {
            status: head.status.as_u16(),
            headers: headers_of(&head.headers),
            body: Box::new(Arriving {
                runtime: &self.runtime,
                incoming,
                piece: Bytes::new(),
                until,
                _connection: connection,
            }),
        })
    }
}

impl HyperTransport {
    async fn carry_blob(
        &self,
        request: BlobRequest,
        body: &mut dyn Read,
    ) -> Result<(Response<Incoming>, Connection), HttpsFailure> {
        let place = place_of(&request.url)?;
        let sender = self.connect(&place.uri, &place.scheme).await?;
        let method = match request.method {
            BlobMethod::Upload => Method::POST,
            BlobMethod::Download => Method::GET,
            BlobMethod::Release => Method::DELETE,
        };
        let mut head = head_of(&sender, &place, method, &request.headers);
        let (carried, pieces) = match request.length {
            None => (Carried::Whole(Full::default()), None),
            Some(left) => {
                head = head.header(CONTENT_LENGTH, left);
                let (pieces, taken) = mpsc::channel(1);
                let pieces_of = Carried::Pieces {
                    pieces: taken,
                    left,
                };
                (pieces_of, Some((pieces, left)))
            }
        };
        let outgoing = head
            .body(carried)
            .map_err(|why| HttpsFailure::Other(why.to_string()))?;
        let mut answered = pin!(sender.send(outgoing));
        let Some((pieces, mut left)) = pieces else {
            let (answered, sender) = answered.await;
            return Ok((answered.map_err(failed)?, (sender, None)));
        };
        let mut piece = alloc::vec![0; PIECE];
        let mut taken = true;
        let (answered, sender) = loop {
            tokio::select! {
                biased;
                answered = &mut answered => break answered,
                place = pieces.reserve(), if taken && left > 0 => match place {
                    Ok(place) => {
                        let read = next(body, &mut piece, left)?;
                        left -= read as u64;
                        place.send(Bytes::copy_from_slice(&piece[..read]));
                    }
                    // The connection takes no more of it, and says why.
                    Err(_) => taken = false,
                },
            }
        };
        Ok((answered.map_err(failed)?, (sender, Some(pieces))))
    }
}

/// The next bytes of an upload of which `left`, more than none, are not read yet.
fn next(body: &mut dyn Read, piece: &mut [u8], left: u64) -> Result<usize, HttpsFailure> {
    let most = piece.len().min(usize::try_from(left).unwrap_or(usize::MAX));
    loop {
        match body.read(&mut piece[..most]) {
            Ok(0) => {
                return Err(HttpsFailure::Other(
                    "the bytes of the upload ended before its length".to_string(),
                ))
            }
            Ok(read) => return Ok(read),
            Err(why) if why.kind() == io::ErrorKind::Interrupted => {}
            Err(why) => return Err(HttpsFailure::Other(why.to_string())),
        }
    }
}

fn failed(why: hyper::Error) -> HttpsFailure {
    HttpsFailure::Other(why.to_string())
}

/// The body of an answer, read on the thread that asked.
struct Arriving<'a> {
    runtime: &'a Runtime,
    incoming: Incoming,
    /// What arrived and is not read yet.
    piece: Bytes,
    until: Instant,
    _connection: Connection,
}

impl Read for Arriving<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        while self.piece.is_empty() {
            let (runtime, incoming, until) = (self.runtime, &mut self.incoming, self.until);
            let frame = runtime.block_on(async { timeout_at(until, incoming.frame()).await });
            match frame {
                Err(_) => return Err(io::ErrorKind::TimedOut.into()),
                Ok(None) => return Ok(0),
                Ok(Some(Err(why))) => return Err(io::Error::other(why)),
                // A frame of trailers is no byte of the body.
                Ok(Some(Ok(frame))) => self.piece = frame.into_data().unwrap_or_default(),
            }
        }
        let read = buffer.len().min(self.piece.len());
        self.piece.copy_to_slice(&mut buffer[..read]);
        Ok(read)
    }
}

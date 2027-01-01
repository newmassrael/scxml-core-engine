// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A body a host streams over the network transport (docs/adr/0150, D3), held
// against a server on a loopback port of this process: a request's is sent
// under the length of the whole from pieces read one at a time, a response's is
// handed on as it comes, and an exchange one end of which stops is ended.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use sce_rust_host_features::destination::{
    AllowedDestination, DestinationPolicy, IpNetwork, Scheme,
};
use sce_rust_host_features::{
    Answer, BodyEnded, HttpRequest, RequestBody, ResponseBody, Transport, TransportFailure,
};
use sce_rust_host_http::{NetworkSettings, NetworkTransport};

const PIECE: usize = 1 << 20;

/// What the server read of one request: its head, and how many bytes of its body
/// before it answered or the connection ended.
struct Seen {
    head: String,
    body: usize,
}

/// A server that answers one request a connection: `/echo` reads the body its head
/// says and sends as many bytes back, and `/refuse` answers `413` without reading
/// any of it, and keeps the connection.
fn server() -> (u16, Receiver<Seen>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let port = listener.local_addr().expect("its address").port();
    let (told, seen) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let head = head_of(&mut stream);
            let length: usize = head
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length: ")?
                        .parse()
                        .ok()
                })
                .unwrap_or(0);
            if head.contains(" /refuse ") {
                let _ = stream
                    .write_all(b"HTTP/1.1 413 Content Too Large\r\nContent-Length: 4\r\n\r\nless");
                let _ = told.send(Seen { head, body: 0 });
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
            let mut body = vec![0; length];
            let mut read = 0;
            while read < length {
                match stream.read(&mut body[read..]) {
                    Ok(0) | Err(_) => break,
                    Ok(more) => read += more,
                }
            }
            if read == length {
                let _ = stream.write_all(
                    format!("HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\n").as_bytes(),
                );
                let _ = stream.write_all(&body);
            }
            let _ = told.send(Seen { head, body: read });
        }
    });
    (port, seen)
}

fn head_of(stream: &mut TcpStream) -> String {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
        head.push(byte[0]);
    }
    String::from_utf8_lossy(&head).into_owned()
}

/// A body of `pieces` pieces, each of bytes of its number, which ends before the
/// one `ends_at` names.
struct Pieces {
    pieces: u8,
    given: u8,
    ends_at: Option<u8>,
}

impl Pieces {
    fn of(pieces: u8) -> Self {
        Self {
            pieces,
            given: 0,
            ends_at: None,
        }
    }
}

impl RequestBody for Pieces {
    fn length(&self) -> u64 {
        u64::from(self.pieces) * PIECE as u64
    }

    fn next_piece(&mut self) -> Result<Option<Vec<u8>>, BodyEnded> {
        if self.ends_at == Some(self.given) {
            return Err(BodyEnded);
        }
        if self.given == self.pieces {
            return Ok(None);
        }
        self.given += 1;
        Ok(Some(vec![self.given; PIECE]))
    }
}

/// What a response was streamed into: at most `room` bytes, the largest piece of
/// them, and how many of each value came.
struct Taken {
    room: usize,
    bytes: usize,
    largest: usize,
    of_each: [usize; 256],
}

impl Taken {
    fn with_room(room: usize) -> Self {
        Self {
            room,
            bytes: 0,
            largest: 0,
            of_each: [0; 256],
        }
    }
}

impl ResponseBody for Taken {
    fn take(&mut self, piece: &[u8]) -> Result<(), BodyEnded> {
        if self.bytes + piece.len() > self.room {
            return Err(BodyEnded);
        }
        self.bytes += piece.len();
        self.largest = self.largest.max(piece.len());
        for byte in piece {
            self.of_each[usize::from(*byte)] += 1;
        }
        Ok(())
    }
}

fn exchange(port: u16, path: &str, body: &mut Pieces, into: &mut Taken) -> Answer {
    let loopback = IpNetwork::new("127.0.0.1".parse().expect("an address"), 32).expect("a prefix");
    let policy = DestinationPolicy::allow_list(vec![AllowedDestination::new(
        Scheme::Http,
        "127.0.0.1",
        port,
    )
    .reaching(loopback)]);
    let mut transport = NetworkTransport::new(
        policy,
        NetworkSettings::default(),
        sce_rust_tls::default_provider(),
    )
    .expect("a transport");
    let request = HttpRequest {
        method: "POST".to_string(),
        url: format!("http://127.0.0.1:{port}{path}"),
        headers: Vec::new(),
        body: String::new(),
    };
    transport
        .exchange_streaming(&request, Some(body), Some(into))
        .expect("a transport that streams")
}

/// Three pieces are sent as one body of their length, and come back in pieces no
/// larger than the connection's buffer, past the 16384 bytes a body read into a
/// record may have. Red if the length is not said, a piece is lost or sent twice,
/// or the response is collected before it is handed on.
#[test]
fn a_request_and_its_response_are_streamed_past_the_bound_of_a_record() {
    let (port, seen) = server();
    let (mut body, mut taken) = (Pieces::of(3), Taken::with_room(4 * PIECE));
    let answer = exchange(port, "/echo", &mut body, &mut taken)
        .expect("an answer")
        .expect("not held");
    assert_eq!((answer.status, answer.body.len()), (200, 0));
    assert_eq!(taken.bytes, 3 * PIECE);
    for value in 1..=3 {
        assert_eq!(taken.of_each[value], PIECE, "piece {value}");
    }
    assert!(taken.largest < PIECE, "a piece of {} bytes", taken.largest);
    let seen = seen.recv().expect("the request");
    assert!(
        seen.head
            .to_ascii_lowercase()
            .contains(&format!("content-length: {}\r\n", 3 * PIECE)),
        "{}",
        seen.head
    );
    assert_eq!(seen.body, 3 * PIECE);
}

/// A body whose source stops before its end, as one does whose next chunk does
/// not check, ends the connection: the server never has the length it was told.
/// Red if the rest is made up, or the exchange waits for it.
#[test]
fn a_request_body_that_stops_ends_the_exchange() {
    let (port, seen) = server();
    let mut body = Pieces {
        ends_at: Some(2),
        ..Pieces::of(3)
    };
    let mut taken = Taken::with_room(PIECE);
    let answer = exchange(port, "/echo", &mut body, &mut taken);
    assert_eq!(answer, Err(TransportFailure::Network));
    assert!(seen.recv().expect("the request").body <= 2 * PIECE);
}

/// What a response is streamed into says when it has enough. Red if the transport
/// reads on, or answers a response it did not hand on whole.
#[test]
fn a_response_past_the_room_for_it_ends_the_exchange() {
    let (port, _seen) = server();
    let (mut body, mut taken) = (Pieces::of(2), Taken::with_room(PIECE));
    let answer = exchange(port, "/echo", &mut body, &mut taken);
    assert_eq!(answer, Err(TransportFailure::Network));
    assert!(taken.bytes <= PIECE);
}

/// A server that refuses a body it has not read is heard while the body still
/// waits to be sent: it is larger than what the connection holds. Red if the
/// answer is read only once the whole body was sent.
#[test]
fn an_answer_before_the_body_is_sent_is_the_answer() {
    let (port, _seen) = server();
    let (mut body, mut taken) = (Pieces::of(64), Taken::with_room(PIECE));
    let answer = exchange(port, "/refuse", &mut body, &mut taken)
        .expect("an answer")
        .expect("not held");
    assert_eq!((answer.status, taken.bytes), (413, 4));
    assert!(body.given < 64, "the whole body was read from its source");
}

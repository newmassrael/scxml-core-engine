// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A server of another system in a scenario's process: what takes the HTTP requests a server under
//! test sends out, each on a connection of its own, for as long as the scenario holds it, so that it
//! goes on while that server is killed.

use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// How long it waits for its address, which the deployment fixes: another run of a scenario on the
/// machine holds it for as long as it runs.
const ADDRESS_PATIENCE: Duration = Duration::from_secs(900);

/// How long it waits for the rest of a request.
const REQUEST_PATIENCE: Duration = Duration::from_secs(30);

/// What a request is answered with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

/// A server that takes requests until it is dropped.
pub struct Incoming {
    address: &'static str,
    closing: Arc<AtomicBool>,
    serving: Option<JoinHandle<()>>,
}

impl Incoming {
    /// Serve `address` once it is free: each request is answered with what `answer` makes of it, and
    /// one it makes nothing of by its connection closed.
    pub fn open(
        address: &'static str,
        answer: impl Fn(&Request) -> Option<Answer> + Send + Sync + 'static,
    ) -> Incoming {
        let deadline = Instant::now() + ADDRESS_PATIENCE;
        let listener = loop {
            match TcpListener::bind(address) {
                Ok(listener) => break listener,
                Err(error)
                    if error.kind() == io::ErrorKind::AddrInUse && Instant::now() < deadline =>
                {
                    thread::sleep(Duration::from_millis(200));
                }
                Err(error) => panic!("the address {address} was not taken: {error}"),
            }
        };
        let closing = Arc::new(AtomicBool::new(false));
        let serving = {
            let (answer, closing) = (Arc::new(answer), Arc::clone(&closing));
            thread::spawn(move || {
                for stream in listener.incoming() {
                    if closing.load(Ordering::SeqCst) {
                        return;
                    }
                    let Ok(stream) = stream else { continue };
                    let answer = Arc::clone(&answer);
                    // A client that was killed leaves its request half written, or its answer
                    // unread: neither is this server's to report.
                    thread::spawn(move || {
                        let _ = serve(&stream, &*answer);
                    });
                }
            })
        };
        Incoming {
            address,
            closing,
            serving: Some(serving),
        }
    }
}

impl Drop for Incoming {
    fn drop(&mut self) {
        self.closing.store(true, Ordering::SeqCst);
        // The one that waits for a connection is given one.
        let _ = TcpStream::connect(self.address);
        if let Some(serving) = self.serving.take() {
            let _ = serving.join();
        }
    }
}

/// Take one request from `stream` and answer it, or close the connection in its place.
fn serve(stream: &TcpStream, answer: impl Fn(&Request) -> Option<Answer>) -> io::Result<()> {
    stream.set_read_timeout(Some(REQUEST_PATIENCE))?;
    let request = Request::read(&mut BufReader::new(stream))?;
    let Some(answer) = answer(&request) else {
        return Ok(());
    };
    let mut stream = stream;
    write!(
        stream,
        "HTTP/1.1 {} Answered\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        answer.status,
        answer.content_type,
        answer.body.len()
    )?;
    stream.write_all(&answer.body)?;
    stream.flush()
}

/// A request as it was read: its headers by their names in lower case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    pub path: String,
    asked: String,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}

impl Request {
    /// The request `from` begins with (RFC 9112), its body of the length it states.
    pub fn read(from: &mut impl BufRead) -> io::Result<Request> {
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
            body,
        })
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).map(String::as_str)
    }

    /// The value the query gives `name`.
    pub fn query(&self, name: &str) -> Option<&str> {
        self.asked
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(named, _)| *named == name)
            .map(|(_, value)| value)
    }

    /// Its method and its target, for a line that tells of it.
    pub fn line(&self) -> String {
        format!("{} {}?{}", self.method, self.path, self.asked)
    }

    /// Its body as a text, which one of another encoding is not.
    pub fn text(&self) -> &str {
        std::str::from_utf8(&self.body).unwrap_or_default()
    }
}

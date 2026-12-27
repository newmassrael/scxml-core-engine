// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A client that is not SCE's: it asks a server's `http_api` address (SCE_MESH.md section 23) as
//! any program that speaks HTTP/1.1 does, a connection for each request.
//!
//! It is written on the standard library's socket and shares nothing with the server it asks, so
//! that what a scenario judges is what stands on the wire.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// The client of one `http_api` address.
#[derive(Debug, Clone)]
pub struct Api {
    /// Where the server took the address ([`crate::process::ServerProcess::address`]).
    pub address: SocketAddr,
    /// The token it is taken with; `None` for a client that shows none.
    pub token: Option<String>,
    /// How long an exchange may take, from the connection to the last byte of the answer.
    pub patience: Duration,
}

/// A connection to the address on which a client says what it chooses when it chooses: a request in
/// parts, or one after another.
#[derive(Debug)]
pub struct Connection {
    stream: TcpStream,
    /// When the client gives up on what it waits for.
    deadline: Instant,
    /// What came and was not read as an answer yet.
    came: Vec<u8>,
}

/// What a server answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    /// Each header, its name in lower case.
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Answer {
    /// The value of the header `name`, which is written in lower case.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(named, _)| named == name)
            .map(|(_, value)| value.as_str())
    }
}

impl Connection {
    /// Say `text`: any part of a request.
    pub fn say(&mut self, text: &str) -> io::Result<()> {
        self.stream.write_all(text.as_bytes())
    }

    /// The next answer, an interim one (`100`) among them: its head, and the body whose length it
    /// states. The connection stays open where the server keeps it so.
    pub fn answer(&mut self) -> io::Result<Answer> {
        loop {
            if let Some((answer, length)) = first_answer(&self.came) {
                self.came.drain(..length);
                return Ok(answer);
            }
            if self.read()? == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
        }
    }

    /// Wait for more of what the server says, and answer how many bytes came: none where it closed
    /// the connection.
    fn read(&mut self) -> io::Result<usize> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.stream.set_read_timeout(Some(left))?;
        let mut part = [0u8; 4096];
        let read = self.stream.read(&mut part)?;
        self.came.extend_from_slice(&part[..read]);
        Ok(read)
    }
}

impl Api {
    /// A connection to the address, open for as long as the client's patience.
    pub fn connect(&self) -> io::Result<Connection> {
        let deadline = Instant::now() + self.patience;
        Ok(Connection {
            stream: TcpStream::connect_timeout(&self.address, self.patience)?,
            deadline,
            came: Vec::new(),
        })
    }

    /// Ask `request`, a method and a target (`GET /register/items/a`), with `headers` beside the
    /// client's own, and `body`, or none where it is empty: a JSON text, unless `headers` say a
    /// `content-type` of their own. Their names are written in lower case.
    ///
    /// An error is an exchange that ended with no whole answer: a client that has one does not know
    /// whether its request was carried out.
    pub fn ask(&self, request: &str, headers: &[(&str, &str)], body: &str) -> io::Result<Answer> {
        let mut connection = self.connect()?;
        let mut text = format!("{request} HTTP/1.1\r\nhost: {}\r\n", self.address);
        if let Some(token) = &self.token {
            text.push_str(&format!("authorization: Bearer {token}\r\n"));
        }
        let typed = headers.iter().any(|(name, _)| *name == "content-type");
        if !body.is_empty() && !typed {
            text.push_str("content-type: application/json\r\n");
        }
        for (name, value) in headers {
            text.push_str(&format!("{name}: {value}\r\n"));
        }
        text.push_str(&format!(
            "content-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        ));
        connection.say(&text)?;

        // The server closes the connection once the answer is said.
        while connection.read()? > 0 {}
        answer_of(&connection.came)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "no whole HTTP answer"))
    }
}

/// The answer the bytes of a closed connection are, or `None` for one cut short.
fn answer_of(said: &[u8]) -> Option<Answer> {
    let text = std::str::from_utf8(said).ok()?;
    let (head, body) = text.split_once("\r\n\r\n")?;
    let (status, headers) = head_of(head)?;
    let answer = Answer {
        status,
        headers,
        body: body.to_string(),
    };
    // A server states the length of every answer that may have a body.
    let whole = answer
        .header("content-length")
        .is_none_or(|length| length.parse() == Ok(answer.body.len()));
    whole.then_some(answer)
}

/// The first answer `said` holds whole, and how many of its bytes it is: the length of its body is
/// the one its head states, and none where it states none, as an interim answer does not.
fn first_answer(said: &[u8]) -> Option<(Answer, usize)> {
    let head = said.windows(4).position(|end| end == b"\r\n\r\n")?;
    let (status, headers) = head_of(std::str::from_utf8(&said[..head]).ok()?)?;
    let mut answer = Answer {
        status,
        headers,
        body: String::new(),
    };
    let stated = match answer.header("content-length") {
        Some(length) => length.parse::<usize>().ok()?,
        None => 0,
    };
    let body = head + 4;
    let end = body.checked_add(stated)?;
    answer.body = std::str::from_utf8(said.get(body..end)?).ok()?.to_string();
    Some((answer, end))
}

/// The status and the headers of an answer's `head`, the name of each in lower case.
fn head_of(head: &str) -> Option<(u16, Vec<(String, String)>)> {
    let mut lines = head.split("\r\n");
    let status = lines.next()?.split(' ').nth(1)?.parse().ok()?;
    let headers = lines
        .map(|line| {
            let (name, value) = line.split_once(':')?;
            Some((name.to_ascii_lowercase(), value.trim().to_string()))
        })
        .collect::<Option<Vec<_>>>()?;
    Some((status, headers))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An answer is read with its status, its headers whatever their case and its body, and one cut
    /// short is none: a scenario takes no half of an answer for the whole.
    #[test]
    fn an_answer_is_whole_or_none() {
        let said = "HTTP/1.1 200 OK\r\nETag: \"3\"\r\nContent-Length: 2\r\n\r\n{}";
        let answer = answer_of(said.as_bytes()).expect("a whole answer");
        assert_eq!((answer.status, answer.body.as_str()), (200, "{}"));
        assert_eq!(answer.header("etag"), Some("\"3\""));
        assert_eq!(answer.header("location"), None);

        assert_eq!(answer_of(&said.as_bytes()[..said.len() - 1]), None);
        assert_eq!(answer_of(b"HTTP/1.1 200 OK\r\nETag: \"3\""), None);
        assert_eq!(answer_of(b""), None);
    }

    /// Two answers of one connection are read one after the other, an interim one first, and the
    /// second not before all of it came: a client that asks again does not take the rest of one
    /// answer for the next.
    #[test]
    fn the_answers_of_one_connection_are_read_apart() {
        let interim = "HTTP/1.1 100 Continue\r\n\r\n";
        let said = format!("{interim}HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{{}}");
        let (first, length) = first_answer(said.as_bytes()).expect("the interim answer");
        assert_eq!((first.status, length), (100, interim.len()));
        let rest = &said.as_bytes()[length..];
        assert_eq!(first_answer(&rest[..rest.len() - 1]), None);
        let (second, length) = first_answer(rest).expect("the answer");
        assert_eq!((second.status, second.body.as_str()), (200, "{}"));
        assert_eq!(length, rest.len());
        assert_eq!(first_answer(b""), None);
    }
}

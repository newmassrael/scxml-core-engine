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

impl Api {
    /// Ask `request`, a method and a target (`GET /register/items/a`), with `headers` beside the
    /// client's own, and `body`, or none where it is empty: a JSON text, unless `headers` say a
    /// `content-type` of their own. Their names are written in lower case.
    ///
    /// An error is an exchange that ended with no whole answer: a client that has one does not know
    /// whether its request was carried out.
    pub fn ask(&self, request: &str, headers: &[(&str, &str)], body: &str) -> io::Result<Answer> {
        let deadline = Instant::now() + self.patience;
        let mut stream = TcpStream::connect_timeout(&self.address, self.patience)?;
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
        stream.write_all(text.as_bytes())?;

        // The server closes the connection once the answer is said.
        let mut said = Vec::new();
        let mut part = [0u8; 4096];
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(io::ErrorKind::TimedOut.into());
            }
            stream.set_read_timeout(Some(left))?;
            match stream.read(&mut part)? {
                0 => break,
                read => said.extend_from_slice(&part[..read]),
            }
        }
        answer_of(&said)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "no whole HTTP answer"))
    }
}

/// The answer the bytes of a closed connection are, or `None` for one cut short.
fn answer_of(said: &[u8]) -> Option<Answer> {
    let text = std::str::from_utf8(said).ok()?;
    let (head, body) = text.split_once("\r\n\r\n")?;
    let mut lines = head.split("\r\n");
    let status = lines.next()?.split(' ').nth(1)?.parse().ok()?;
    let headers = lines
        .map(|line| {
            let (name, value) = line.split_once(':')?;
            Some((name.to_ascii_lowercase(), value.trim().to_string()))
        })
        .collect::<Option<Vec<_>>>()?;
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
}

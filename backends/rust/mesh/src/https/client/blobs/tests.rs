// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The native shell of a client's blob transfers, over a port that answers from a script.

use std::collections::VecDeque;
use std::io::Cursor;
use std::sync::Mutex;

use super::*;
use crate::https::blobs::{write_answer, RANGE_HEADER, REPR_DIGEST_HEADER};
use crate::https::client::ClientSettings;
use crate::https::freshness::FRESH_HEADER;
use crate::https::signature::{
    content_digest, digest_field, RequestSigner, CONTENT_DIGEST_HEADER, SIGNATURE_HEADER,
};
use crate::https::{Credential, HttpsRequest, HttpsResponse, HttpsTransport};
use sce_rust_crypto::ed25519::KeyPair;

const BYTES: &[u8] = b"0123456789";

fn reference() -> Reference {
    Reference {
        handle: "blob:00112233445566778899aabbccddeeff".to_string(),
        size: BYTES.len() as u64,
        sha256: Sha256::digest(BYTES).into(),
    }
}

/// A port of the exchanges that reaches no server.
struct Nowhere;

impl HttpsTransport for Nowhere {
    fn exchange(&self, _: HttpsRequest) -> Result<HttpsResponse, HttpsFailure> {
        std::thread::sleep(Duration::from_millis(20));
        Err(HttpsFailure::Connect)
    }
}

/// An answer of the script: its body ends with the error, where it names one.
struct Answer {
    status: u16,
    headers: Vec<(String, String)>,
    body: &'static [u8],
    ends: Option<io::ErrorKind>,
}

/// A port that answers from a script, and keeps what it was asked with the bytes that came.
#[derive(Default)]
struct Scripted {
    answers: Mutex<VecDeque<Answer>>,
    asked: Mutex<Vec<(BlobRequest, Vec<u8>)>>,
}

/// A body that fails where the script has it end.
struct Ends(Option<io::ErrorKind>);

impl Read for Ends {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        self.0.map_or(Ok(0), |kind| Err(kind.into()))
    }
}

impl BlobTransport for Scripted {
    fn transfer<'a>(
        &'a self,
        request: BlobRequest,
        body: &mut dyn Read,
    ) -> Result<BlobResponse<'a>, HttpsFailure> {
        let mut bytes = Vec::new();
        body.read_to_end(&mut bytes)
            .map_err(|why| HttpsFailure::Other(why.to_string()))?;
        self.asked.lock().unwrap().push((request, bytes));
        let answer = self.answers.lock().unwrap().pop_front();
        let answer = answer.ok_or(HttpsFailure::Connect)?;
        Ok(BlobResponse {
            status: answer.status,
            headers: answer.headers,
            body: Box::new(answer.body.chain(Ends(answer.ends))),
        })
    }
}

fn answer(status: u16, headers: &[(&str, String)], body: &'static [u8]) -> Answer {
    Answer {
        status,
        headers: headers
            .iter()
            .map(|(name, value)| (name.to_string(), value.clone()))
            .collect(),
        body,
        ends: None,
    }
}

/// The bytes of [`BYTES`] from `from` to `to`, answering a request for all from `from` on, whose
/// body ends as `ends` says.
fn bytes(from: usize, to: usize, ends: Option<io::ErrorKind>) -> Answer {
    let mut fields = alloc::vec![(REPR_DIGEST_HEADER, digest_field(&reference().sha256))];
    let status = if from == 0 { 200 } else { 206 };
    if from > 0 {
        fields.push(("Content-Range", alloc::format!("bytes {from}-9/10")));
    }
    Answer {
        ends,
        ..answer(status, &fields, &BYTES[from..to])
    }
}

/// The blobs of a client that proves its name by `credential`, over a port that answers `answers`.
fn client(
    credential: Credential,
    answers: impl IntoIterator<Item = Answer>,
) -> (HttpsClient, BlobClient, Arc<Scripted>) {
    let port = Arc::new(Scripted {
        answers: Mutex::new(answers.into_iter().collect()),
        ..Scripted::default()
    });
    let settings = ClientSettings::new("https://cal.example", "phone", "cloud", credential);
    let client = HttpsClient::start(settings, Arc::new(Nowhere), |_| {}).expect("a client");
    let blobs = client.blobs(
        Arc::clone(&port) as Arc<dyn BlobTransport>,
        Duration::from_secs(60),
    );
    (client, blobs, port)
}

fn bearer() -> Credential {
    Credential::Bearer("t".to_string())
}

/// D6: an upload says what it is before its first byte, and sends the bytes from where the source
/// stood; refused for its freshness, it is signed and sent again from there. Red if the second pass
/// begins where the first ended, or the length is said twice.
#[test]
fn an_upload_is_hashed_and_then_sent() {
    let granted: &'static [u8] = Box::leak(write_answer(&reference()).into_boxed_slice());
    let key = RequestSigner::new(KeyPair::from_seed(&[7; 32]));
    let (_client, blobs, port) = client(
        Credential::Key(key),
        [
            answer(401, &[(FRESH_HEADER, "new".to_string())], &[]),
            answer(
                200,
                &[(CONTENT_DIGEST_HEADER, content_digest(granted))],
                granted,
            ),
        ],
    );
    let mut source = Cursor::new(b"---0123456789".to_vec());
    source.set_position(3);
    assert_eq!(blobs.upload(&mut source), Ok(reference()));

    let asked = port.asked.lock().unwrap();
    assert_eq!(asked.len(), 2);
    for (request, sent) in asked.iter() {
        let field = |name| field_value(&request.headers, name);
        assert_eq!(request.method, BlobMethod::Upload);
        assert_eq!(request.url, "https://cal.example/sce-mesh/2/phone/blobs");
        assert_eq!((request.length, sent.as_slice()), (Some(10), BYTES));
        assert_eq!(field(CONTENT_LENGTH_HEADER), None, "the adapter says it");
        assert_eq!(field(CONTENT_DIGEST_HEADER), Some(content_digest(BYTES)));
        assert!(field(SIGNATURE_HEADER).is_some(), "the client's key signs");
    }
    let fresh = |at: usize| field_value(&asked[at].0.headers, FRESH_HEADER);
    assert_eq!((fresh(0), fresh(1).as_deref()), (None, Some("new")));
}

/// A source whose second pass is shorter than its first.
struct Shrinking(Cursor<Vec<u8>>);

impl Read for Shrinking {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.0.read(buffer)
    }
}

impl Seek for Shrinking {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        if matches!(to, SeekFrom::Start(_)) {
            self.0.get_mut().truncate(4);
        }
        self.0.seek(to)
    }
}

/// D6: what the host's own source does is not told as the network's doing.
#[test]
fn a_source_that_changed_is_the_hosts_own_failure() {
    let (_client, blobs, port) = client(bearer(), []);
    let failed = blobs.upload(&mut Shrinking(Cursor::new(BYTES.to_vec())));
    assert!(matches!(failed, Err(BlobFailure::Local(_))), "{failed:?}");
    assert!(port.asked.lock().unwrap().is_empty(), "nothing went whole");
    let failed = blobs.upload(&mut Cursor::new(BYTES.to_vec()));
    assert_eq!(
        failed,
        Err(BlobFailure::Transport(HttpsFailure::Connect)),
        "a source that read well"
    );
}

/// D6: a download that was cut goes on from its last byte, and only its end says the bytes are the
/// blob's. Red if the bytes that came are asked for again, or a cut is taken for an end.
#[test]
fn a_download_goes_on_where_it_was_cut() {
    let (_client, blobs, port) = client(
        bearer(),
        [
            bytes(0, 4, Some(io::ErrorKind::ConnectionReset)),
            bytes(4, 7, Some(io::ErrorKind::TimedOut)),
            bytes(7, 8, None),
            bytes(8, 10, None),
        ],
    );
    let mut download = blobs.download(&reference());
    let mut written = Vec::new();
    for (failure, at) in [
        (BlobFailure::Cut, 4),
        (BlobFailure::Transport(HttpsFailure::Timeout), 7),
        (BlobFailure::Cut, 8),
    ] {
        assert_eq!(download.fetch(&mut written), Err(failure));
        assert_eq!(download.at(), at);
    }
    assert_eq!(download.fetch(&mut written), Ok(()));
    assert_eq!(written, BYTES);
    assert_eq!(download.fetch(&mut written), Ok(()), "nothing is left");

    let asked = port.asked.lock().unwrap();
    let ranges: Vec<_> = asked
        .iter()
        .map(|(request, _)| (request.length, field_value(&request.headers, RANGE_HEADER)))
        .collect();
    let from = |at| (None, Some(alloc::format!("bytes={at}-")));
    assert_eq!(ranges, [(None, None), from(4), from(7), from(8)]);
}

/// A destination that takes nothing.
struct Full;

impl Write for Full {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::ErrorKind::StorageFull.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// D5: what was written of another blob, or to a destination that failed, is no beginning of this
/// one. Red if a fetch goes on after either.
#[test]
fn a_download_that_went_wrong_is_over() {
    let (_client, blobs, port) = client(
        bearer(),
        [
            Answer {
                body: b"0123456780",
                ..bytes(0, 10, None)
            },
            bytes(0, 10, None),
        ],
    );
    let mut download = blobs.download(&reference());
    for _ in 0..2 {
        let fetched = download.fetch(&mut Vec::new());
        assert_eq!(fetched, Err(BlobFailure::Changed));
    }
    let mut download = blobs.download(&reference());
    for _ in 0..2 {
        let fetched = download.fetch(&mut Full);
        assert!(matches!(fetched, Err(BlobFailure::Local(_))), "{fetched:?}");
    }
    assert_eq!(port.asked.lock().unwrap().len(), 2, "each is asked once");
}

/// D6: the end of a hold is asked by its handle.
#[test]
fn a_release_names_its_handle() {
    let handle = reference().handle;
    let (_client, blobs, port) = client(bearer(), [answer(200, &[], &[])]);
    assert_eq!(blobs.release(&handle), Ok(()));
    let asked = port.asked.lock().unwrap();
    let (request, _) = &asked[0];
    assert_eq!(
        (request.method, request.length),
        (BlobMethod::Release, None)
    );
    assert!(request.url.ends_with(&handle), "{}", request.url);
}

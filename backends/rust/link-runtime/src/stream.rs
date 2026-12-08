// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Frames read out of a stream by the length the framer's header states
//! (docs/adr/0111, amendment of 2026-12-07).
//!
//! A stream carries bytes, not frames. A link that frames one by its framer's
//! header writes no length of its own: the header, a run of fields of fixed
//! width, holds a field that states the frame's length, the bytes after the
//! header (`Counts::Following`) or the whole frame (`Counts::Frame`). This is
//! a length field decoder's textbook shape, and [`Deframe`] is its reader: it
//! takes the bytes a stream hands it in whatever pieces they come, gathers each
//! frame into the room the instance receives into, its slot, and hands the
//! frame on whole.
//!
//! Three things end a frame's reading:
//!
//! * the frame is whole: [`Read::Frame`], the slot's bytes, valid for the call;
//! * its header states a length past the slot: [`Read::Oversize`]. The
//!   boundary is known, so the frame's bytes are read past without being
//!   stored and the next frame is read as any other;
//! * its header is refused, by the framer's judgment ([`Framed::Refused`], the
//!   judgment's refusal with it) or because it states a frame shorter than
//!   itself ([`Framed::Lost`]). No boundary is known to read on from, so the
//!   stream is lost and every later piece is read past, until the instance is
//!   closed.
//!
//! The reader is one, whichever way its bytes come (docs/adr/0111, amendment of
//! 2026-12-08). It says what it asks its stream for next ([`Deframe::ask`]): the
//! bytes that end the header it is reading, then those that end the frame the
//! header states, so nothing it is given passes a frame's end; and it says what
//! the bytes it was given ended ([`Deframe::stored`]). [`Deframe::feed`] is that
//! over the pieces a stream hands it, each copied into the slot; a world that
//! writes where it is told is asked for the same bytes and copies none
//! ([`crate::gather`]).
//!
//! What can lose the boundary is a fact of the document, so the reader comes
//! in one form for each set of losses a link's framing has, and a form hands
//! on only the ends its framing can reach: [`Deframe::feed`] for a header its
//! framer judges and whose length may count the whole frame, the judgment's
//! refusal handed on apart from a length short of the header ([`Framed`]);
//! [`Deframe::feed_judged`] for a length that counts what follows and a framer
//! that judges each header, its refusal handed on with the header
//! ([`Judged::Refused`]); [`Deframe::feed_unjudged`] for a length that counts
//! the whole frame and a header no framer judges ([`Read`]); and
//! [`Deframe::feed_whole`] for a length that counts what follows and a header
//! no framer judges, which loses nothing ([`Whole`]). A slot that cannot hold
//! a header is the caller's to refuse before it takes a piece of the stream:
//! a piece taken and not read is lost with it.
//!
//! A framer's judgment is asked once of each header, and what it refused is
//! handed on with the header: a caller learns why the stream was lost from
//! what it is handed, and never judges the header a second time.

use core::convert::Infallible;

/// What a framer's length field counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Counts {
    /// The bytes that follow the header.
    Following,
    /// The whole frame, the header among them.
    Frame,
}

/// Where a framer's header states its frame's length.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeaderLength {
    /// The bytes of the header, at least one.
    pub header: usize,
    /// The length field's first byte within the header.
    pub offset: usize,
    /// The length field's bytes, one to four.
    pub width: usize,
    /// The length field's byte order.
    pub big_endian: bool,
    /// What the length counts.
    pub counts: Counts,
}

impl HeaderLength {
    /// The length of the frame `header` (the header's bytes) states, or
    /// `None` for a header that states a frame shorter than itself. A length
    /// past what a `usize` holds is `usize::MAX`, past any slot.
    pub fn frame_length(&self, header: &[u8]) -> Option<usize> {
        let field = header.get(self.offset..self.offset + self.width)?;
        let fold = |value: u64, byte: &u8| (value << 8) | u64::from(*byte);
        let value = if self.big_endian {
            field.iter().fold(0, fold)
        } else {
            field.iter().rev().fold(0, fold)
        };
        let value = usize::try_from(value).unwrap_or(usize::MAX);
        match self.counts {
            Counts::Following => Some(self.header.saturating_add(value)),
            Counts::Frame if value < self.header => None,
            Counts::Frame => Some(value),
        }
    }
}

/// How the reading of one piece of a stream ended a frame, where the length
/// counts the whole frame and nothing judges a header
/// ([`Deframe::feed_unjudged`]): a length shorter than the header is the one
/// thing that loses the boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Read<'f> {
    /// A whole frame, in the slot, valid for the call.
    Frame(&'f [u8]),
    /// A frame whose header states `length` bytes, past the slot: its header,
    /// and the length. Its bytes are read past and not stored.
    Oversize {
        /// The frame's header.
        header: &'f [u8],
        /// The length the header states.
        length: usize,
    },
    /// A header that states a frame shorter than itself: the stream has no
    /// boundary to read on from.
    Lost {
        /// The refused header; empty where the slot cannot hold a header.
        header: &'f [u8],
    },
}

/// How the reading of one piece of a stream ended a frame, where the framer
/// judges each header and the length may count the whole frame
/// ([`Deframe::feed`], [`Deframe::stored`]): the judgment's refusal and a
/// length shorter than the header each lose the boundary, and the refusal is
/// handed on with the header it refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Framed<'f, J> {
    /// A whole frame, in the slot, valid for the call.
    Frame(&'f [u8]),
    /// A frame whose header states `length` bytes, past the slot: its header,
    /// and the length. Its bytes are read past and not stored.
    Oversize {
        /// The frame's header, which the judgment took.
        header: &'f [u8],
        /// The length the header states.
        length: usize,
    },
    /// A header the judgment refused: the stream has no boundary to read on
    /// from.
    Refused {
        /// The refused header.
        header: &'f [u8],
        /// The judgment's refusal of it.
        refused: J,
    },
    /// A header that states a frame shorter than itself, of which the
    /// judgment was not asked: the stream has no boundary to read on from.
    Lost {
        /// The header; empty where the slot cannot hold a header.
        header: &'f [u8],
    },
}

/// How the reading of one piece of a stream ended a frame, where the length
/// counts the bytes after the header and the framer judges each header
/// ([`Deframe::feed_judged`]): its judgment is the one thing that loses the
/// boundary, and its refusal is handed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judged<'f, J> {
    /// A whole frame, in the slot, valid for the call.
    Frame(&'f [u8]),
    /// A frame whose header states `length` bytes, past the slot: its header,
    /// and the length. Its bytes are read past and not stored.
    Oversize {
        /// The frame's header, which the judgment took.
        header: &'f [u8],
        /// The length the header states.
        length: usize,
    },
    /// A header the judgment refused: the stream has no boundary to read on
    /// from.
    Refused {
        /// The refused header.
        header: &'f [u8],
        /// The judgment's refusal of it.
        refused: J,
    },
}

/// How the reading of one piece of a stream ended a frame, where the length
/// counts the bytes after the header and nothing judges a header
/// ([`Deframe::feed_whole`]): every header states a frame, so the boundary is
/// never lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whole<'f> {
    /// A whole frame, in the slot, valid for the call.
    Frame(&'f [u8]),
    /// A frame whose header states `length` bytes, past the slot: its header,
    /// and the length. Its bytes are read past and not stored.
    Oversize {
        /// The frame's header.
        header: &'f [u8],
        /// The length the header states.
        length: usize,
    },
}

/// What a stream's reader asks its stream for next ([`Deframe::ask`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// The slot's bytes `at..at + len`, at least one: the rest of the header
    /// being read, or the rest of the frame its header states.
    Store {
        /// Where in the slot the bytes go.
        at: usize,
        /// How many end the header, or the frame.
        len: usize,
    },
    /// This many bytes of an oversize frame, at least one, stored nowhere.
    Skip(usize),
}

/// The reader of one stream's frames: how much of the frame being read the
/// slot holds, how many bytes of an oversize frame are still to be read past,
/// and whether the stream is lost. It holds no bytes: the slot does, which
/// the caller lends each call.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Deframe {
    held: usize,
    want: usize,
    skip: usize,
    lost: bool,
}

impl Deframe {
    /// A stream at the start of a frame.
    pub const fn new() -> Self {
        Self {
            held: 0,
            want: 0,
            skip: 0,
            lost: false,
        }
    }

    /// The stream has lost its boundary; nothing more is read of it.
    pub const fn is_lost(&self) -> bool {
        self.lost
    }

    /// The bytes of a frame the slot holds, waiting for the rest.
    pub const fn held(&self) -> usize {
        self.held
    }

    /// Read `piece`, the next bytes of the stream, into `slot`, the room the
    /// instance receives into, whose length is the most a frame holds. Each
    /// whole frame, each oversize frame and a lost header are handed to
    /// `each`, in the stream's order. `judge` judges each header once it is
    /// whole and states a frame, and once only: an `Err` is the framer's
    /// refusal of it, handed on with the header ([`Framed::Refused`]).
    /// Nothing of a lost stream is read.
    pub fn feed<H, J, E>(
        &mut self,
        length: &HeaderLength,
        slot: &mut [u8],
        piece: &[u8],
        judge: H,
        each: E,
    ) where
        H: FnMut(&[u8]) -> Result<(), J>,
        E: FnMut(Framed<'_, J>),
    {
        self.read(length, slot, piece, judge, each);
    }

    /// [`Self::feed`] for a header no framer judges: a header is lost only
    /// where it states a frame shorter than itself, which a length that counts
    /// the whole frame can, or where the slot cannot hold one.
    pub fn feed_unjudged<E>(
        &mut self,
        length: &HeaderLength,
        slot: &mut [u8],
        piece: &[u8],
        mut each: E,
    ) where
        E: FnMut(Read<'_>),
    {
        self.read(
            length,
            slot,
            piece,
            |_| Ok::<(), Infallible>(()),
            |ended| match ended {
                Framed::Frame(frame) => each(Read::Frame(frame)),
                Framed::Oversize { header, length } => each(Read::Oversize { header, length }),
                Framed::Refused { refused, .. } => match refused {},
                Framed::Lost { header } => each(Read::Lost { header }),
            },
        );
    }

    /// Read `piece` as [`Self::feed`] does, for a length that counts the
    /// bytes after the header (`Counts::Following`) and a framer that judges
    /// each header by `judge`: the judgment's refusal is the one way a header
    /// is lost, and it is handed on with the header ([`Judged::Refused`]). A
    /// caller that hands a slot shorter than the header, or a length that
    /// counts the whole frame and states less than the header, loses the
    /// stream with nothing handed on, and [`Self::is_lost`] says so.
    pub fn feed_judged<H, J, E>(
        &mut self,
        length: &HeaderLength,
        slot: &mut [u8],
        piece: &[u8],
        judge: H,
        mut each: E,
    ) where
        H: FnMut(&[u8]) -> Result<(), J>,
        E: FnMut(Judged<'_, J>),
    {
        self.read(length, slot, piece, judge, |ended| match ended {
            Framed::Frame(frame) => each(Judged::Frame(frame)),
            Framed::Oversize { header, length } => each(Judged::Oversize { header, length }),
            Framed::Refused { header, refused } => each(Judged::Refused { header, refused }),
            Framed::Lost { .. } => {}
        });
    }

    /// Read `piece` as [`Self::feed`] does, for a length that counts the
    /// bytes after the header (`Counts::Following`) and a header no framer
    /// judges: every header states a frame, so the stream never loses where
    /// its frames start and only whole and oversize frames are handed on
    /// ([`Whole`]). A caller that hands a slot shorter than the header, or a
    /// length that counts the whole frame and states less than the header,
    /// loses the stream with nothing handed on, and [`Self::is_lost`] says so.
    pub fn feed_whole<E>(
        &mut self,
        length: &HeaderLength,
        slot: &mut [u8],
        piece: &[u8],
        mut each: E,
    ) where
        E: FnMut(Whole<'_>),
    {
        self.read(
            length,
            slot,
            piece,
            |_| Ok::<(), Infallible>(()),
            |ended| match ended {
                Framed::Frame(frame) => each(Whole::Frame(frame)),
                Framed::Oversize { header, length } => each(Whole::Oversize { header, length }),
                Framed::Refused { refused, .. } => match refused {},
                Framed::Lost { .. } => {}
            },
        );
    }

    /// The one reading of a piece every form above hands on in its own terms:
    /// `judge` judges each header once it is whole and states a frame.
    fn read<H, J, E>(
        &mut self,
        length: &HeaderLength,
        slot: &mut [u8],
        piece: &[u8],
        mut judge: H,
        mut each: E,
    ) where
        H: FnMut(&[u8]) -> Result<(), J>,
        E: FnMut(Framed<'_, J>),
    {
        let header = length.header;
        if !self.lost && (header == 0 || slot.len() < header) {
            // No header fits the slot, so no boundary is ever read.
            self.lose();
            each(Framed::Lost { header: &[] });
        }
        let mut rest = piece;
        while !rest.is_empty() && !self.lost {
            match self.ask(length) {
                Ask::Skip(len) => {
                    let n = len.min(rest.len());
                    self.skipped(n);
                    rest = &rest[n..];
                }
                Ask::Store { at, len } => {
                    let n = len.min(rest.len());
                    slot[at..at + n].copy_from_slice(&rest[..n]);
                    rest = &rest[n..];
                    if let Some(ended) = self.stored(length, slot, n, &mut judge) {
                        each(ended);
                    }
                }
            }
        }
    }

    /// What the reader asks its stream for next: no more than these bytes are
    /// its to take, so nothing it is given passes a frame's end. A lost stream
    /// is asked for nothing, which its caller sees first ([`Self::is_lost`]).
    pub fn ask(&self, length: &HeaderLength) -> Ask {
        if self.skip > 0 {
            return Ask::Skip(self.skip);
        }
        let goal = if self.held < length.header {
            length.header
        } else {
            self.want
        };
        Ask::Store {
            at: self.held,
            len: goal.saturating_sub(self.held),
        }
    }

    /// The reader was given `n` bytes of the oversize frame it reads past
    /// ([`Ask::Skip`]).
    pub fn skipped(&mut self, n: usize) {
        self.skip = self.skip.saturating_sub(n);
    }

    /// The reader was given the next `n` of the bytes it asked for, which are
    /// in `slot` where it asked for them ([`Ask::Store`]): what they ended, or
    /// `None` while the header or the frame is not whole. `slot` is the room
    /// the instance receives into, at least a header long, whose length is
    /// the most a frame holds, and `judge` judges a header once it is whole
    /// and states a frame, as in [`Self::feed`]: its refusal is handed back
    /// with the header ([`Framed::Refused`]).
    pub fn stored<'s, H, J>(
        &mut self,
        length: &HeaderLength,
        slot: &'s [u8],
        n: usize,
        mut judge: H,
    ) -> Option<Framed<'s, J>>
    where
        H: FnMut(&[u8]) -> Result<(), J>,
    {
        let header = length.header;
        self.held += n;
        if self.want == 0 {
            if self.held < header {
                return None;
            }
            let head = &slot[..header];
            let Some(total) = length.frame_length(head) else {
                self.lose();
                return Some(Framed::Lost { header: head });
            };
            if let Err(refused) = judge(head) {
                self.lose();
                return Some(Framed::Refused {
                    header: head,
                    refused,
                });
            }
            if total > slot.len() {
                self.held = 0;
                self.skip = total - header;
                return Some(Framed::Oversize {
                    header: head,
                    length: total,
                });
            }
            self.want = total;
            if total > header {
                return None;
            }
        } else if self.held < self.want {
            return None;
        }
        let whole = self.want;
        self.held = 0;
        self.want = 0;
        Some(Framed::Frame(&slot[..whole]))
    }

    /// The stream has no boundary to read on from: nothing more of it is read.
    pub(crate) fn lose(&mut self) {
        self.lost = true;
        self.held = 0;
        self.want = 0;
        self.skip = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    /// The consumer's header: eight bytes, the payload's length a big-endian
    /// `u32` at byte 4, counting what follows.
    const HEADER: HeaderLength = HeaderLength {
        header: 8,
        offset: 4,
        width: 4,
        big_endian: true,
        counts: Counts::Following,
    };

    /// A frame of the consumer's protocol: version, its inverse, the type,
    /// the payload's length, the payload.
    fn frame(kind: u16, payload: &[u8]) -> Vec<u8> {
        let mut bytes = alloc::vec![0x5a, 0xa5];
        bytes.extend_from_slice(&kind.to_be_bytes());
        bytes.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        bytes.extend_from_slice(payload);
        bytes
    }

    #[derive(Debug, PartialEq, Eq)]
    enum Seen {
        Frame(Vec<u8>),
        Oversize(usize),
        Refused,
        Lost,
    }

    /// The judgment of a framer that refuses no header.
    fn accept(_: &[u8]) -> Result<(), Infallible> {
        Ok(())
    }

    /// Feed `pieces` through a stream of slot `room`, every header accepted
    /// but those `refuse` refuses, and what it read.
    fn read(
        length: &HeaderLength,
        room: usize,
        pieces: &[&[u8]],
        refuse: impl Fn(&[u8]) -> bool,
    ) -> (Vec<Seen>, Deframe) {
        let mut stream = Deframe::new();
        let mut slot = alloc::vec![0u8; room];
        let mut seen = Vec::new();
        for piece in pieces {
            stream.feed(
                length,
                &mut slot,
                piece,
                |head| if refuse(head) { Err(()) } else { Ok(()) },
                |read| {
                    seen.push(match read {
                        Framed::Frame(bytes) => Seen::Frame(bytes.to_vec()),
                        Framed::Oversize { length, .. } => Seen::Oversize(length),
                        Framed::Refused { .. } => Seen::Refused,
                        Framed::Lost { .. } => Seen::Lost,
                    })
                },
            );
        }
        (seen, stream)
    }

    /// A frame handed a byte at a time is read once it is whole, and not
    /// before: the reader waits for the header, then for the payload.
    #[test]
    fn a_frame_in_pieces_is_read_when_whole() {
        let one = frame(2, &[0x01, 0x23, 0xaa, 0xbb, 0xcc, 0xdd]);
        let pieces: Vec<&[u8]> = one.chunks(1).collect();
        let (seen, stream) = read(&HEADER, 64, &pieces[..pieces.len() - 1], |_| false);
        assert!(seen.is_empty(), "nothing is read before the frame is whole");
        assert_eq!(stream.held(), one.len() - 1);
        let (seen, _) = read(&HEADER, 64, &pieces, |_| false);
        assert_eq!(seen, alloc::vec![Seen::Frame(one)]);
    }

    /// Frames in one piece, and a frame split across two, are each read
    /// whole, in order; a frame of no payload is its header.
    #[test]
    fn frames_are_read_whole_and_in_order() {
        let a = frame(1, &[]);
        let b = frame(2, &[1, 2, 3]);
        let c = frame(2, &[4, 5]);
        let mut stream: Vec<u8> = Vec::new();
        for f in [&a, &b, &c] {
            stream.extend_from_slice(f);
        }
        let (seen, _) = read(&HEADER, 64, &[&stream[..13], &stream[13..]], |_| false);
        assert_eq!(
            seen,
            alloc::vec![Seen::Frame(a), Seen::Frame(b), Seen::Frame(c)]
        );
    }

    /// A frame whose header states a length past the slot is read past
    /// without being stored, and the frames after it are read as any other.
    #[test]
    fn an_oversize_frame_is_read_past_and_the_stream_goes_on() {
        let big = frame(2, &[0x77; 40]);
        let after: Vec<Vec<u8>> = (0..3u8).map(|n| frame(2, &[n, n])).collect();
        let mut stream = big.clone();
        for f in &after {
            stream.extend_from_slice(f);
        }
        let pieces: Vec<&[u8]> = stream.chunks(5).collect();
        let (seen, reader) = read(&HEADER, 16, &pieces, |_| false);
        let mut expected = alloc::vec![Seen::Oversize(big.len())];
        expected.extend(after.into_iter().map(Seen::Frame));
        assert_eq!(seen, expected);
        assert!(!reader.is_lost(), "an oversize frame keeps the boundary");
    }

    /// A header the framer refuses loses the boundary: nothing after it is
    /// read, a well-formed frame included.
    #[test]
    fn a_refused_header_loses_the_stream() {
        let bad = frame(9, &[1]);
        let good = frame(2, &[2]);
        let mut stream = bad.clone();
        stream.extend_from_slice(&good);
        let (seen, reader) = read(&HEADER, 64, &[&stream], |head| head[3] == 9);
        assert_eq!(seen, alloc::vec![Seen::Refused]);
        assert!(reader.is_lost());
        let mut again = reader;
        let mut slot = [0u8; 64];
        let mut more = 0;
        again.feed(&HEADER, &mut slot, &good, accept, |_| more += 1);
        assert_eq!(more, 0, "a lost stream reads nothing more");
    }

    /// The reader asks for the rest of a header, then for the rest of the
    /// frame the header states, and for no byte past it: what it is given
    /// ends nothing until the frame is whole.
    #[test]
    fn a_reader_asks_for_a_header_then_for_the_frame_it_states() {
        let one = frame(2, &[0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f]);
        let mut stream = Deframe::new();
        let mut slot = [0u8; 64];
        assert_eq!(stream.ask(&HEADER), Ask::Store { at: 0, len: 8 });
        slot[..3].copy_from_slice(&one[..3]);
        assert_eq!(stream.stored(&HEADER, &slot, 3, accept), None);
        assert_eq!(stream.ask(&HEADER), Ask::Store { at: 3, len: 5 });
        slot[3..8].copy_from_slice(&one[3..8]);
        assert_eq!(
            stream.stored(&HEADER, &slot, 5, accept),
            None,
            "a whole header of a frame with a payload ends nothing"
        );
        assert_eq!(stream.ask(&HEADER), Ask::Store { at: 8, len: 6 });
        slot[8..12].copy_from_slice(&one[8..12]);
        assert_eq!(stream.stored(&HEADER, &slot, 4, accept), None);
        assert_eq!(stream.ask(&HEADER), Ask::Store { at: 12, len: 2 });
        slot[12..14].copy_from_slice(&one[12..]);
        assert_eq!(
            stream.stored(&HEADER, &slot, 2, accept),
            Some(Framed::Frame(&one[..]))
        );
        assert_eq!(
            stream.ask(&HEADER),
            Ask::Store { at: 0, len: 8 },
            "the next frame's header"
        );
        let empty = frame(1, &[]);
        slot[..8].copy_from_slice(&empty);
        assert_eq!(
            stream.stored(&HEADER, &slot, 8, accept),
            Some(Framed::Frame(&empty[..])),
            "a frame of no payload is whole with its header"
        );
    }

    /// The reader asks for the bytes of an oversize frame to read past them,
    /// as many as are left of it, and then for the next header.
    #[test]
    fn a_reader_asks_for_what_is_left_of_an_oversize_frame() {
        let big = frame(2, &[0x77; 40]);
        let mut stream = Deframe::new();
        let mut slot = [0u8; 16];
        slot[..8].copy_from_slice(&big[..8]);
        assert_eq!(
            stream.stored(&HEADER, &slot, 8, accept),
            Some(Framed::Oversize {
                header: &big[..8],
                length: 48
            })
        );
        assert_eq!(stream.ask(&HEADER), Ask::Skip(40));
        stream.skipped(15);
        assert_eq!(stream.ask(&HEADER), Ask::Skip(25));
        stream.skipped(25);
        assert_eq!(stream.ask(&HEADER), Ask::Store { at: 0, len: 8 });
        assert!(!stream.is_lost());
    }

    /// A header the framer refuses ends the reading of the stream, and is
    /// handed back with the judgment's refusal.
    #[test]
    fn a_reader_given_a_refused_header_is_lost() {
        let bad = frame(9, &[1]);
        let mut stream = Deframe::new();
        let mut slot = [0u8; 16];
        slot[..8].copy_from_slice(&bad[..8]);
        assert_eq!(
            stream.stored(&HEADER, &slot, 8, |head| if head[3] == 9 {
                Err(head[3])
            } else {
                Ok(())
            }),
            Some(Framed::Refused {
                header: &bad[..8],
                refused: 9
            })
        );
        assert!(stream.is_lost());
        assert_eq!(stream.held(), 0);
    }

    /// The judgment is asked once of each header, whether the header comes in
    /// one piece or in several, and its refusal is handed on with the header:
    /// what the stream was lost by is known with no second judgment. Red if
    /// a header is judged more than once, or the refusal handed on is not the
    /// judgment's.
    #[test]
    fn each_header_is_judged_once_and_its_refusal_handed_on() {
        let good = frame(2, &[7]);
        let bad = frame(9, &[1]);
        let mut bytes = good.clone();
        bytes.extend_from_slice(&bad);
        let mut stream = Deframe::new();
        let mut slot = [0u8; 32];
        let mut judged = Vec::new();
        let mut seen = Vec::new();
        for piece in bytes.chunks(3) {
            stream.feed(
                &HEADER,
                &mut slot,
                piece,
                |head| {
                    judged.push(head[3]);
                    if head[3] == 9 {
                        Err(head[3])
                    } else {
                        Ok(())
                    }
                },
                |read| {
                    seen.push(match read {
                        Framed::Frame(frame) => (frame.len(), None),
                        Framed::Refused { header, refused } => (header.len(), Some(refused)),
                        other => panic!("only a frame and a refusal are read: {other:?}"),
                    })
                },
            );
        }
        assert_eq!(judged, alloc::vec![2, 9], "each header is judged once");
        assert_eq!(seen, alloc::vec![(good.len(), None), (8, Some(9))]);
        assert!(stream.is_lost());
    }

    /// A length that counts the frame is the frame's length, and one shorter
    /// than the header is the header's refusal.
    #[test]
    fn a_length_that_counts_the_frame_is_held_to_the_header() {
        let total = HeaderLength {
            header: 4,
            offset: 2,
            width: 2,
            big_endian: false,
            counts: Counts::Frame,
        };
        let one = [0xab, 0xcd, 6, 0, 0x11, 0x22];
        let (seen, _) = read(&total, 16, &[&one], |_| false);
        assert_eq!(seen, alloc::vec![Seen::Frame(one.to_vec())]);
        let short = [0xab, 0xcd, 3, 0, 0x11];
        let (seen, reader) = read(&total, 16, &[&short], |_| false);
        assert_eq!(seen, alloc::vec![Seen::Lost]);
        assert!(reader.is_lost());
    }

    /// A stream no header of which can be refused hands on its whole frames
    /// and its oversize frames alone, in the stream's order, and keeps where
    /// its frames start. Red if the whole reader drops a frame or loses the
    /// stream at an oversize one.
    #[test]
    fn a_stream_read_whole_hands_on_frames_and_oversize_frames() {
        let a = frame(1, &[]);
        let big = frame(2, &[0x77; 40]);
        let b = frame(2, &[1, 2, 3]);
        let mut bytes = a.clone();
        bytes.extend_from_slice(&big);
        bytes.extend_from_slice(&b);
        let mut stream = Deframe::new();
        let mut slot = [0u8; 16];
        let mut seen = Vec::new();
        for piece in bytes.chunks(5) {
            stream.feed_whole(&HEADER, &mut slot, piece, |read| {
                seen.push(match read {
                    Whole::Frame(bytes) => Seen::Frame(bytes.to_vec()),
                    Whole::Oversize { length, .. } => Seen::Oversize(length),
                })
            });
        }
        assert_eq!(
            seen,
            alloc::vec![Seen::Frame(a), Seen::Oversize(big.len()), Seen::Frame(b)]
        );
        assert!(!stream.is_lost());
    }

    /// A slot that cannot hold a header, handed to the whole reader against
    /// its contract, loses the stream and hands nothing on.
    #[test]
    fn a_whole_read_into_a_slot_short_of_a_header_loses_the_stream() {
        let mut stream = Deframe::new();
        let mut slot = [0u8; 4];
        let mut handed = 0;
        stream.feed_whole(&HEADER, &mut slot, &frame(1, &[]), |_| handed += 1);
        assert_eq!(handed, 0);
        assert!(stream.is_lost());
    }

    /// A judged stream hands on the judgment's refusal with the header it
    /// refused, and reads nothing after it. Red if the refusal is not the
    /// judgment's, or a frame after it is read.
    #[test]
    fn a_judged_stream_hands_on_the_judgment_s_refusal() {
        let good = frame(2, &[7]);
        let bad = frame(9, &[1]);
        let mut bytes = good.clone();
        bytes.extend_from_slice(&bad);
        bytes.extend_from_slice(&good);
        let mut stream = Deframe::new();
        let mut slot = [0u8; 32];
        let mut seen = Vec::new();
        stream.feed_judged(
            &HEADER,
            &mut slot,
            &bytes,
            |head| if head[3] == 9 { Err(head[3]) } else { Ok(()) },
            |read| {
                seen.push(match read {
                    Judged::Frame(bytes) => (bytes.len(), None),
                    Judged::Oversize { length, .. } => (length, None),
                    Judged::Refused { header, refused } => (header.len(), Some(refused)),
                })
            },
        );
        assert_eq!(seen, alloc::vec![(good.len(), None), (8, Some(9))]);
        assert!(stream.is_lost());
    }

    /// An unjudged stream whose length counts the frame loses its boundary at
    /// a length shorter than the header, and at nothing else.
    #[test]
    fn an_unjudged_stream_is_lost_at_a_length_short_of_its_header() {
        let total = HeaderLength {
            header: 4,
            offset: 2,
            width: 2,
            big_endian: false,
            counts: Counts::Frame,
        };
        let one = [0xab, 0xcd, 6, 0, 0x11, 0x22];
        let mut bytes = one.to_vec();
        bytes.extend_from_slice(&[0xab, 0xcd, 3, 0]);
        let mut stream = Deframe::new();
        let mut slot = [0u8; 16];
        let mut seen = Vec::new();
        stream.feed_unjudged(&total, &mut slot, &bytes, |read| {
            seen.push(match read {
                Read::Frame(bytes) => Seen::Frame(bytes.to_vec()),
                Read::Oversize { length, .. } => Seen::Oversize(length),
                Read::Lost { .. } => Seen::Lost,
            })
        });
        assert_eq!(seen, alloc::vec![Seen::Frame(one.to_vec()), Seen::Lost]);
        assert!(stream.is_lost());
    }
}

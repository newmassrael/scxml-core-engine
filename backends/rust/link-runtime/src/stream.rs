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
//! * its header is refused, by the framer or because it states a frame
//!   shorter than itself: [`Read::Lost`]. No boundary is known to read on
//!   from, so the stream is lost and every later piece is read past, until the
//!   instance is closed.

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

/// How the reading of one piece of a stream ended a frame.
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
    /// A header refused: the stream has no boundary to read on from.
    Lost {
        /// The refused header; empty where the slot cannot hold a header.
        header: &'f [u8],
    },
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
    /// `each`, in the stream's order. `header_ok` judges each header once it
    /// is whole: `false` is the framer's refusal of it. Nothing of a lost
    /// stream is read.
    pub fn feed<H, E>(
        &mut self,
        length: &HeaderLength,
        slot: &mut [u8],
        piece: &[u8],
        mut header_ok: H,
        mut each: E,
    ) where
        H: FnMut(&[u8]) -> bool,
        E: FnMut(Read<'_>),
    {
        let header = length.header;
        if !self.lost && (header == 0 || slot.len() < header) {
            // No header fits the slot, so no boundary is ever read.
            self.lose();
            each(Read::Lost { header: &[] });
        }
        let mut rest = piece;
        while !rest.is_empty() && !self.lost {
            if self.skip > 0 {
                let n = self.skip.min(rest.len());
                self.skip -= n;
                rest = &rest[n..];
                continue;
            }
            let goal = if self.held < header {
                header
            } else {
                self.want
            };
            let n = (goal - self.held).min(rest.len());
            slot[self.held..self.held + n].copy_from_slice(&rest[..n]);
            self.held += n;
            rest = &rest[n..];
            if self.held < goal {
                break;
            }
            if goal == header && self.want == 0 {
                let head = &slot[..header];
                let total = match length.frame_length(head) {
                    Some(total) if header_ok(head) => total,
                    _ => {
                        self.lose();
                        each(Read::Lost { header: head });
                        return;
                    }
                };
                if total > slot.len() {
                    self.held = 0;
                    self.skip = total - header;
                    each(Read::Oversize {
                        header: head,
                        length: total,
                    });
                    continue;
                }
                self.want = total;
                if total > header {
                    continue;
                }
            }
            let whole = self.want;
            self.held = 0;
            self.want = 0;
            each(Read::Frame(&slot[..whole]));
        }
    }

    fn lose(&mut self) {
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
        Lost,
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
                |head| !refuse(head),
                |read| {
                    seen.push(match read {
                        Read::Frame(bytes) => Seen::Frame(bytes.to_vec()),
                        Read::Oversize { length, .. } => Seen::Oversize(length),
                        Read::Lost { .. } => Seen::Lost,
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
        assert_eq!(seen, alloc::vec![Seen::Lost]);
        assert!(reader.is_lost());
        let mut again = reader;
        let mut slot = [0u8; 64];
        let mut more = 0;
        again.feed(&HEADER, &mut slot, &good, |_| true, |_| more += 1);
        assert_eq!(more, 0, "a lost stream reads nothing more");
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
}

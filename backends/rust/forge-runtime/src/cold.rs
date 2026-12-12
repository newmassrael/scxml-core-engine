// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The field forms a body outside a build's hot closure reads and writes its
//! fields through (docs/adr/0173 decision 3).
//!
//! A build that names its hot roots (docs/adr/0139, docs/adr/0140) has said
//! which reads are on its hot path; every other body it prints is read once
//! per event. Such a body holds no field form in place: each byte, ZInt and
//! byte string it reads is one call of a function here, and each one it
//! writes is one call of a function here, so the image holds one copy of each
//! form however many cold fields the program has. A hot body keeps the forms
//! of ADR 0140 (`SceReader::take_array`, the reads held in place).
//!
//! Each function is out of line and generic over nothing a body reads: a read
//! takes the frame's reader, a write takes the sink as `dyn`, so a function is
//! made once for each error a sink answers (`CodecError` and `Infallible`
//! in a program that writes into a window and counts). Each is a thin entry
//! over the read or write it replaces, which it calls: what it answers, what
//! it consumes and what it records of a refusal (docs/adr/0128) are that
//! read's, and the ZInt is decoded and encoded by the runtime's one copy of
//! each (docs/adr/0138).

use crate::codec::SceSink;
use crate::reader::SceReader;
use crate::table::RunWalk;

/// One byte, consumed: `SceReader::take_array::<1>` out of line, zero and
/// `NeedMoreBytes` recorded at the end of the input.
#[inline(never)]
pub fn read_u8(r: &mut SceReader<'_>) -> u8 {
    r.take_array::<1>()[0]
}

/// A `vle_u16` field: [`SceReader::read_vle_u16`] out of line.
#[inline(never)]
pub fn read_vle_u16(r: &mut SceReader<'_>) -> u16 {
    r.read_vle_u16()
}

/// A `vle_u32` field: [`SceReader::read_vle_u32`] out of line.
#[inline(never)]
pub fn read_vle_u32(r: &mut SceReader<'_>) -> u32 {
    r.read_vle_u32()
}

/// A `vle_u64` field: [`SceReader::read_vle_u64`] out of line.
#[inline(never)]
pub fn read_vle_u64(r: &mut SceReader<'_>) -> u64 {
    r.read_vle_u64()
}

/// A `quic-varint` `u8` field: [`SceReader::read_quic_varint_u8`] out of line.
#[inline(never)]
pub fn read_quic_varint_u8(r: &mut SceReader<'_>) -> u8 {
    r.read_quic_varint_u8()
}

/// A `quic-varint` `u16` field: [`SceReader::read_quic_varint_u16`] out of
/// line.
#[inline(never)]
pub fn read_quic_varint_u16(r: &mut SceReader<'_>) -> u16 {
    r.read_quic_varint_u16()
}

/// A `quic-varint` `u32` field: [`SceReader::read_quic_varint_u32`] out of
/// line.
#[inline(never)]
pub fn read_quic_varint_u32(r: &mut SceReader<'_>) -> u32 {
    r.read_quic_varint_u32()
}

/// A `quic-varint` `u64` field: [`SceReader::read_quic_varint_u64`] out of
/// line.
#[inline(never)]
pub fn read_quic_varint_u64(r: &mut SceReader<'_>) -> u64 {
    r.read_quic_varint_u64()
}

/// The next `n` bytes, consumed: [`SceReader::take_slice`] out of line, no
/// bytes and `NeedMoreBytes` recorded where fewer remain.
#[inline(never)]
pub fn take_slice<'f>(r: &mut SceReader<'f>, n: usize) -> &'f [u8] {
    r.take_slice(n)
}

/// One byte written: [`SceSink::write_u8`] out of line, refused as the sink
/// refuses it.
#[inline(never)]
pub fn put_u8<E: core::fmt::Debug>(sink: &mut dyn SceSink<Error = E>, b: u8) -> Result<(), E> {
    sink.write_u8(b)
}

/// A VLE of `max_bits` payload width written: the sink's own VLE write
/// ([`SceSink::write_vle_inner`], which each `write_vle_u<N>` is at its width)
/// out of line, so a VLE that does not fit writes none of its bytes, as in
/// place.
#[inline(never)]
pub fn put_vle<E: core::fmt::Debug>(
    sink: &mut dyn SceSink<Error = E>,
    value: u64,
    max_bits: u32,
) -> Result<(), E> {
    sink.write_vle_inner(value, max_bits)
}

/// A QUIC variable-length integer written: the sink's own write
/// ([`SceSink::write_quic_varint_inner`], which each `write_quic_varint_u<N>`
/// is) out of line, so one that does not fit writes none of its bytes, as in
/// place (docs/adr/0198).
#[inline(never)]
pub fn put_quic_varint<E: core::fmt::Debug>(
    sink: &mut dyn SceSink<Error = E>,
    value: u64,
) -> Result<(), E> {
    sink.write_quic_varint_inner(value)
}

/// `bytes` written by one write: [`SceSink::write_bytes`] out of line.
#[inline(never)]
pub fn put_slice<E: core::fmt::Debug>(
    sink: &mut dyn SceSink<Error = E>,
    bytes: &[u8],
) -> Result<(), E> {
    sink.write_bytes(bytes)
}

/// A byte string's run written, each slice it hands by one write in order:
/// [`crate::codec::ByteRun::write_to`] out of line, over the run as the walk
/// of its slices, so one copy writes a slice, a run laid out and a walked run
/// alike (docs/adr/0204). The run's length is asked here, of the run: a
/// walked run answers what it keeps. A walk that hands other bytes than that
/// length panics, as the run's own write does.
#[inline(never)]
pub fn put_run<E: core::fmt::Debug>(
    sink: &mut dyn SceSink<Error = E>,
    run: &dyn RunWalk,
) -> Result<(), E> {
    crate::bounded::write_walked(run, run.len(), sink)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{ByteRun, CodecError, CountSink, SceSinkExt, SliceSink};
    use crate::table::{FrameBytes, FrameRun};

    /// That a cold read of `bytes` and the read in place it replaces consumed
    /// the same bytes and recorded the same verdict.
    fn alike(cold: &SceReader<'_>, held: &SceReader<'_>, what: &str, bytes: &[u8]) {
        assert_eq!(cold.position(), held.position(), "{what} of {bytes:?}");
        assert_eq!(cold.verdict(), held.verdict(), "{what} of {bytes:?}");
    }

    /// Every read here, on every prefix of each frame, answers what the read
    /// in place it replaces answers on the same prefix: the value, the bytes
    /// consumed and the verdict, the refusal included.
    #[test]
    fn each_cold_read_answers_what_its_read_in_place_answers() {
        let frames: [&[u8]; 7] = [
            &[0x05, 0x06, 0x07],
            &[0x80, 0x01, 0xAA],
            &[0xFF, 0xFF, 0x03, 0x01],
            &[0xFF, 0xFF, 0xFF, 0x0F],
            &[0xFF; 9],
            &[0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x00],
            &[0xFF, 0xFF, 0xFF, 0xFF, 0x1F, 0x02],
        ];
        for frame in frames {
            for cut in 0..=frame.len() {
                let bytes = &frame[..cut];

                let (mut cold, mut held) = (SceReader::new(bytes), SceReader::new(bytes));
                assert_eq!(read_u8(&mut cold), held.take_array::<1>()[0]);
                alike(&cold, &held, "a byte", bytes);

                let (mut cold, mut held) = (SceReader::new(bytes), SceReader::new(bytes));
                assert_eq!(read_vle_u16(&mut cold), held.read_vle_u16_inline());
                alike(&cold, &held, "a vle_u16", bytes);

                let (mut cold, mut held) = (SceReader::new(bytes), SceReader::new(bytes));
                assert_eq!(read_vle_u32(&mut cold), held.read_vle_u32_inline());
                alike(&cold, &held, "a vle_u32", bytes);

                let (mut cold, mut held) = (SceReader::new(bytes), SceReader::new(bytes));
                assert_eq!(read_vle_u64(&mut cold), held.read_vle_u64_inline());
                alike(&cold, &held, "a vle_u64", bytes);

                let (mut cold, mut held) = (SceReader::new(bytes), SceReader::new(bytes));
                assert_eq!(
                    read_quic_varint_u8(&mut cold),
                    held.read_quic_varint_u8_inline()
                );
                alike(&cold, &held, "a quic_varint_u8", bytes);

                let (mut cold, mut held) = (SceReader::new(bytes), SceReader::new(bytes));
                assert_eq!(
                    read_quic_varint_u16(&mut cold),
                    held.read_quic_varint_u16_inline()
                );
                alike(&cold, &held, "a quic_varint_u16", bytes);

                let (mut cold, mut held) = (SceReader::new(bytes), SceReader::new(bytes));
                assert_eq!(
                    read_quic_varint_u32(&mut cold),
                    held.read_quic_varint_u32_inline()
                );
                alike(&cold, &held, "a quic_varint_u32", bytes);

                let (mut cold, mut held) = (SceReader::new(bytes), SceReader::new(bytes));
                assert_eq!(
                    read_quic_varint_u64(&mut cold),
                    held.read_quic_varint_u64_inline()
                );
                alike(&cold, &held, "a quic_varint_u64", bytes);

                for n in 0..=frame.len() {
                    let (mut cold, mut held) = (SceReader::new(bytes), SceReader::new(bytes));
                    assert_eq!(take_slice(&mut cold, n), held.take_slice(n));
                    alike(&cold, &held, "a slice", bytes);
                }
            }
        }
    }

    /// A refusal is recorded as the read in place records it: the first one is
    /// the frame's, and a cold read after it is a no-op that reads zero.
    #[test]
    fn a_cold_read_records_the_first_refusal_and_reads_nothing_after_it() {
        let bytes = [0xFFu8, 0xFF, 0x7F, 9, 8, 7];
        let mut r = SceReader::new(&bytes);
        // A ZInt of 0x1FFFFF is past a 16-bit width.
        assert_eq!(read_vle_u16(&mut r), 0);
        assert_eq!(r.verdict(), Err(CodecError::VleWidthOverflow));
        assert_eq!(read_u8(&mut r), 0);
        assert_eq!(read_vle_u64(&mut r), 0);
        assert_eq!(take_slice(&mut r, 1), &[] as &[u8]);
        assert_eq!(r.remaining(), 0);
        assert_eq!(r.verdict(), Err(CodecError::VleWidthOverflow));
    }

    /// A write into a sink that refuses with `CodecError`.
    type Write = fn(&mut dyn SceSink<Error = CodecError>) -> Result<(), CodecError>;

    /// Each cold byte and slice write, into a window of every room up to what
    /// it needs, writes the bytes the write in place it replaces writes and
    /// refuses where it refuses; into a counter it counts what that write
    /// counts.
    #[test]
    fn a_cold_byte_or_slice_writes_what_its_write_in_place_writes() {
        let writes: [(Write, Write); 3] = [
            (|w| put_u8(w, 0xA5), |w| w.write_u8(0xA5)),
            (|w| put_slice(w, &[1, 2, 3]), |w| w.write_bytes(&[1, 2, 3])),
            (|w| put_slice(w, &[]), |w| w.write_bytes(&[])),
        ];
        for (cold_write, held_write) in writes {
            let mut cold = [0u8; 4];
            let mut held = [0u8; 4];
            for room in 0..=4 {
                let mut c = SliceSink::new(&mut cold[..room]);
                let mut h = SliceSink::new(&mut held[..room]);
                assert_eq!(cold_write(&mut c), held_write(&mut h), "in {room}");
                assert_eq!(c.into_written(), h.into_written(), "in {room}");
            }
        }
        let mut counted = CountSink::new();
        assert_eq!(put_u8(&mut counted, 1), Ok(()));
        assert_eq!(put_slice(&mut counted, &[1, 2, 3]), Ok(()));
        assert_eq!(counted.len(), 4);
    }

    /// A run a test lends by walking its slices, one of them empty.
    struct Chunks(&'static [&'static [u8]]);

    impl RunWalk for Chunks {
        fn len(&self) -> usize {
            self.0.iter().map(|s| s.len()).sum()
        }

        fn each(&self, f: &mut dyn FnMut(&[u8])) {
            for slice in self.0 {
                f(slice);
            }
        }
    }

    static CHUNKS: Chunks = Chunks(&[&[1], &[], &[2, 3]]);
    static PIECES: [FrameBytes<'static>; 3] = [
        FrameBytes::new(&[1]),
        FrameBytes::new(&[]),
        FrameBytes::new(&[2, 3]),
    ];

    /// The cold write of a run, laid out, walked or one slice, into a window of
    /// every room up to what it needs, writes the bytes the run's own write
    /// writes and refuses where it refuses; into a counter it counts them.
    #[test]
    fn a_cold_run_writes_what_the_runs_own_write_writes() {
        let writes: [(Write, Write); 3] = [
            (
                |w| put_run(w, &FrameRun::new(&PIECES)),
                |w| FrameRun::new(&PIECES).write_to(w),
            ),
            (
                |w| put_run(w, &FrameRun::walked(&CHUNKS)),
                |w| FrameRun::walked(&CHUNKS).write_to(w),
            ),
            (
                |w| put_run(w, &FrameBytes::new(&[1, 2, 3])),
                |w| w.write_bytes(&[1, 2, 3]),
            ),
        ];
        for (cold_write, held_write) in writes {
            let mut cold = [0u8; 4];
            let mut held = [0u8; 4];
            for room in 0..=4 {
                let mut c = SliceSink::new(&mut cold[..room]);
                let mut h = SliceSink::new(&mut held[..room]);
                assert_eq!(cold_write(&mut c), held_write(&mut h), "in {room}");
                assert_eq!(c.into_written(), h.into_written(), "in {room}");
            }
        }
        let mut counted = CountSink::new();
        assert_eq!(put_run(&mut counted, &FrameRun::walked(&CHUNKS)), Ok(()));
        assert_eq!(counted.len(), 3);
    }

    /// A cold VLE write, at every width and into a window of every room up to
    /// its longest, writes the bytes the write in place of that width writes
    /// and refuses where it refuses, writing nothing then; into a counter it
    /// counts what that write counts.
    #[test]
    fn a_cold_vle_writes_what_its_write_in_place_writes() {
        let values: [u64; 7] = [0, 0x7F, 0x80, 0x3FFF, 0x4000, 0x1F_FFFF, u64::MAX];
        for value in values {
            for bits in [16u32, 32, 64] {
                let value = match bits {
                    16 => value & u64::from(u16::MAX),
                    32 => value & u64::from(u32::MAX),
                    _ => value,
                };
                let mut cold = [0u8; 10];
                let mut held = [0u8; 10];
                for room in 0..=10 {
                    let mut c = SliceSink::new(&mut cold[..room]);
                    let mut h = SliceSink::new(&mut held[..room]);
                    let cold_said = put_vle(&mut c, value, bits);
                    let held_said = match bits {
                        16 => h.write_vle_u16(value as u16),
                        32 => h.write_vle_u32(value as u32),
                        _ => h.write_vle_u64(value),
                    };
                    assert_eq!(cold_said, held_said, "{value:#x} at {bits} in {room}");
                    assert_eq!(
                        c.into_written(),
                        h.into_written(),
                        "{value:#x} at {bits} in {room}"
                    );
                }
                let mut counted = CountSink::new();
                let mut count = CountSink::new();
                assert_eq!(put_vle(&mut counted, value, bits), Ok(()));
                let said = match bits {
                    16 => count.write_vle_u16(value as u16),
                    32 => count.write_vle_u32(value as u32),
                    _ => count.write_vle_u64(value),
                };
                assert_eq!(said, Ok(()));
                assert_eq!(counted.len(), count.len(), "{value:#x} at {bits}");
            }
        }
    }

    /// A cold QUIC variable-length integer write, at every width and into a
    /// window of every room up to its longest, writes the bytes the write in
    /// place of that width writes and refuses where it refuses, writing nothing
    /// then; into a counter it counts what that write counts (docs/adr/0198).
    #[test]
    fn a_cold_quic_varint_writes_what_its_write_in_place_writes() {
        let values: [u64; 8] = [
            0,
            0x25,
            0x3F,
            0x40,
            0x3FFF,
            0x4000,
            0x3FFF_FFFF,
            0x4000_0000,
        ];
        for value in values {
            for bits in [8u32, 16, 32, 64] {
                let value = match bits {
                    8 => value & u64::from(u8::MAX),
                    16 => value & u64::from(u16::MAX),
                    32 => value & u64::from(u32::MAX),
                    _ => value,
                };
                let mut cold = [0u8; 8];
                let mut held = [0u8; 8];
                for room in 0..=8 {
                    let mut c = SliceSink::new(&mut cold[..room]);
                    let mut h = SliceSink::new(&mut held[..room]);
                    let cold_said = put_quic_varint(&mut c, value);
                    let held_said = match bits {
                        8 => h.write_quic_varint_u8(value as u8),
                        16 => h.write_quic_varint_u16(value as u16),
                        32 => h.write_quic_varint_u32(value as u32),
                        _ => h.write_quic_varint_u64(value),
                    };
                    assert_eq!(cold_said, held_said, "{value:#x} at {bits} in {room}");
                    assert_eq!(
                        c.into_written(),
                        h.into_written(),
                        "{value:#x} at {bits} in {room}"
                    );
                }
                let mut counted = CountSink::new();
                assert_eq!(put_quic_varint(&mut counted, value), Ok(()));
                assert_eq!(
                    counted.len(),
                    crate::codec::quic_varint_len(value),
                    "{value:#x} at {bits}"
                );
            }
        }
    }
}

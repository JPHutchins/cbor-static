#![forbid(unsafe_code)]
#![cfg(all(feature = "embedded-io", feature = "std"))]
//! `to_writer` and `from_reader` over `embedded-io` and `std::io` are thin loops
//! over the resumable engine. Readers and writers that move any number of bytes per call give the
//! same bytes and values, their errors come back as `Io`, and a stream that ends early is
//! `UnexpectedEnd` at the bytes read. A buffered reader gives up only the bytes of the item read.

use cbor_static::{Cbor, Decode, ErrorKind, IoError, Tagged};
use proptest::prelude::*;
use rstest::rstest;

#[derive(Cbor, Debug, PartialEq)]
struct Reading {
    id: u32,
    name: String,
    samples: Vec<i16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<Tagged<1, u64>>,
    unit: char,
}

fn reading() -> (Reading, Vec<u8>) {
    let value = Reading {
        id: 70_000,
        name: "thermistor".into(),
        samples: vec![-1, 300, i16::MIN, 7],
        at: Some(Tagged(1_700_000_000)),
        unit: 'é',
    };
    let mut out = vec![0u8; 128];
    let len = cbor_static::to_slice(&value, &mut out).expect("encodes");
    out.truncate(len);
    (value, out)
}

/// A call to a mock reader or writer: where it fails, accepts nothing, or moves up to `step` bytes.
#[derive(Clone, Copy)]
struct Script {
    step: usize,
    fail_at: Option<usize>,
    zero_at: Option<usize>,
}

impl Script {
    const fn steps(step: usize) -> Self {
        Self {
            step,
            fail_at: None,
            zero_at: None,
        }
    }
}

#[derive(Debug, PartialEq)]
struct Failed(usize);

impl core::fmt::Display for Failed {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "failed at call {call}", call = self.0)
    }
}

impl core::error::Error for Failed {}

impl embedded_io::Error for Failed {
    fn kind(&self) -> embedded_io::ErrorKind {
        embedded_io::ErrorKind::Other
    }
}

struct Source<'a> {
    bytes: &'a [u8],
    script: Script,
    calls: usize,
}

impl Source<'_> {
    fn next(&mut self, buf: &mut [u8]) -> Result<usize, Failed> {
        let call = self.calls;
        self.calls += 1;
        if self.script.fail_at == Some(call) {
            return Err(Failed(call));
        }
        let n = self.script.step.min(buf.len()).min(self.bytes.len());
        buf[..n].copy_from_slice(&self.bytes[..n]);
        self.bytes = &self.bytes[n..];
        Ok(n)
    }
}

struct Sink {
    out: Vec<u8>,
    script: Script,
    calls: usize,
    flushes: usize,
}

impl Sink {
    fn next(&mut self, bytes: &[u8]) -> Result<usize, Failed> {
        let call = self.calls;
        self.calls += 1;
        if self.script.fail_at == Some(call) {
            return Err(Failed(call));
        }
        let n = if self.script.zero_at == Some(call) {
            0
        } else {
            self.script.step.min(bytes.len())
        };
        self.out.extend_from_slice(&bytes[..n]);
        Ok(n)
    }
}

impl embedded_io::ErrorType for Source<'_> {
    type Error = Failed;
}

impl embedded_io::Read for Source<'_> {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, Failed> {
        self.next(buf)
    }
}

impl embedded_io::ErrorType for Sink {
    type Error = Failed;
}

impl embedded_io::Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> Result<usize, Failed> {
        self.next(bytes)
    }

    fn flush(&mut self) -> Result<(), Failed> {
        self.flushes += 1;
        Ok(())
    }
}

impl std::io::Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.next(bytes).map_err(std::io::Error::other)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.flushes += 1;
        Ok(())
    }
}

/// A [`Source`] read through a buffer of `capacity` bytes, under both `BufRead` traits.
struct Buffering<'a> {
    source: Source<'a>,
    capacity: usize,
    held: Vec<u8>,
    at: usize,
}

impl Buffering<'_> {
    fn fill(&mut self) -> Result<&[u8], Failed> {
        if self.at == self.held.len() {
            let mut fresh = vec![0; self.capacity];
            let filled = self.source.next(&mut fresh)?;
            fresh.truncate(filled);
            self.held = fresh;
            self.at = 0;
        }
        Ok(&self.held[self.at..])
    }

    fn take(&mut self, used: usize) {
        assert!(
            used <= self.held.len() - self.at,
            "consumes only what it was lent"
        );
        self.at += used;
    }

    /// The bytes not yet consumed: what is held, then what the source has yet to give.
    fn rest(&self) -> Vec<u8> {
        [&self.held[self.at..], self.source.bytes].concat()
    }
}

impl embedded_io::ErrorType for Buffering<'_> {
    type Error = Failed;
}

impl embedded_io::Read for Buffering<'_> {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, Failed> {
        let held = self.fill()?;
        let n = held.len().min(buf.len());
        buf[..n].copy_from_slice(&held[..n]);
        self.take(n);
        Ok(n)
    }
}

impl embedded_io::BufRead for Buffering<'_> {
    fn fill_buf(&mut self) -> Result<&[u8], Failed> {
        self.fill()
    }

    fn consume(&mut self, used: usize) {
        self.take(used);
    }
}

impl std::io::Read for Buffering<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        embedded_io::Read::read(self, buf).map_err(std::io::Error::other)
    }
}

impl std::io::BufRead for Buffering<'_> {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        self.fill().map_err(std::io::Error::other)
    }

    fn consume(&mut self, used: usize) {
        self.take(used);
    }
}

/// An `std::io` error as the `Failed` it wraps, or its kind.
fn failed(error: IoError<std::io::Error>) -> IoError<Result<Failed, std::io::ErrorKind>> {
    match error {
        IoError::Io(error) => IoError::Io(
            error
                .into_inner()
                .and_then(|inner| inner.downcast::<Failed>().ok())
                .map(|failed| *failed)
                .ok_or(std::io::ErrorKind::Other),
        ),
        IoError::Cbor(error) => IoError::Cbor(error),
    }
}

/// An `std::io` error that wraps a `Failed`, as that `Failed`.
fn unwrapped(error: IoError<std::io::Error>) -> IoError<Failed> {
    match failed(error) {
        IoError::Io(Ok(failed)) => IoError::Io(failed),
        IoError::Io(Err(kind)) => panic!("{kind:?}"),
        IoError::Cbor(error) => IoError::Cbor(error),
    }
}

fn source(bytes: &[u8], script: Script) -> Source<'_> {
    Source {
        bytes,
        script,
        calls: 0,
    }
}

fn sink(script: Script) -> Sink {
    Sink {
        out: Vec::new(),
        script,
        calls: 0,
        flushes: 0,
    }
}

fn buffering(bytes: &[u8], script: Script, capacity: usize) -> Buffering<'_> {
    Buffering {
        source: source(bytes, script),
        capacity,
        held: Vec::new(),
        at: 0,
    }
}

/// The forms that decode from a buffered reader.
#[derive(Clone, Copy, Debug)]
enum Buffered {
    Std,
    Embedded,
}

impl Buffered {
    fn read<T: for<'de> Decode<'de>>(self, reader: &mut Buffering) -> Result<T, IoError<Failed>> {
        match self {
            Self::Std => cbor_static::io::from_reader(reader).map_err(unwrapped),
            Self::Embedded => cbor_static::embedded_io::from_buf_reader(reader),
        }
    }
}

/// A buffered read of `bytes` through `capacity` bytes, with what is left unread after it.
fn read_buffered(
    form: Buffered,
    bytes: &[u8],
    script: Script,
    capacity: usize,
) -> (Result<Reading, IoError<Failed>>, Buffering<'_>) {
    let mut reader = buffering(bytes, script, capacity);
    (form.read(&mut reader), reader)
}

/// A source that moves as much as it is asked for, so the reader's buffer sets each read.
const WHOLE: Script = Script::steps(usize::MAX);

#[derive(Clone, Copy, Debug)]
enum Cut {
    AfterTheFirstHead,
    Halfway,
    BeforeTheLastByte,
}

impl Cut {
    const fn of(self, len: usize) -> usize {
        match self {
            Self::AfterTheFirstHead => 1,
            Self::Halfway => len / 2,
            Self::BeforeTheLastByte => len - 1,
        }
    }
}

/// Which of the calls that a whole read or write makes is the one that fails.
#[derive(Clone, Copy, Debug)]
enum Failing {
    First,
    Middle,
    Last,
}

impl Failing {
    const fn of(self, calls: usize) -> usize {
        match self {
            Self::First => 0,
            Self::Middle => calls / 2,
            Self::Last => calls - 1,
        }
    }
}

/// Each form at each of the reader's buffer `$size`s, by any further `#[values]` named.
macro_rules! at_buffer_sizes {
    (
        $sizes:tt
        $(
            fn $name:ident($form:ident, $capacity:ident $(, $extra:ident: $extra_type:ty = [$($value:expr),+])?)
            $body:block
        )+
    ) => {$(
        #[rstest]
        fn $name(
            #[values(Buffered::Std, Buffered::Embedded)] $form: Buffered,
            #[values $sizes] $capacity: usize,
            $(#[values($($value),+)] $extra: $extra_type,)?
        ) $body
    )+};
}

/// The macro named first, given every size from 1 to 64 bytes.
#[cfg(not(miri))]
macro_rules! at_every_buffer_size {
    ($given:ident; $($tests:tt)+) => {
        $given! {
            (
                1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
                24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44,
                45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64
            )
            $($tests)+
        }
    };
}

/// The macro named first, given the smallest and largest sizes only, which Miri interprets in time.
#[cfg(miri)]
macro_rules! at_every_buffer_size {
    ($given:ident; $($tests:tt)+) => {
        $given! { (1, 64) $($tests)+ }
    };
}

at_every_buffer_size! {
    at_buffer_sizes;

    fn a_buffered_read_takes_the_item_and_nothing_after_it(form, capacity) {
        let (value, bytes) = reading();
        let (read, reader) = read_buffered(form, &bytes, WHOLE, capacity);
        assert_eq!(read, Ok(value));
        assert_eq!(reader.rest(), b"");
    }

    fn a_sequence_is_read_by_repeated_calls_and_loses_no_bytes(form, capacity) {
        let (value, bytes) = reading();
        let stream = [bytes.as_slice(), b"\x19\x01\xf4", b"\x63ab"].concat();
        let mut reader = buffering(&stream, WHOLE, capacity);
        assert_eq!(form.read::<Reading>(&mut reader), Ok(value));
        assert_eq!(reader.rest(), b"\x19\x01\xf4\x63ab");
        assert_eq!(form.read::<u16>(&mut reader), Ok(500));
        assert_eq!(reader.rest(), b"\x63ab");
    }

    fn a_buffered_item_cut_short_is_unexpected_end_at_the_cut(
        form,
        capacity,
        cut: Cut = [Cut::AfterTheFirstHead, Cut::Halfway, Cut::BeforeTheLastByte]
    ) {
        let (_, bytes) = reading();
        let cut = cut.of(bytes.len());
        assert_eq!(
            kind_at(&read_buffered(form, &bytes[..cut], WHOLE, capacity).0),
            Some((ErrorKind::UnexpectedEnd, u32::try_from(cut).expect("short")))
        );
    }

    fn a_buffered_reader_error_is_returned_as_io(
        form,
        capacity,
        failing: Failing = [Failing::First, Failing::Middle, Failing::Last]
    ) {
        let (_, bytes) = reading();
        let fail_at = failing.of(read_buffered(form, &bytes, WHOLE, capacity).1.source.calls);
        let script = Script {
            fail_at: Some(fail_at),
            ..WHOLE
        };
        assert_eq!(
            read_buffered(form, &bytes, script, capacity).0,
            Err(IoError::Io(Failed(fail_at)))
        );
    }
}

#[rstest]
fn an_empty_buffered_stream_is_unexpected_end_at_0(
    #[values(Buffered::Std, Buffered::Embedded)] form: Buffered,
) {
    assert_eq!(
        kind_at(&read_buffered(form, b"", WHOLE, 8).0),
        Some((ErrorKind::UnexpectedEnd, 0))
    );
}

/// A reader that is interrupted before every read, its end included.
struct Interrupting<'a> {
    bytes: &'a [u8],
    interrupt: bool,
}

impl std::io::Read for Interrupting<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.interrupt = !self.interrupt;
        if self.interrupt {
            return Err(std::io::ErrorKind::Interrupted.into());
        }
        std::io::Read::read(&mut self.bytes, buf)
    }
}

fn interrupting(bytes: &[u8]) -> std::io::BufReader<Interrupting<'_>> {
    std::io::BufReader::with_capacity(
        4,
        Interrupting {
            bytes,
            interrupt: false,
        },
    )
}

#[test]
fn a_std_fill_interrupted_is_retried() {
    let (value, bytes) = reading();
    assert_eq!(
        cbor_static::io::from_reader::<Reading, _>(&mut interrupting(&bytes)).ok(),
        Some(value)
    );
}

#[test]
fn a_std_stream_ending_after_an_interrupted_fill_is_unexpected_end() {
    let (_, bytes) = reading();
    let cut = bytes.len() - 1;
    assert_eq!(
        kind_at(&cbor_static::io::from_reader::<Reading, _>(
            &mut interrupting(&bytes[..cut])
        )),
        Some((ErrorKind::UnexpectedEnd, u32::try_from(cut).expect("short")))
    );
}

#[test]
fn a_std_writer_error_is_returned_as_io() {
    let (value, _) = reading();
    let mut writer = sink(Script {
        fail_at: Some(2),
        ..Script::steps(4)
    });
    assert_eq!(
        cbor_static::io::to_writer(&value, &mut writer).map_err(unwrapped),
        Err(IoError::Io(Failed(2)))
    );
}

#[test]
fn a_std_writer_that_takes_nothing_is_write_zero() {
    let (value, _) = reading();
    let mut writer = sink(Script {
        zero_at: Some(1),
        ..Script::steps(4)
    });
    assert!(matches!(
        cbor_static::io::to_writer(&value, &mut writer),
        Err(IoError::Io(error)) if error.kind() == std::io::ErrorKind::WriteZero
    ));
}

#[test]
fn a_std_write_shorter_than_the_scratch_goes_out_in_one_write() {
    let (value, bytes) = reading();
    let mut writer = sink(WHOLE);
    assert_eq!(
        cbor_static::io::to_writer(&value, &mut writer).ok(),
        Some(bytes.len())
    );
    assert_eq!((writer.out, writer.calls, writer.flushes), (bytes, 1, 0));
}

#[test]
fn a_std_write_longer_than_the_scratch_goes_out_in_parts_and_reads_back() {
    let long = "a".repeat(20_000);
    let mut writer = sink(WHOLE);
    assert_eq!(
        cbor_static::io::to_writer(&long, &mut writer).ok(),
        Some(long.len() + 3)
    );
    assert!(writer.calls > 1, "{calls} writes", calls = writer.calls);
    assert_eq!(
        cbor_static::io::from_reader::<String, _>(&mut writer.out.as_slice()).ok(),
        Some(long)
    );
}

fn read_embedded(
    bytes: &[u8],
    script: Script,
    buf: usize,
) -> (Result<Reading, IoError<Failed>>, usize) {
    let mut reader = source(bytes, script);
    let read = cbor_static::embedded_io::from_reader::<Reading, _>(&mut reader, &mut vec![0; buf])
        .map(|(value, rest)| {
            assert!(rest.is_empty(), "nothing follows the item");
            value
        });
    (read, reader.calls)
}

fn write_embedded(
    value: &Reading,
    script: Script,
    buf: usize,
) -> (Result<usize, IoError<Failed>>, Sink) {
    let mut writer = sink(script);
    let written = cbor_static::embedded_io::to_writer(value, &mut writer, &mut vec![0; buf]);
    (written, writer)
}

fn kind_at<T, E>(result: &Result<T, IoError<E>>) -> Option<(ErrorKind, u32)> {
    match result {
        Err(IoError::Cbor(error)) => Some((error.kind, error.offset)),
        _ => None,
    }
}

/// One test per scratch buffer size, step a mock moves per call, and further argument.
macro_rules! at_cells {
    (
        $steps:tt $sizes:tt
        $(
            fn $name:ident($buf:ident, $step:ident $(, $extra:ident: $extra_type:ty = [$($value:expr),+])?)
            $body:block
        )+
    ) => {$(
        #[rstest]
        fn $name(
            #[values $sizes] $buf: usize,
            #[values $steps] $step: usize,
            $(#[values($($value),+)] $extra: $extra_type,)?
        ) $body
    )+};
}

#[cfg(not(miri))]
macro_rules! at_every_step {
    ($($tests:tt)+) => {
        at_cells! { (1, 2, 3, 4, 5, 6, 7, 8) $($tests)+ }
    };
}

/// [`at_cells`] at the smallest and largest steps only, which Miri interprets in time.
#[cfg(miri)]
macro_rules! at_every_step {
    ($($tests:tt)+) => {
        at_cells! { (1, 8) $($tests)+ }
    };
}

at_every_buffer_size! {
    at_every_step;

    fn any_buffer_size_and_step_writes_and_reads_the_same_item(buf, step) {
        let (value, bytes) = reading();
        let (written, writer) = write_embedded(&value, Script::steps(step), buf);
        assert_eq!(written, Ok(bytes.len()));
        assert_eq!((&writer.out, writer.flushes), (&bytes, 0));
        assert_eq!(read_embedded(&bytes, Script::steps(step), buf).0, Ok(value));
    }

    fn a_reader_error_is_returned_as_io(
        buf,
        step,
        failing: Failing = [Failing::First, Failing::Middle, Failing::Last]
    ) {
        reader_fails(buf, step, |calls| failing.of(calls));
    }

    fn a_writer_error_is_returned_as_io(
        buf,
        step,
        failing: Failing = [Failing::First, Failing::Middle, Failing::Last]
    ) {
        writer_fails(buf, step, |calls| failing.of(calls));
    }

    fn an_embedded_writer_that_takes_nothing_is_too_small_at_the_bytes_it_took(
        buf,
        step,
        failing: Failing = [Failing::First, Failing::Middle, Failing::Last]
    ) {
        writer_takes_nothing(buf, step, |calls| failing.of(calls));
    }

    fn a_stream_cut_short_is_unexpected_end_at_the_cut(
        buf,
        step,
        cut: Cut = [Cut::AfterTheFirstHead, Cut::Halfway, Cut::BeforeTheLastByte]
    ) {
        stream_ends(buf, step, |len| cut.of(len));
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: if cfg!(miri) { 4 } else { 4096 },
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn a_failure_at_any_call_or_byte_is_returned(
        buf in 1..=64_usize,
        step in 1..=8_usize,
        at in any::<prop::sample::Index>(),
    ) {
        reader_fails(buf, step, |calls| at.index(calls));
        writer_fails(buf, step, |calls| at.index(calls));
        writer_takes_nothing(buf, step, |calls| at.index(calls));
        stream_ends(buf, step, |len| at.index(len));
    }
}

/// A read whose call `fail_at` picks, of as many as a whole read makes, fails.
fn reader_fails(buf: usize, step: usize, fail_at: impl FnOnce(usize) -> usize) {
    let (_, bytes) = reading();
    let fail_at = fail_at(read_embedded(&bytes, Script::steps(step), buf).1);
    assert_eq!(
        read_embedded(
            &bytes,
            Script {
                fail_at: Some(fail_at),
                ..Script::steps(step)
            },
            buf
        )
        .0,
        Err(IoError::Io(Failed(fail_at)))
    );
}

/// A write whose call `fail_at` picks, of as many as a whole write makes, fails.
fn writer_fails(buf: usize, step: usize, fail_at: impl FnOnce(usize) -> usize) {
    let (value, _) = reading();
    let fail_at = fail_at(write_embedded(&value, Script::steps(step), buf).1.calls);
    assert_eq!(
        write_embedded(
            &value,
            Script {
                fail_at: Some(fail_at),
                ..Script::steps(step)
            },
            buf
        )
        .0,
        Err(IoError::Io(Failed(fail_at)))
    );
}

/// A write whose call `zero_at` picks, of as many as a whole write makes, takes no bytes.
fn writer_takes_nothing(buf: usize, step: usize, zero_at: impl FnOnce(usize) -> usize) {
    let (value, _) = reading();
    let (written, writer) = write_embedded(
        &value,
        Script {
            zero_at: Some(zero_at(
                write_embedded(&value, Script::steps(step), buf).1.calls,
            )),
            ..Script::steps(step)
        },
        buf,
    );
    assert_eq!(
        kind_at(&written),
        Some((
            ErrorKind::BufferTooSmall,
            u32::try_from(writer.out.len()).expect("short")
        ))
    );
}

/// The stream ends at the byte that `cut` picks, of as many as the item has.
fn stream_ends(buf: usize, step: usize, cut: impl FnOnce(usize) -> usize) {
    let (_, bytes) = reading();
    let cut = cut(bytes.len());
    assert_eq!(
        kind_at(&read_embedded(&bytes[..cut], Script::steps(step), buf).0),
        Some((ErrorKind::UnexpectedEnd, u32::try_from(cut).expect("short")))
    );
}

#[test]
fn an_empty_buffer_is_too_small_in_either_direction() {
    let (value, bytes) = reading();
    assert_eq!(
        kind_at(&read_embedded(&bytes, Script::steps(5), 0).0),
        Some((ErrorKind::BufferTooSmall, 0))
    );
    assert_eq!(
        kind_at(&write_embedded(&value, Script::steps(5), 0).0),
        Some((ErrorKind::BufferTooSmall, 0))
    );
}

#[test]
fn the_rest_of_the_last_read_is_the_next_item() {
    let mut reader = b"\x01\x02\x03".as_slice();
    let mut buf = [0u8; 2];
    let (first, rest) =
        cbor_static::embedded_io::from_reader::<u8, _>(&mut reader, &mut buf).expect("reads");
    assert_eq!((first, rest), (1, b"\x02".as_slice()));
    assert_eq!(reader, b"\x03");
}

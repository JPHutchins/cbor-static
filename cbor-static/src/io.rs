#![deny(unsafe_code)]
//! Encoding to [`std::io::Write`] and decoding from [`std::io::BufRead`].

use std::io::{self, BufRead, Write};

use crate::schema::{Decode, Encode};
use crate::streams::{Buffered, IoError, Resume};

/// Encodes `value` to `writer`, returning the bytes written. Nothing is flushed.
///
/// ```
/// let mut out = Vec::new();
/// assert_eq!(cbor_static::io::to_writer(&[1u8, 2], &mut out)?, 3);
/// assert_eq!(out, b"\x82\x01\x02");
/// # Ok::<(), cbor_static::IoError<std::io::Error>>(())
/// ```
///
/// # Errors
/// [`IoError::Io`] for the writer's error, [`std::io::ErrorKind::WriteZero`] included.
/// [`IoError::Cbor`] as [`crate::Encoder::resume`]. In one-shot builds
/// (`--cfg cbor_static_oneshot`), whose encoder moves some parts whole, such as a string with
/// its head, [`crate::ErrorKind::BufferTooSmall`] also for one longer than the buffer it passes
/// through on its way to `writer`.
pub fn to_writer<T: Encode, W: Write>(
    value: &T,
    writer: &mut W,
) -> Result<usize, IoError<io::Error>> {
    use crate::engine::Encoder;

    let mut encoder = Encoder::new(value);
    written(&mut |out| encoder.resume(out), writer)
}

/// [`to_writer`] in the indefinite-length form of [`crate::to_slice_indefinite`], every map and
/// array in the output re-formed, a raw view's or a [`crate::Verbatim`]'s included.
///
/// ```
/// let mut out = Vec::new();
/// assert_eq!(cbor_static::io::to_writer_indefinite(&[[1u8]], &mut out)?, 5);
/// assert_eq!(out, b"\x9f\x9f\x01\xff\xff");
/// # Ok::<(), cbor_static::IoError<std::io::Error>>(())
/// ```
///
/// # Errors
/// As [`to_writer`], and as [`crate::to_slice_indefinite`], whose limit takes the place of the
/// buffer's in one-shot builds.
pub fn to_writer_indefinite<T: Encode, W: Write>(
    value: &T,
    writer: &mut W,
) -> Result<usize, IoError<io::Error>> {
    use crate::engine::IndefiniteEncoder;

    let mut encoder = IndefiniteEncoder::new(value);
    written(&mut |out| encoder.resume(out), writer)
}

fn written<W: Write>(resume: &mut Resume<'_>, writer: &mut W) -> Result<usize, IoError<io::Error>> {
    use crate::streams::drained;

    drained(resume, &mut [0; SCRATCH], &mut |part, _| {
        writer.write_all(part).map_err(IoError::Io)
    })
}

/// Decodes one item from `reader`, consuming only its bytes, so the rest of an RFC 8742 sequence
/// stays in `reader` for the next call.
///
/// ```
/// let mut reader = b"\x01\x19\x01\xf4".as_slice();
/// assert_eq!(cbor_static::io::from_reader::<u16, _>(&mut reader)?, 1);
/// assert_eq!(cbor_static::io::from_reader::<u16, _>(&mut reader)?, 500);
/// assert!(reader.is_empty());
/// # Ok::<(), cbor_static::IoError<std::io::Error>>(())
/// ```
///
/// A reader that isn't buffered, such as a [`std::fs::File`], is wrapped in one
/// [`std::io::BufReader`] that every call reads through, since what it reads ahead stays in it;
/// one that isn't wrapped doesn't compile:
///
/// ```
/// let mut reader = std::io::BufReader::new(std::io::repeat(0x07));
/// assert_eq!(cbor_static::io::from_reader::<u8, _>(&mut reader)?, 7);
/// # Ok::<(), cbor_static::IoError<std::io::Error>>(())
/// ```
///
/// ```compile_fail,E0277
/// let _ = cbor_static::io::from_reader::<u8, _>(&mut std::io::repeat(0x07));
/// ```
///
/// Nor does a type that borrows its input:
///
/// ```compile_fail
/// let mut reader = b"\x61a".as_slice();
/// let _ = cbor_static::io::from_reader::<&str, _>(&mut reader);
/// ```
///
/// # Errors
/// [`IoError::Io`] for the reader's error, save [`std::io::ErrorKind::Interrupted`], which is
/// retried. [`IoError::Cbor`] as [`crate::Decoder::feed`], or with
/// [`crate::ErrorKind::UnexpectedEnd`] at the bytes read when the reader ends first, offset 0 for
/// an empty stream. In one-shot builds (`--cfg cbor_static_oneshot`), `UnexpectedEnd` also for a
/// head or a string split between two fills of `reader`'s buffer. After an error, how much of the
/// item `reader` has given up is unspecified.
pub fn from_reader<T: for<'de> Decode<'de>, R: BufRead>(
    reader: &mut R,
) -> Result<T, IoError<io::Error>> {
    use crate::streams::buffered;

    buffered(&mut Retried(reader))
}

/// A reader whose interrupted fills are retried.
struct Retried<'r, R>(&'r mut R);

impl<R: BufRead> Buffered<io::Error> for Retried<'_, R> {
    fn fill(&mut self) -> Result<&[u8], io::Error> {
        loop {
            match self.0.fill_buf() {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
                Ok([]) => return Ok(&[]),
                Ok(_) => return self.0.fill_buf(),
            }
        }
    }

    fn consume(&mut self, used: usize) {
        self.0.consume(used);
    }
}

/// The bytes encoded at a time on their way to the writer.
const SCRATCH: usize = 8 * 1024;

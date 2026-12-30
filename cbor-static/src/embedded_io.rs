#![deny(unsafe_code)]
//! Encoding to and decoding from `embedded-io` 0.7's blocking [`Write`], [`Read`] and
//! [`BufRead`].

use ::embedded_io::{BufRead, Read, Write};

use crate::schema::{Decode, Encode};
use crate::streams::{Buffered, IoError, drained};

/// Encodes `value` to `writer` through the scratch `buf`, returning the bytes written. Nothing is
/// flushed.
///
/// ```
/// let mut out = [0u8; 8];
/// let mut writer = out.as_mut_slice();
/// assert_eq!(
///     cbor_static::embedded_io::to_writer(&("hi", 500u16), &mut writer, &mut [0u8; 2])?,
///     7
/// );
/// assert_eq!(out[..7], *b"\x82\x62hi\x19\x01\xf4");
/// # Ok::<(), cbor_static::IoError<embedded_io::SliceWriteError>>(())
/// ```
///
/// # Errors
/// [`IoError::Io`] for the writer's error. [`IoError::Cbor`] as [`crate::Encoder::resume`], or
/// with [`crate::ErrorKind::BufferTooSmall`] for an empty `buf`, or for a writer that accepts none
/// of a non-empty part, at the bytes written before it. In one-shot builds
/// (`--cfg cbor_static_oneshot`), whose encoder moves some parts whole, such as a string with
/// its head, `BufferTooSmall` also for one longer than `buf`.
pub fn to_writer<T: Encode, W: Write>(
    value: &T,
    writer: &mut W,
    buf: &mut [u8],
) -> Result<usize, IoError<W::Error>> {
    use crate::engine::Encoder;

    let mut encoder = Encoder::new(value);
    drained(&mut |out| encoder.resume(out), buf, &mut written_to(writer))
}

/// [`to_writer`] in the indefinite-length form of [`crate::to_slice_indefinite`], every map and
/// array in the output re-formed, a raw view's or a [`crate::Verbatim`]'s included.
///
/// ```
/// let mut out = [0u8; 8];
/// let mut writer = out.as_mut_slice();
/// assert_eq!(
///     cbor_static::embedded_io::to_writer_indefinite(&("hi", [1u8]), &mut writer, &mut [0u8; 2])?,
///     8
/// );
/// assert_eq!(out, *b"\x9f\x62hi\x9f\x01\xff\xff");
/// # Ok::<(), cbor_static::IoError<embedded_io::SliceWriteError>>(())
/// ```
///
/// # Errors
/// As [`to_writer`], and as [`crate::to_slice_indefinite`], whose limit takes the place of `buf`'s
/// in one-shot builds.
pub fn to_writer_indefinite<T: Encode, W: Write>(
    value: &T,
    writer: &mut W,
    buf: &mut [u8],
) -> Result<usize, IoError<W::Error>> {
    use crate::engine::IndefiniteEncoder;

    let mut encoder = IndefiniteEncoder::new(value);
    drained(&mut |out| encoder.resume(out), buf, &mut written_to(writer))
}

/// Writes each part whole to `writer`, given the bytes written before it, looping over `write`
/// rather than taking embedded-io's `write_all`, whose `Ok(0)` panics.
fn written_to<W: Write>(
    writer: &mut W,
) -> impl FnMut(&[u8], usize) -> Result<(), IoError<W::Error>> + '_ {
    use crate::streams::too_small;

    |mut part, mut written| {
        while !part.is_empty() {
            match writer.write(part).map_err(IoError::Io)? {
                0 => return Err(too_small(written)),
                taken => {
                    part = part.get(taken..).unwrap_or_default();
                    written += taken;
                }
            }
        }
        Ok(())
    }
}

/// Decodes one item from `reader` through the scratch `buf`, returning it with the rest of the
/// last read: the start of the next item of an RFC 8742 sequence. Nothing past that read is read.
///
/// ```
/// let mut reader = b"\x82\x01\x02\x63abc".as_slice();
/// let mut buf = [0u8; 4];
/// let (pair, rest) = cbor_static::embedded_io::from_reader::<(u8, u8), _>(&mut reader, &mut buf)?;
/// assert_eq!((pair, rest), ((1, 2), b"\x63".as_slice()));
/// # Ok::<(), cbor_static::IoError<core::convert::Infallible>>(())
/// ```
///
/// A type that borrows its input can't be read:
///
/// ```compile_fail
/// let mut reader = b"\x61a".as_slice();
/// let _ = cbor_static::embedded_io::from_reader::<&str, _>(&mut reader, &mut [0u8; 4]);
/// ```
///
/// # Errors
/// [`IoError::Io`] for the reader's error. [`IoError::Cbor`] as [`crate::Decoder::feed`], or with
/// [`crate::ErrorKind::UnexpectedEnd`] at the bytes read when the reader ends first, offset 0 for
/// an empty stream, or [`crate::ErrorKind::BufferTooSmall`] for an empty `buf`. In one-shot builds
/// (`--cfg cbor_static_oneshot`), `UnexpectedEnd` also for a head or a string split between reads.
pub fn from_reader<'b, T: for<'de> Decode<'de>, R: Read>(
    reader: &mut R,
    buf: &'b mut [u8],
) -> Result<(T, &'b [u8]), IoError<R::Error>> {
    use crate::streams::decoded;

    decoded(buf, &mut |chunk| reader.read(chunk))
}

/// Decodes one item from `reader`, consuming only its bytes, so the rest of an RFC 8742 sequence
/// stays in `reader` for the next call.
///
/// ```
/// let mut reader = b"\x82\x01\x02\x63abc".as_slice();
/// assert_eq!(
///     cbor_static::embedded_io::from_buf_reader::<(u8, u8), _>(&mut reader)?,
///     (1, 2)
/// );
/// assert_eq!(reader, b"\x63abc");
/// # Ok::<(), cbor_static::IoError<core::convert::Infallible>>(())
/// ```
///
/// A reader that is only [`Read`] doesn't compile:
///
/// ```compile_fail,E0277
/// struct Unbuffered;
///
/// impl embedded_io::ErrorType for Unbuffered {
///     type Error = core::convert::Infallible;
/// }
///
/// impl embedded_io::Read for Unbuffered {
///     fn read(&mut self, _: &mut [u8]) -> Result<usize, Self::Error> {
///         Ok(0)
///     }
/// }
///
/// let _ = cbor_static::embedded_io::from_buf_reader::<u8, _>(&mut Unbuffered);
/// ```
///
/// # Errors
/// As [`from_reader`], but for a buffer too small.
pub fn from_buf_reader<T: for<'de> Decode<'de>, R: BufRead>(
    reader: &mut R,
) -> Result<T, IoError<R::Error>> {
    use crate::streams::buffered;

    buffered(reader)
}

impl<R: BufRead> Buffered<R::Error> for R {
    fn fill(&mut self) -> Result<&[u8], R::Error> {
        self.fill_buf()
    }

    fn consume(&mut self, used: usize) {
        BufRead::consume(self, used);
    }
}

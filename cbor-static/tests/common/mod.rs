#![allow(dead_code, reason = "each test crate uses some of these helpers")]

pub mod lean;

use core::fmt::Debug;
use core::mem::MaybeUninit;

use cbor_static::{Decode, Decoder, Encode, ErrorKind, Fed};

/// What a correct owned type does: `value` encodes to exactly `bytes`, whole and
/// in every output chunk size up to 64, and `bytes` decodes to `value`, whole and in every input
/// chunk size up to 64, as its type claims.
pub fn golden<T>(value: &T, bytes: &[u8])
where
    T: Encode + for<'de> Decode<'de> + Copy + PartialEq + Debug,
{
    assert!(!<T as Decode<'_>>::CONTIGUOUS, "claims contiguous input");
    assert_eq!(encode(value), bytes, "encode");
    assert_eq!(decode::<T>(bytes), Ok(*value), "decode");
    #[cfg(any(feature = "embedded-io", feature = "std"))]
    streamed(value, bytes);
    for chunk in 1..=64 {
        assert_eq!(
            chunked_encode(value, chunk),
            bytes,
            "encode in chunks of {chunk}"
        );
        assert_eq!(
            chunked_decode::<T>(bytes, chunk),
            Ok(*value),
            "decode in chunks of {chunk}"
        );
    }
}

/// `golden` for a type that is not `Copy`, compared where it was decoded.
pub fn golden_in_place<T>(value: &T, bytes: &[u8])
where
    T: Encode + for<'de> Decode<'de> + PartialEq + Debug,
{
    golden_released(value, bytes, |_| {});
}

/// `golden_in_place`, which hands each slot a decode completed to `release`.
pub fn golden_released<T>(value: &T, bytes: &[u8], release: impl Fn(&mut MaybeUninit<T>))
where
    T: Encode + for<'de> Decode<'de> + PartialEq + Debug,
{
    assert!(!<T as Decode<'_>>::CONTIGUOUS, "claims contiguous input");
    assert_eq!(encode(value), bytes, "encode");
    #[cfg(any(feature = "embedded-io", feature = "std"))]
    streamed(value, bytes);
    for chunk in 1..=64 {
        assert_eq!(
            chunked_encode(value, chunk),
            bytes,
            "encode in chunks of {chunk}"
        );
        let mut slot = MaybeUninit::uninit();
        let mut decoder = Decoder::<T>::new(&mut slot);
        for piece in bytes.chunks(chunk) {
            if let Ok(Fed::Done(_)) = decoder.feed(piece) {
                break;
            }
        }
        let equal = decoder.finish().map(|decoded| &*decoded == value);
        drop(decoder);
        if equal.is_ok() {
            release(&mut slot);
        }
        assert_eq!(equal, Ok(true), "decode in chunks of {chunk}");
    }
}

/// `golden` for internally and adjacently tagged values, whose decoding needs contiguous
/// input: encoding still resumes at every chunk size, and decoding in chunks either
/// succeeds or reports `NeedContiguous`, as its type claims.
pub fn golden_contiguous<T>(value: &T, bytes: &[u8])
where
    T: Encode + for<'de> Decode<'de> + Copy + PartialEq + Debug,
{
    assert!(<T as Decode<'_>>::CONTIGUOUS, "claims chunked input");
    assert_eq!(encode(value), bytes, "encode");
    assert_eq!(decode::<T>(bytes), Ok(*value), "decode");
    for chunk in 1..=64 {
        assert_eq!(
            chunked_encode(value, chunk),
            bytes,
            "encode in chunks of {chunk}"
        );
        assert!(
            matches!(
                chunked_decode::<T>(bytes, chunk),
                Err(ErrorKind::NeedContiguous)
            ) || chunked_decode::<T>(bytes, chunk) == Ok(*value),
            "decode in chunks of {chunk}"
        );
    }
    assert_eq!(chunked_decode::<T>(bytes, bytes.len()), Ok(*value));
}

#[cfg(any(feature = "embedded-io", feature = "std"))]
/// `value` written through every scratch buffer size up to 64 over `embedded-io`, or once
/// over `std::io`, is `bytes`; and `bytes` read through each scratch size over `embedded-io`, or
/// through a `BufReader` holding that many bytes over `std::io`, is `value`.
pub fn streamed<T>(value: &T, bytes: &[u8])
where
    T: Encode + for<'de> Decode<'de> + PartialEq + Debug,
{
    for size in (1..=64).filter(|size| !cfg!(miri) || [1, 2, 9, 64].contains(size)) {
        #[cfg(feature = "embedded-io")]
        {
            use cbor_static::embedded_io::{from_reader, to_writer};

            let mut scratch = vec![0u8; size];
            let mut out = vec![0u8; bytes.len()];
            assert_eq!(
                to_writer(value, &mut out.as_mut_slice(), &mut scratch),
                Ok(bytes.len()),
                "embedded-io write through {size}"
            );
            assert_eq!(out, bytes, "embedded-io write through {size}");
            let (read, rest) =
                from_reader::<T, _>(&mut &*bytes, &mut scratch).expect("embedded-io read");
            assert_eq!(
                (&read, rest),
                (value, [].as_slice()),
                "embedded-io read through {size}"
            );
        }
        #[cfg(feature = "std")]
        {
            let mut reader = std::io::BufReader::with_capacity(size, bytes);
            assert_eq!(
                cbor_static::io::from_reader::<T, _>(&mut reader)
                    .ok()
                    .as_ref(),
                Some(value),
                "std read through {size}"
            );
            assert!(
                std::io::BufRead::fill_buf(&mut reader).is_ok_and(<[u8]>::is_empty),
                "std read through {size}"
            );
        }
    }
    #[cfg(feature = "std")]
    {
        let mut out = Vec::new();
        assert_eq!(
            cbor_static::io::to_writer(value, &mut out).ok(),
            Some(bytes.len()),
            "std write"
        );
        assert_eq!(out, bytes, "std write");
    }
}

pub fn encode<T: Encode>(value: &T) -> Vec<u8> {
    use cbor_static::to_slice;

    let mut out = [0u8; 1024];
    let len = to_slice(value, &mut out).expect("encodes");
    out[..len].to_vec()
}

pub fn decode<'de, T: Decode<'de> + Copy>(bytes: &'de [u8]) -> Result<T, ErrorKind> {
    use cbor_static::decode_into;

    let mut slot = MaybeUninit::uninit();
    decode_into(bytes, &mut slot)
        .map(|value| *value)
        .map_err(|e| e.kind)
}

pub fn beyond_16_bits<T>(decoded: T) -> Result<T, ErrorKind> {
    if cfg!(cbor_static_usize16) {
        Err(ErrorKind::LimitExceeded)
    } else {
        Ok(decoded)
    }
}

pub fn decode_strict<'de, T: Decode<'de> + Copy>(bytes: &'de [u8]) -> Result<T, ErrorKind> {
    use cbor_static::decode_strict_into;

    let mut slot = MaybeUninit::uninit();
    decode_strict_into(bytes, &mut slot)
        .map(|value| *value)
        .map_err(|e| e.kind)
}

pub fn chunked_encode<T: Encode>(value: &T, chunk: usize) -> Vec<u8> {
    use cbor_static::{Encoder, Progress};

    let mut encoder = Encoder::new(value);
    let mut buffer = vec![0u8; chunk];
    let mut out = Vec::new();
    loop {
        match encoder.resume(&mut buffer).expect("encodes") {
            Progress::Done(n) => return [out, buffer[..n].to_vec()].concat(),
            Progress::NeedSpace(n) => out.extend_from_slice(&buffer[..n]),
        }
    }
}

pub fn chunked_decode<'de, T: Decode<'de> + Copy>(
    bytes: &'de [u8],
    chunk: usize,
) -> Result<T, ErrorKind> {
    let mut slot = MaybeUninit::uninit();
    fed(&mut Decoder::new(&mut slot), bytes, chunk)
}

pub fn chunked_decode_strict<'de, T: Decode<'de> + Copy>(
    bytes: &'de [u8],
    chunk: usize,
) -> Result<T, ErrorKind> {
    let mut slot = MaybeUninit::uninit();
    fed(&mut Decoder::new_strict(&mut slot), bytes, chunk)
}

fn fed<'de, T: Decode<'de> + Copy>(
    decoder: &mut Decoder<'de, '_, T>,
    bytes: &'de [u8],
    chunk: usize,
) -> Result<T, ErrorKind> {
    for piece in bytes.chunks(chunk) {
        if let Fed::Done(_) = decoder.feed(piece).map_err(|e| e.kind)? {
            break;
        }
    }
    decoder.finish().map(|value| *value).map_err(|e| e.kind)
}

/// The binary64 bits of an IEEE 754 binary16 pattern, from the format's definition: exact f64
/// arithmetic for numbers, and the payload moved into place for NaNs.
pub fn ieee_binary16(half: u16) -> u64 {
    let sign = if half >> 15 == 1 { -1.0 } else { 1.0 };
    let fraction = f64::from(half & 0x3ff);
    match (half >> 10 & 0x1f, half & 0x3ff) {
        (0x1f, 0) => (sign * f64::INFINITY).to_bits(),
        (0x1f, payload) => u64::from(half >> 15) << 63 | 0x7ff << 52 | u64::from(payload) << 42,
        (0, _) => (sign * fraction * power_of_two(-24)).to_bits(),
        (exponent, _) => {
            (sign * (1.0 + fraction / 1024.0) * power_of_two(i32::from(exponent) - 15)).to_bits()
        }
    }
}

/// 2^`exponent` from its binary64 exponent field. `powi` need not be exact, and Miri perturbs it.
fn power_of_two(exponent: i32) -> f64 {
    f64::from_bits(u64::try_from(exponent + 1023).expect("a normal exponent") << 52)
}

/// Every binary16 pattern, keyed by the binary64 bits of its value.
pub fn halves() -> std::collections::HashMap<u64, u16> {
    (0..=u16::MAX)
        .map(|half| (ieee_binary16(half), half))
        .collect()
}

/// The binary64 bits of the one float token `encoded` holds.
pub fn float_bits(encoded: &[u8]) -> u64 {
    match cbor_static::Tokens::new(encoded).next() {
        Some(Ok(cbor_static::Token::Float(value))) => value.to_bits(),
        other => panic!("{encoded:x?}: {other:?}"),
    }
}

/// The preferred encoding of a float token with the binary64 `bits`.
pub fn float_encoded(bits: u64) -> ([u8; 9], usize) {
    let mut out = [0u8; 9];
    let mut writer = cbor_static::TokenWriter::new(&mut out);
    writer
        .write(cbor_static::Token::Float(f64::from_bits(bits)))
        .expect("fits");
    let len = writer.written();
    (out, len)
}

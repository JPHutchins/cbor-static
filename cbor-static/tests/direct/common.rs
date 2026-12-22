//! Each path's outcome for one input or one value, and the comparisons every direct-path test
//! makes of them.

use core::fmt::Debug;
use core::mem::MaybeUninit;

use cbor_static::{Decode, Encode, Error, ErrorKind};

pub type Outcome<T> = Result<T, (ErrorKind, u16, u32)>;

pub fn parts(error: Error) -> (ErrorKind, u16, u32) {
    (error.kind, error.field, error.offset)
}

pub fn engine_encode<T: Encode>(value: &T, out: &mut [u8]) -> Outcome<usize> {
    use cbor_static::{Encoder, Progress};

    match Encoder::new(value).resume(out).map_err(parts)? {
        Progress::Done(written) => Ok(written),
        Progress::NeedSpace(written) => Err((
            ErrorKind::BufferTooSmall,
            0,
            u32::try_from(written).unwrap_or(u32::MAX),
        )),
    }
}

pub fn engine_encoded<T: Encode>(value: &T) -> Vec<u8> {
    let mut out = [0; 512];
    let len = engine_encode(value, &mut out).unwrap_or(0);
    out[..len].to_vec()
}

/// How `bytes` decodes, and then encodes into every output length, on each path; `None` when they
/// agree.
pub fn differs<'de, T: Decode<'de> + Encode + Debug>(bytes: &'de [u8]) -> Option<String> {
    let mut slot = MaybeUninit::<T>::uninit();
    let engine = cbor_static::decode_into(bytes, &mut slot)
        .map(|value| format!("{value:?}"))
        .map_err(parts);
    let direct = cbor_static::from_slice::<T>(bytes);
    let direct_text = direct
        .as_ref()
        .map(|value| format!("{value:?}"))
        .map_err(|e| parts(*e));
    if engine != direct_text {
        return Some(format!(
            "{bytes:02x?}: engine {engine:?}, direct {direct_text:?}"
        ));
    }
    let value = direct.ok()?;
    (0..=engine_encoded(&value).len() + 1).find_map(|len| {
        let (mut engine_out, mut direct_out) = (vec![0xaa; len], vec![0xaa; len]);
        let engine = engine_encode(&value, &mut engine_out);
        let direct = cbor_static::to_slice(&value, &mut direct_out).map_err(parts);
        (engine != direct || engine_out != direct_out).then(|| {
            format!("{value:?} into {len}: engine {engine:?} {engine_out:02x?}, direct {direct:?} {direct_out:02x?}")
        })
    })
}

/// The corpus around `values`' encodings agrees on both paths, and the type is on the direct path.
pub fn agrees<T>(values: &[T])
where
    T: for<'de> Decode<'de> + Encode + Debug,
{
    const { assert!(<T as Decode<'_>>::DIRECT_DECODE && <T as Encode>::DIRECT_ENCODE) };
    let inputs = super::corpus::inputs(&values.iter().map(engine_encoded).collect::<Vec<_>>());
    let differing: Vec<String> = inputs
        .iter()
        .filter_map(|input| differs::<T>(input))
        .collect();
    assert!(
        differing.is_empty(),
        "{} of {} inputs differ:\n{}",
        differing.len(),
        inputs.len(),
        differing[..differing.len().min(8)].join("\n")
    );
}

/// `agrees` for a type that borrows from its input.
pub fn agrees_borrowed<T>(values: &[T])
where
    T: Encode + Debug + for<'de> Borrowed<'de>,
{
    const { assert!(<T as Encode>::DIRECT_ENCODE) };
    let inputs = super::corpus::inputs(&values.iter().map(engine_encoded).collect::<Vec<_>>());
    let differing: Vec<String> = inputs
        .iter()
        .filter_map(|input| T::differs(input))
        .collect();
    assert!(
        differing.is_empty(),
        "{} of {} inputs differ:\n{}",
        differing.len(),
        inputs.len(),
        differing[..differing.len().min(8)].join("\n")
    );
}

/// A type with a lifetime, decoded as the same type borrowing from each input.
pub trait Borrowed<'de> {
    fn differs(bytes: &'de [u8]) -> Option<String>;
}

macro_rules! borrowed {
    ($($ty:ident),+) => {$(
        impl<'de> Borrowed<'de> for $ty<'_> {
            fn differs(bytes: &'de [u8]) -> Option<String> {
                const { assert!(<$ty<'de> as Decode<'de>>::DIRECT_DECODE) };
                differs::<$ty<'de>>(bytes)
            }
        }
    )+};
}

/// `bytes` decodes to `expected` on both paths.
pub fn pinned<'de, T: Decode<'de> + Debug>(bytes: &'de [u8], expected: (ErrorKind, u16, u32)) {
    let mut slot = MaybeUninit::<T>::uninit();
    assert_eq!(
        cbor_static::decode_into(bytes, &mut slot)
            .map(|_| ())
            .map_err(parts),
        Err(expected)
    );
    assert_eq!(
        cbor_static::from_slice::<T>(bytes)
            .map(|_| ())
            .map_err(parts),
        Err(expected)
    );
}

/// `value` encodes into `len` bytes as `expected` on both paths, with the same bytes written.
pub fn pinned_encode<T: Encode>(value: &T, len: usize, expected: (Outcome<usize>, &[u8])) {
    let (mut engine, mut direct) = (vec![0xaa; len], vec![0xaa; len]);
    assert_eq!(
        (engine_encode(value, &mut engine), engine.as_slice()),
        expected
    );
    assert_eq!(
        (
            cbor_static::to_slice(value, &mut direct).map_err(parts),
            direct.as_slice()
        ),
        expected
    );
}

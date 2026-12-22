//! `from_slice`/`to_slice` on a type they read and write through code generated for it, against
//! the streaming engine on the same type: the same value or error from any input, and the same
//! bytes or error into an output of a length the input picks.

use cbor_static::{Decode, Encode};

use crate::Refused;

/// Checks `$input` as each type, by [`differential`]; a type that borrows is written with `'_`.
#[macro_export]
macro_rules! direct {
    ($input:expr, [$($ty:ty),* $(,)?]) => {{
        let input: &[u8] = $input;
        $(
            const {
                assert!(
                    <$ty as cbor_static::Decode<'_>>::DIRECT_DECODE
                        && <$ty as cbor_static::Encode>::DIRECT_ENCODE
                )
            };
            $crate::direct::differential::<$ty>(input, core::any::type_name::<$ty>());
        )*
    }};
}

/// Decoding `input` as `T` gives the same value or error both ways, what decodes is not malformed,
/// and the value written into an output of a length `input` picks, up to one past its own, gives
/// the same bytes or error.
///
/// # Panics
///
/// When they differ.
pub fn differential<'de, T: Decode<'de> + Encode>(input: &'de [u8], name: &str) {
    use crate::{malformed, split_point, written};
    use core::mem::MaybeUninit;

    let mut slot = MaybeUninit::<T>::uninit();
    let engine = cbor_static::decode_into(input, &mut slot)
        .map(|value| written(&*value))
        .map_err(Refused::from);
    let direct = cbor_static::from_slice::<T>(input);
    assert_eq!(
        direct
            .as_ref()
            .map(written)
            .map_err(|error| Refused::from(*error)),
        engine,
        "{name} decodes {input:02x?} otherwise than the engine"
    );
    if let Ok(value) = direct {
        assert!(
            !malformed(input),
            "{name} decodes {input:02x?}, which is not well-formed"
        );
        let len = split_point(input) % (written(&value).len() + 2);
        let (mut engine_out, mut direct_out) = (vec![0xaa; len], vec![0xaa; len]);
        assert_eq!(
            (
                cbor_static::to_slice(&value, &mut direct_out).map_err(Refused::from),
                &direct_out
            ),
            (engine_encode(&value, &mut engine_out), &engine_out),
            "{name} decoded from {input:02x?} writes into {len} bytes otherwise than the engine"
        );
    }
}

fn engine_encode<T: Encode>(value: &T, out: &mut [u8]) -> Result<usize, Refused> {
    use cbor_static::{Encoder, ErrorKind, Progress};

    match Encoder::new(value).resume(out).map_err(Refused::from)? {
        Progress::Done(used) => Ok(used),
        Progress::NeedSpace(used) => Err(Refused::at(ErrorKind::BufferTooSmall, used)),
    }
}

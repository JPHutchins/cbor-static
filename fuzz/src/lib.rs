//! What every fuzz target asserts of the bytes libFuzzer hands it: each target names its types,
//! and these checks hold for any input.

pub mod direct;
pub mod oracle;
pub mod serde_layer;
pub mod tokens;

#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../../cbor-static-conformance/tests/common/differential/mod.rs"]
mod oracles;

use cbor_static::{Decode, Encode, Error, ErrorKind, SequenceDecode, SequenceEncode};

/// A decode error, comparable whichever way it was reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused {
    pub kind: ErrorKind,
    pub field: u16,
    pub offset: u32,
}

impl From<Error> for Refused {
    fn from(error: Error) -> Self {
        Self {
            kind: error.kind,
            field: error.field,
            offset: error.offset,
        }
    }
}
/// Checks `$input` as each type, by [`typed`]; a type that borrows is written with `'_`, and one
/// marked `#[counted]` may refuse its own indefinite-length form (see [`indefinite_form`]).
#[macro_export]
macro_rules! typed {
    ($input:expr, [$($(#[$counted:ident])? $ty:ty),* $(,)?]) => {{
        let input: &[u8] = $input;
        $(
            $crate::typed(
                input,
                core::any::type_name::<$ty>(),
                <$ty as cbor_static::Decode<'_>>::CONTIGUOUS,
                $crate::indefinite_form!($($counted)?),
                |bytes| $crate::whole::<$ty>(bytes),
                |bytes| $crate::whole_indefinite::<$ty>(bytes),
                |bytes, at| $crate::two_chunks::<$ty>(bytes, at),
            );
        )*
    }};
}

/// What a type's decoder makes of its own indefinite-length form: [`IndefiniteForm::Refused`] for
/// an entry marked `#[counted]`, whose array count says which optional elements are present, so it
/// refuses indefinite-length input (#123).
#[macro_export]
macro_rules! indefinite_form {
    () => {
        $crate::IndefiniteForm::FixPoint
    };
    (counted) => {
        $crate::IndefiniteForm::Refused
    };
}

/// Whether a type's indefinite-length form must decode and write itself again, or may be refused
/// as `Unsupported`.
#[derive(Clone, Copy)]
pub enum IndefiniteForm {
    FixPoint,
    Refused,
}

/// Checks `$input` as each `#[cbor(sequence)]` struct, by [`sequence`].
#[macro_export]
macro_rules! derived_sequences {
    ($input:expr, [$($ty:ty),* $(,)?]) => {{
        let input: &[u8] = $input;
        $(
            $crate::sequence(input, core::any::type_name::<$ty>(), |bytes| {
                $crate::whole_derived_sequence::<$ty>(bytes)
            });
        )*
    }};
}

/// Checks `$input` as the EDHOC transcript input of each plaintext type, by [`sequence`].
#[macro_export]
macro_rules! transcripts {
    ($input:expr, [$($ty:ty),* $(,)?]) => {{
        let input: &[u8] = $input;
        $(
            $crate::sequence(
                input,
                core::any::type_name::<cbor_static_conformance::edhoc::TranscriptInput<$ty>>(),
                |bytes| $crate::whole_transcript::<$ty>(bytes),
            );
        )*
    }};
}

/// Decoding `input` as the type `name` never panics; what decodes is not malformed, and writes
/// bytes that decode and write the same bytes again, in the definite and the indefinite-length
/// form alike (raw contents nested past the indefinite form's room aside); and fed in two chunks
/// it decodes as at once, value or error alike.
/// A type that needs contiguous input may refuse the split as `NeedContiguous`.
///
/// # Panics
///
/// When one of those fails.
pub fn typed(
    input: &[u8],
    name: &str,
    contiguous: bool,
    form: IndefiniteForm,
    whole: impl Fn(&[u8]) -> Result<Vec<u8>, Refused>,
    indefinite: impl Fn(&[u8]) -> Result<Vec<u8>, Refused>,
    two_chunks: impl Fn(&[u8], usize) -> Result<Vec<u8>, Refused>,
) {
    let once = whole(input);
    if let Ok(written) = &once {
        assert!(
            !malformed(input),
            "{name} decodes {input:02x?}, which is not well-formed"
        );
        assert_eq!(
            whole(written).as_ref(),
            Ok(written),
            "{name} rewrites its own bytes {written:02x?}, decoded from {input:02x?}"
        );
        match indefinite(input) {
            Ok(reformed) => match (indefinite(&reformed), form) {
                (Err(refused), IndefiniteForm::Refused)
                    if refused.kind == ErrorKind::Unsupported => {}
                (again, _) => assert_eq!(
                    again.as_ref(),
                    Ok(&reformed),
                    "{name} rewrites its own indefinite-length bytes {reformed:02x?}, decoded from {input:02x?}"
                ),
            },
            Err(refused) => assert_eq!(
                refused.kind,
                ErrorKind::LimitExceeded,
                "{name} writes no indefinite-length form of {input:02x?}"
            ),
        }
    }
    let at = split_point(input);
    match two_chunks(input, at) {
        Err(error) if contiguous && error.kind == ErrorKind::NeedContiguous => {}
        chunked => assert_eq!(
            chunked, once,
            "{name} decodes {input:02x?} split at {at} otherwise than at once"
        ),
    }
}

/// [`typed`]'s fix-point for an EDHOC CBOR sequence, which decodes only whole, and what decodes is
/// not malformed.
///
/// # Panics
///
/// When a sequence that is malformed decodes, or the bytes a decoded sequence writes do not
/// decode and write the same bytes again.
pub fn sequence(input: &[u8], name: &str, whole: impl Fn(&[u8]) -> Result<Vec<u8>, Error>) {
    if let Ok(written) = whole(input) {
        assert!(
            !malformed(input),
            "{name} decodes {input:02x?}, which is not well-formed"
        );
        assert_eq!(
            whole(&written),
            Ok(written.clone()),
            "{name} rewrites its own bytes {written:02x?}, decoded from {input:02x?}"
        );
    }
}

/// Whether [`cbor_static::Tokens`] finds that `input` is not well-formed, or that it ends inside an
/// item. Its other refusals, such as nesting past its own limits, say nothing of whether a decoder
/// may accept the bytes.
#[must_use]
pub fn malformed(input: &[u8]) -> bool {
    use cbor_static::Tokens;

    Tokens::new(input)
        .find_map(Result::err)
        .is_some_and(|error| {
            matches!(
                error.kind,
                ErrorKind::NotWellFormed | ErrorKind::UnexpectedEnd
            )
        })
}

/// `input` decoded at once as `T`, written again.
///
/// # Errors
///
/// The decode error.
pub fn whole<'de, T: Decode<'de> + Encode>(input: &'de [u8]) -> Result<Vec<u8>, Refused> {
    cbor_static::from_slice::<T>(input)
        .map(|value| written(&value))
        .map_err(Refused::from)
}

/// `input` decoded at once as `T`, written again indefinite-length.
///
/// # Errors
///
/// The decode error, or the indefinite-length encoder's.
pub fn whole_indefinite<'de, T: Decode<'de> + Encode>(
    input: &'de [u8],
) -> Result<Vec<u8>, Refused> {
    let value = cbor_static::from_slice::<T>(input)?;
    let mut out = vec![0u8; 2 * written(&value).len()];
    let len = cbor_static::to_slice_indefinite(&value, &mut out)?;
    out.truncate(len);
    Ok(out)
}

/// `input` fed to a [`Decoder`] as `input[..at]` then `input[at..]`, written again; the errors
/// for trailing or missing input are `from_slice`'s.
///
/// # Errors
///
/// The decode error.
pub fn two_chunks<'de, T: Decode<'de> + Encode>(
    input: &'de [u8],
    at: usize,
) -> Result<Vec<u8>, Refused> {
    use cbor_static::{Decoder, Fed};
    use core::mem::MaybeUninit;

    let (head, tail) = input.split_at(at);
    let mut slot = MaybeUninit::uninit();
    let mut decoder = Decoder::<T>::new(&mut slot);
    let used = match decoder.feed(head)? {
        Fed::Done(used) => Some(used),
        Fed::NeedInput if tail.is_empty() => None,
        Fed::NeedInput => match decoder.feed(tail)? {
            Fed::Done(used) => Some(at + used),
            Fed::NeedInput => None,
        },
    };
    match used {
        Some(used) if used == input.len() => decoder
            .finish()
            .map(|value| written(&*value))
            .map_err(Refused::from),
        Some(used) => Err(Refused::at(ErrorKind::TrailingInput, used)),
        None => Err(Refused::at(ErrorKind::UnexpectedEnd, input.len())),
    }
}

/// `input` decoded as the EDHOC transcript input of the plaintext `P`, written again.
///
/// # Errors
///
/// The decode error.
///
/// # Panics
///
/// When a decoded transcript input cannot be written.
pub fn whole_transcript<'de, P: SequenceDecode<'de> + SequenceEncode>(
    input: &'de [u8],
) -> Result<Vec<u8>, Error> {
    cbor_static_conformance::edhoc::TranscriptInput::<P>::from_sequence(input).map(|value| {
        grown(|out| value.to_sequence(out)).expect("a decoded transcript input writes itself")
    })
}

/// `input` decoded as the `#[cbor(sequence)]` struct `T`, written again.
///
/// # Errors
///
/// The decode error.
///
/// # Panics
///
/// When a decoded sequence cannot be written.
pub fn whole_derived_sequence<'de, T: SequenceDecode<'de> + SequenceEncode>(
    input: &'de [u8],
) -> Result<Vec<u8>, Error> {
    cbor_static::from_sequence::<T>(input).map(|value| {
        grown(|out| cbor_static::to_sequence(&value, out))
            .expect("a decoded sequence writes itself")
    })
}

/// The bytes `value` writes.
///
/// # Panics
///
/// When a decoded value cannot be written.
pub fn written<T: Encode>(value: &T) -> Vec<u8> {
    cbor_static::to_vec(value).expect("a decoded value writes itself")
}

/// What `write` writes, into a buffer grown until it fits.
///
/// # Errors
///
/// Any error but [`ErrorKind::BufferTooSmall`].
///
/// # Panics
///
/// When no buffer up to `usize::MAX` bytes fits.
pub fn grown(write: impl Fn(&mut [u8]) -> Result<usize, Error>) -> Result<Vec<u8>, Error> {
    core::iter::successors(Some(256_usize), |len| len.checked_mul(2))
        .map(|len| {
            let mut out = vec![0; len];
            write(&mut out).map(|used| {
                out.truncate(used);
                out
            })
        })
        .find(|written| !matches!(written, Err(error) if error.kind == ErrorKind::BufferTooSmall))
        .expect("some buffer fits")
}

/// Where to split `input` in two: anywhere from before its first byte to after its last, as its
/// bytes decide, so the fuzzer reaches every split.
#[must_use]
pub fn split_point(input: &[u8]) -> usize {
    input
        .iter()
        .fold(0_usize, |hash, &byte| {
            hash.wrapping_mul(31).wrapping_add(usize::from(byte))
        })
        .checked_rem(input.len() + 1)
        .unwrap_or_default()
}

impl Refused {
    fn at(kind: ErrorKind, offset: usize) -> Self {
        Self {
            kind,
            field: 0,
            offset: u32::try_from(offset).unwrap_or(u32::MAX),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Refused, malformed, split_point, two_chunks, whole};
    use cbor_static::ErrorKind;

    #[test]
    fn a_break_where_an_item_goes_is_malformed() {
        assert!(malformed(b"\x81\xff"));
        assert!(malformed(b"\x01\xff"));
        assert!(!malformed(b"\x82\x01\x9f\xff"));
    }

    /// One test per input, each of which ends inside an item.
    macro_rules! cut_short {
        ($($name:ident: $input:expr;)*) => {
            $(
                #[test]
                fn $name() {
                    assert!(malformed($input));
                }
            )*
        };
    }

    cut_short! {
        input_that_ends_inside_an_array_is_malformed: b"\x82\x01";
        input_that_ends_before_a_break_is_malformed: b"\x9f\x01";
        input_that_ends_inside_a_head_is_malformed: b"\x19\x01";
        input_that_ends_inside_a_string_is_malformed: b"\x43\x01\x02";
        input_that_ends_inside_its_second_item_is_malformed: b"\x01\x82\x01";
    }

    #[test]
    fn what_the_walker_refuses_for_its_own_limits_is_not_malformed() {
        assert!(!malformed(&[[0x9f; 65], [0xff; 65]].concat()));
    }

    #[test]
    fn text_that_is_not_utf8_is_not_malformed() {
        assert!(!malformed(b"\x62\xc3\x28"));
    }

    /// A type whose decoder accepts what is malformed, as a build accepting a stray break would,
    /// fails the check on its first such input.
    #[test]
    #[should_panic(expected = "decodes [81, ff], which is not well-formed")]
    fn a_decoder_that_accepts_a_stray_break_fails_the_typed_check() {
        use super::{IndefiniteForm, typed};

        typed(
            b"\x81\xff",
            "Lax",
            false,
            IndefiniteForm::FixPoint,
            |_| Ok(vec![0x80]),
            |_| Ok(vec![0x9f, 0xff]),
            |_, _| Ok(vec![0x80]),
        );
    }

    #[test]
    #[should_panic(expected = "decodes [82, 01], which is not well-formed")]
    fn a_decoder_that_accepts_input_cut_short_fails_the_typed_check() {
        use super::{IndefiniteForm, typed};

        typed(
            b"\x82\x01",
            "Lax",
            false,
            IndefiniteForm::FixPoint,
            |_| Ok(vec![0x81, 0x01]),
            |_| Ok(vec![0x9f, 0x01, 0xff]),
            |_, _| Ok(vec![0x81, 0x01]),
        );
    }

    #[test]
    #[should_panic(expected = "decodes [01, ff], which is not well-formed")]
    fn a_sequence_decoder_that_accepts_a_stray_break_fails_the_sequence_check() {
        use super::sequence;

        sequence(b"\x01\xff", "Lax", |_| Ok(vec![0x01]));
    }

    #[test]
    fn empty_input_splits_before_nothing() {
        assert_eq!(split_point(b""), 0);
    }

    #[test]
    fn the_split_point_is_within_the_input() {
        assert!((0..=64).all(|len| split_point(&vec![0xab; len]) <= len));
    }

    /// One test per decode: it gives `$expected`.
    macro_rules! decodes {
        ($($name:ident: $decoded:expr, $expected:expr;)*) => {
            $(
                #[test]
                fn $name() {
                    assert_eq!($decoded, $expected);
                }
            )*
        };
    }

    decodes! {
        two_chunks_of_an_item_cut_short_end_unexpectedly: two_chunks::<[u8; 2]>(b"\x82\x01", 1), Err(Refused::at(ErrorKind::UnexpectedEnd, 2));
        two_chunks_past_the_item_trail: two_chunks::<u8>(b"\x01\x02", 1), Err(Refused::at(ErrorKind::TrailingInput, 1));
        an_item_split_before_its_head_decodes_whole: two_chunks::<[u8; 2]>(b"\x82\x01\x02", 0), whole::<[u8; 2]>(b"\x82\x01\x02");
        an_item_split_after_its_head_decodes_whole: two_chunks::<[u8; 2]>(b"\x82\x01\x02", 1), whole::<[u8; 2]>(b"\x82\x01\x02");
        an_item_split_between_elements_decodes_whole: two_chunks::<[u8; 2]>(b"\x82\x01\x02", 2), whole::<[u8; 2]>(b"\x82\x01\x02");
        an_item_split_after_its_end_decodes_whole: two_chunks::<[u8; 2]>(b"\x82\x01\x02", 3), whole::<[u8; 2]>(b"\x82\x01\x02");
        an_item_with_more_after_it_trails: whole::<u8>(b"\x01\x02"), Err(Refused::at(ErrorKind::TrailingInput, 1));
        an_item_cut_short_ends_unexpectedly: whole::<[u8; 2]>(b"\x82\x01"), Err(Refused::at(ErrorKind::UnexpectedEnd, 2));
    }
}

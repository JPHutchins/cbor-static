//! `cbor_static::serde` against the native layer, on types that derive both.

use cbor_static::{Decode, Encode, ErrorKind};
use serde::{Deserialize, Serialize};

use crate::Refused;

/// Checks `$input` as each type deriving both layers, by [`agree`].
#[macro_export]
macro_rules! layers {
    ($input:expr, [$($ty:ty),* $(,)?]) => {{
        let input: &[u8] = $input;
        $(
            $crate::serde_layer::agree(
                input,
                core::any::type_name::<$ty>(),
                |bytes| $crate::whole::<$ty>(bytes),
                |bytes| $crate::serde_layer::whole::<$ty>(bytes),
            );
        )*
    }};
}

/// Decodes `$input` through the serde layer as each type, which must not panic: for serde's
/// buffered forms, whose decoding follows serde's rules rather than the native layer's.
#[macro_export]
macro_rules! deserializes {
    ($input:expr, [$($ty:ty),* $(,)?]) => {{
        let input: &[u8] = $input;
        $(
            drop(cbor_static::serde::from_slice::<$ty>(input));
        )*
    }};
}

/// Both layers accept `input` as the type `name` or both refuse it for the same kind of error,
/// and what they accept both encoders write as the same bytes. serde's buffered forms are left
/// out, which the generated types do not use (their decoding follows serde's rules); so is the
/// kind of a refusal cbor-static's `serde_divergences` tests pin, by [`refused_apart`]: both
/// layers must still refuse it.
///
/// # Panics
///
/// When the layers disagree.
pub fn agree(
    input: &[u8],
    name: &str,
    native: impl Fn(&[u8]) -> Result<Vec<u8>, Refused>,
    serde: impl Fn(&[u8]) -> Result<[Vec<u8>; 2], Refused>,
) {
    match (native(input), serde(input)) {
        (Ok(native), Ok(serde)) => assert_eq!(
            [&native, &native],
            serde.each_ref(),
            "{name}: the native layer writes what it decodes from {input:02x?} as {native:02x?}, \
             and the native and serde encoders write what the serde layer decodes as {serde:02x?}"
        ),
        (Err(native), Err(serde)) if refused_apart(input, native, serde) => {}
        (Err(native), Err(serde)) => assert_eq!(
            native.kind, serde.kind,
            "{name}: the native layer refuses {input:02x?} as {native:?}, the serde layer as {serde:?}"
        ),
        (native, serde) => panic!(
            "{name}: the native layer decodes {input:02x?} as {native:02x?}, the serde layer as {serde:02x?}"
        ),
    }
}

/// Whether the layers refuse `input` apart as one of cbor-static's `serde_divergences` pins
/// does, where serde's Deserializer is not told what the native leaf knows.
#[must_use]
pub fn refused_apart(input: &[u8], native: Refused, serde: Refused) -> bool {
    assembled_borrowed_string(native, serde)
        || tokens_pending_overflow(input, native, serde)
        || fixed_array_count(input, native, serde)
}

/// `a_valid_indefinite_text_into_a_borrowed_str` and its rows: the native borrowed leaf refuses an
/// indefinite string at its head; with `alloc` the serde layer assembles it first, as
/// `deserialize_str` cannot tell whether the visitor borrows.
fn assembled_borrowed_string(native: Refused, serde: Refused) -> bool {
    native.kind == ErrorKind::IndefiniteString && serde.offset >= native.offset
}

/// `a_map_counted_past_2_63_into_a_struct`, `an_array_counted_2_64_minus_2_into_a_vec` and their
/// rows: the serde layer's tokens add a container's items (twice a map's count) to the items still
/// owed, in a `u64`, so a reader that takes the container refuses at a head counting at least
/// 2^63, where native refuses later or otherwise.
fn tokens_pending_overflow(input: &[u8], native: Refused, serde: Refused) -> bool {
    serde.kind == ErrorKind::LimitExceeded
        && native.offset >= serde.offset
        && usize::try_from(serde.offset)
            .ok()
            .and_then(|end| input.get(end.checked_sub(9)?..end))
            .and_then(|head| head.split_first())
            .is_some_and(|(&initial, count)| {
                matches!(initial, 0x9b | 0xbb)
                    && <[u8; 8]>::try_from(count)
                        .is_ok_and(|count| u64::from_be_bytes(count) >= 1 << 63)
            })
}

/// `a_long_array_into_a_fixed_array` and its rows: a native `[T; N]` checks an array's count at
/// its head, where the serde layer, which gives arrays and tuples the same `deserialize_tuple`,
/// checks it after the elements.
fn fixed_array_count(input: &[u8], native: Refused, serde: Refused) -> bool {
    native.kind == ErrorKind::TypeMismatch
        && matches!(
            serde.kind,
            ErrorKind::TypeMismatch | ErrorKind::MissingField | ErrorKind::UnexpectedEnd
        )
        && serde.offset >= native.offset
        && usize::try_from(native.offset).is_ok_and(|at| array_ends(input).contains(&at))
}

/// The offsets that end an array's head or an indefinite array's break, as far as `Tokens` reads
/// `input`.
fn array_ends(input: &[u8]) -> Vec<usize> {
    use cbor_static::{Token, Tokens};

    Tokens::new(input)
        .map_while(Result::ok)
        .scan((0, Vec::new()), |(at, indefinite), token| {
            *at += input.get(*at).map_or(0, |&initial| head_len(initial))
                + match token {
                    Token::Bytes(bytes) => bytes.len(),
                    Token::Text(text) => text.len(),
                    _ => 0,
                };
            let ends = match token {
                Token::Array(len) => {
                    if len.is_none() {
                        indefinite.push(true);
                    }
                    true
                }
                Token::Map(None) | Token::BytesIndefinite | Token::TextIndefinite => {
                    indefinite.push(false);
                    false
                }
                Token::Break => indefinite.pop() == Some(true),
                _ => false,
            };
            Some(ends.then_some(*at))
        })
        .flatten()
        .collect()
}

/// The length of the head whose first byte is `initial`.
fn head_len(initial: u8) -> usize {
    match initial & 0x1f {
        24 => 2,
        25 => 3,
        26 => 5,
        27 => 9,
        _ => 1,
    }
}

/// `input` decoded at once through the serde layer as `T`, written by the native encoder and by
/// the serde layer's.
///
/// # Errors
///
/// The decode error.
///
/// # Panics
///
/// When an encoder cannot write the decoded value.
pub fn whole<'de, T: Decode<'de> + Encode + Deserialize<'de> + Serialize>(
    input: &'de [u8],
) -> Result<[Vec<u8>; 2], Refused> {
    cbor_static::serde::from_slice::<T>(input)
        .map(|value| {
            [
                crate::written(&value),
                crate::grown(|out| cbor_static::serde::to_slice(&value, out))
                    .expect("the serde layer writes what it decodes"),
            ]
        })
        .map_err(Refused::from)
}

#[cfg(test)]
mod tests {
    use super::{array_ends, refused_apart};
    use crate::Refused;
    use cbor_static::ErrorKind;

    fn refused(kind: ErrorKind, offset: u32) -> Refused {
        Refused {
            kind,
            field: 0,
            offset,
        }
    }

    /// One test per input: [`array_ends`] finds exactly `$ends`.
    macro_rules! array_ends_at {
        ($($name:ident: $input:expr, $ends:expr;)*) => {
            $(
                #[test]
                fn $name() {
                    assert_eq!(array_ends($input), $ends);
                }
            )*
        };
    }

    array_ends_at! {
        a_definite_head_and_an_indefinite_head_and_break_end_arrays: b"\x82\x01\x9f\x02\xff", [1, 3, 5];
        a_two_byte_array_head_ends_past_its_argument: b"\x98\x01\x65hello", [2];
        an_indefinite_arrays_break_ends_it_inside_a_map: b"\xbf\x61a\x9f\xff\xff", [4, 5];
        an_indefinite_byte_strings_break_ends_no_array: b"\x5f\x41a\xff", [0_usize; 0];
    }

    /// One test per refusal pair: [`refused_apart`] says `$apart`.
    macro_rules! apart {
        ($($name:ident: $input:expr, $native:expr, $serde:expr, $apart:literal;)*) => {
            $(
                #[test]
                fn $name() {
                    assert_eq!(refused_apart($input, $native, $serde), $apart);
                }
            )*
        };
    }

    const HUGE_MAP: &[u8] = b"\xbb\xfa\x67\x17\x18\x03\x2d\x72\x63";

    apart! {
        a_map_counted_past_2_63_running_out: HUGE_MAP, refused(ErrorKind::UnexpectedEnd, 9), refused(ErrorKind::LimitExceeded, 9), true;
        a_map_counted_past_2_63_with_an_invalid_key: b"\xbb\xfa\x67\x17\x18\x03\x2d\x72\x63\x61\xff", refused(ErrorKind::InvalidUtf8, 11), refused(ErrorKind::LimitExceeded, 9), true;
        a_map_counted_below_2_63_is_not_apart: b"\xbb\x7f\xff\xff\xff\xff\xff\xff\xff", refused(ErrorKind::UnexpectedEnd, 9), refused(ErrorKind::LimitExceeded, 9), false;
        native_refusing_before_a_huge_maps_end_is_not_apart: HUGE_MAP, refused(ErrorKind::TypeMismatch, 1), refused(ErrorKind::LimitExceeded, 9), false;
        native_refusing_first_at_a_huge_maps_head_is_not_apart: HUGE_MAP, refused(ErrorKind::LimitExceeded, 9), refused(ErrorKind::UnexpectedEnd, 9), false;
        an_array_counted_2_64_minus_2_into_a_vec: b"\xa2\x61x\x9b\xff\xff\xff\xff\xff\xff\xff\xfe", refused(ErrorKind::UnexpectedEnd, 12), refused(ErrorKind::LimitExceeded, 12), true;
        a_huge_key_array_is_not_apart: b"\xa1\x9b\xff\xff\xff\xff\xff\xff\xff\xff\xff", refused(ErrorKind::LimitExceeded, 10), refused(ErrorKind::NotWellFormed, 11), false;
        a_limit_not_at_a_huge_head_is_not_apart: b"\x82\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00", refused(ErrorKind::LimitExceeded, 10), refused(ErrorKind::NotWellFormed, 11), false;
        a_long_array_into_a_fixed_array: b"\x83\x01\x02\x03", refused(ErrorKind::TypeMismatch, 1), refused(ErrorKind::TypeMismatch, 3), true;
        native_refusing_inside_an_array_is_not_apart: b"\x83\x01\x02\x03", refused(ErrorKind::TypeMismatch, 2), refused(ErrorKind::TypeMismatch, 3), false;
        serde_refusing_before_the_array_head_is_not_apart: b"\x83\x01\x02\x03", refused(ErrorKind::TypeMismatch, 1), refused(ErrorKind::UnexpectedEnd, 0), false;
        serde_refusing_an_array_otherwise_is_not_apart: b"\x82\x62\xc3\x28", refused(ErrorKind::TypeMismatch, 1), refused(ErrorKind::InvalidUtf8, 4), false;
        an_indefinite_string_into_a_borrowed_one: b"\x7f\xff", refused(ErrorKind::IndefiniteString, 1), refused(ErrorKind::TypeMismatch, 2), true;
        serde_refusing_before_an_indefinite_strings_head_is_not_apart: b"\x7f\xff", refused(ErrorKind::IndefiniteString, 1), refused(ErrorKind::UnexpectedEnd, 0), false;
        a_string_cut_short_is_not_apart: b"\x41", refused(ErrorKind::TypeMismatch, 1), refused(ErrorKind::UnexpectedEnd, 1), false;
    }

    fn bytes(hex: &str) -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).expect("hex"))
            .collect()
    }

    /// One test per input a serde fuzz run failed on: the layers agree on it as every fixture type.
    macro_rules! layers_agree_on {
        ($($name:ident: $hex:literal;)*) => {
            $(
                #[test]
                fn $name() {
                    let input = bytes($hex);
                    fuzz_fixtures::each_flat!(crate::layers, &input);
                    fuzz_fixtures::each_rich!(crate::layers, &input);
                }
            )*
        };
    }

    layers_agree_on! {
        the_input_a_local_run_found_before_the_nightlies: "a663657272a16143a26178176179f5bfbfbfbfbfbfbfbfbf80808080fb060000000f0000009f67000480808080a663657272a161421a86ffffff636d7475d4d4d4d4d4d4d4d4";
        a_huge_array_into_a_text_field_from_a_local_run: "a666737461477573a1611942ffff6776657273697e6e18ff68626f6f7461626c659bffffffffffffffffffefa5627473617e41010000000001000000000017630000473bda3984dec51c";
        a_huge_array_into_a_u32_field_from_a_local_run: "a46269649bffffffffffffffff6143a2617819ffff6179f564736c6f74181869636f6e6669726d656438ff63736571a36572739090915e9effffe1667141614f534f47dbdbdbd5dbdbdbdbdbdbdbdbdbdbdb7065726d616e676e74dbdbdbdbdbdb796167a09c71647859417847f85776ffffffffffffffffffffffffffffffffffff686a773f494f75646e616d65f4";
        the_nightly_input_of_2026_11_25: "a5627473614100566f287461bfbfbfbfbfbfbfbf287461bfbfbfbfbfbfbfbf3abfbfbfbfbfbfbfbfbfbfbfbfbfa369626c20607665010063736ea161000000007567603abfbfbfbfbfbfbfbfbfbfbfbfbfa369626c20607665010063736ea16100000000756760766375204242176775";
        the_nightly_input_of_2026_11_26: "a562747320a16143bfbfbfbfbfbfbfbf4823bfbfbfbfbfbfbfbfbfffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffbfbfbfbfbfbfbf926178006111f56275669898989898009fee02627566989898989898989898989898989898989898989f98989898ffff";
        the_nightly_input_of_2026_11_27: "a663736571182068626f6f7461626c656063727263a16142176775706772616465a465636f756e741b00000001000000006365727219fff76673505050505050171717301717171700000000736571bfbfbfbfbfbfbfbfbfbf00636fffbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfb7bfbfbfbfbfbf61666968a663736571181868626f6f7461626c65646372736ea1613b626c616f42176775706772616465a465636f756e001b74000001000000006365727219ffff667374616f61740042667374617419217573a365636fffff756e741aff5a7674757318ff6576616c7565a56576616c756518ff6362755b6658183a86e8ef7cc0811692157b6a2d0b36b302b9419fd7d752c1636c656e176372736e776f5880574a4b6e4a6941646c474f4b52504c7665654148646e616d65f565696d616765781e536f774d7064556b4170437255790000000000005a6b626964a1614219ffff";
        the_nightly_input_of_2026_11_28: "a66570656e64696e6771717171717171717171717171714d5a5b7346776d55616161634f775861464c5849636c656e000000000821851868626f3a3a3a3a3a3a3a3a3a4f775861464c5849636c656e000000000821981868626f3a3a3a3a3a3a3a3a3a3a3a3a3a3a0e000000000000006e613a743a3a3a3a3a3a0e00000000000000bfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbfbf3a3a3a3a3a3a3a3a3a3a3a3a3abfbfbfbfbfbfbfbfbf2ebfbfbfbf3a3a3a3a3a3a3a3a3a3a3a3a6161616110007973746174c0ffffff";
        the_nightly_input_of_2026_12_21: "a663657272bf61421affffffff7e636d65636f756e74a56775706772616465a15e4218ff6774a56775706772616465a15e4218ff6770656e64697763517761584948474250467e5849636c656e18ff64646174a1616142186e671818655f726f75696d61676570655f726f75696d616765584948474250467e5849636c656e18ff64646174a1616142186e671818655f726f75696d61676570617475731a7fffffff7a7a7a7a";
    }
}

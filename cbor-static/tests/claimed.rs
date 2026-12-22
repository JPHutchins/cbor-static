//! An `AnyTag` after leads that claim tag numbers: its encoding refuses a number the decoder would
//! give to an entry it reaches first, in an untagged enum and in a head-decided sequence.

mod common;

use cbor_static::{AnyTag, Cbor, ErrorKind, Tagged, to_slice};
use common::lean::field;

#[derive(Cbor, Debug, PartialEq)]
#[serde(untagged)]
enum Stamp<'a> {
    Epoch(Tagged<1, &'a [u8]>),
    Other(AnyTag<&'a [u8]>),
}

#[derive(Cbor, Debug, PartialEq, Clone, Copy)]
#[serde(untagged)]
enum Claim {
    First(Tagged<61, u8>),
    Second(Tagged<62, u8>),
}

#[derive(Cbor, Debug, PartialEq)]
#[serde(untagged)]
enum Claims<'a> {
    Claimed(Claim),
    Other(AnyTag<&'a [u8]>),
}

#[derive(Cbor, Debug, PartialEq)]
#[cbor(sequence)]
struct Stamped<'a> {
    first: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    stamp: Option<Tagged<1, &'a [u8]>>,
    other: AnyTag<&'a [u8]>,
}

#[derive(Cbor, Debug, PartialEq)]
#[cbor(sequence)]
struct Between<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    stamp: Option<Tagged<1, &'a [u8]>>,
    middle: u8,
    other: AnyTag<&'a [u8]>,
}

#[derive(Cbor, Debug, PartialEq)]
#[cbor(sequence)]
struct Claimed<'a> {
    first: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    claim: Option<Claim>,
    other: AnyTag<&'a [u8]>,
}

#[derive(Cbor, Debug, PartialEq)]
#[cbor(array)]
struct Held<'a> {
    first: u8,
    stamp: Stamp<'a>,
}

const PAYLOAD: &[u8] = b"x";

fn refused_field<T: cbor_static::Encode>(value: &T) -> Option<u16> {
    to_slice(value, &mut [0u8; 16]).err().map(|e| e.field)
}

fn refused<T: cbor_static::Encode>(value: &T) -> Result<usize, ErrorKind> {
    to_slice(value, &mut [0u8; 16]).map_err(|e| e.kind)
}

fn sequence_refused<T: cbor_static::SequenceEncode>(value: &T) -> Result<usize, ErrorKind> {
    cbor_static::to_sequence(value, &mut [0u8; 16]).map_err(|e| e.kind)
}

fn reencoded<'a, T: cbor_static::SequenceEncode + cbor_static::SequenceDecode<'a>>(
    value: &T,
    out: &'a mut [u8; 16],
) -> Result<T, ErrorKind> {
    use cbor_static::from_sequence;

    cbor_static::to_sequence(value, out)
        .map_err(|e| e.kind)
        .and_then(|len| from_sequence(&out[..len]).map_err(|e| e.kind))
}

#[test]
fn a_number_an_earlier_variant_claims_is_out_of_range() {
    assert_eq!(
        refused(&Stamp::Other(AnyTag::new(1, PAYLOAD))),
        Err(ErrorKind::OutOfRange)
    );
}

#[test]
fn a_number_no_earlier_variant_claims_round_trips() {
    let mut out = [0u8; 16];
    let len = to_slice(&Stamp::Other(AnyTag::new(7, PAYLOAD)), &mut out).expect("encodes");
    assert_eq!(
        cbor_static::from_slice::<Stamp>(&out[..len]),
        Ok(Stamp::Other(AnyTag::new(7, PAYLOAD)))
    );
}

#[test]
fn a_number_of_an_earlier_variants_set_is_out_of_range() {
    assert_eq!(
        refused(&Claims::Other(AnyTag::new(62, PAYLOAD))),
        Err(ErrorKind::OutOfRange)
    );
}

#[test]
fn a_number_outside_an_earlier_variants_set_round_trips() {
    let mut out = [0u8; 16];
    let len = to_slice(&Claims::Other(AnyTag::new(63, PAYLOAD)), &mut out).expect("encodes");
    assert_eq!(
        cbor_static::from_slice::<Claims>(&out[..len]),
        Ok(Claims::Other(AnyTag::new(63, PAYLOAD)))
    );
}

#[test]
fn a_refused_encoder_wrote_nothing_and_stays_stopped() {
    use cbor_static::Encoder;

    let value = Stamp::Other(AnyTag::new(1, PAYLOAD));
    let mut encoder = Encoder::new(&value);
    let mut first = [0xaa_u8; 16];
    let error = encoder.resume(&mut first).expect_err("1 is claimed");
    assert_eq!((error.kind, first), (ErrorKind::OutOfRange, [0xaa; 16]));
    let mut again = [0xaa_u8; 16];
    assert_eq!(
        (encoder.resume(&mut again), again),
        (Err(error), [0xaa; 16])
    );
}

#[test]
fn a_number_an_absent_field_before_claims_is_out_of_range() {
    assert_eq!(
        sequence_refused(&Stamped {
            first: 0,
            stamp: None,
            other: AnyTag::new(1, PAYLOAD),
        }),
        Err(ErrorKind::OutOfRange)
    );
}

#[test]
fn a_number_no_absent_field_before_claims_round_trips() {
    let value = Stamped {
        first: 0,
        stamp: None,
        other: AnyTag::new(7, PAYLOAD),
    };
    assert_eq!(reencoded(&value, &mut [0; 16]), Ok(value));
}

#[test]
fn a_number_a_present_field_before_claims_round_trips() {
    let value = Stamped {
        first: 0,
        stamp: Some(Tagged(PAYLOAD)),
        other: AnyTag::new(1, PAYLOAD),
    };
    assert_eq!(reencoded(&value, &mut [0; 16]), Ok(value));
}

#[test]
fn a_number_an_absent_field_before_a_required_one_claims_round_trips() {
    let value = Between {
        stamp: None,
        middle: 0,
        other: AnyTag::new(1, PAYLOAD),
    };
    assert_eq!(reencoded(&value, &mut [0; 16]), Ok(value));
}

#[test]
fn a_number_of_an_absent_fields_set_is_out_of_range() {
    assert_eq!(
        sequence_refused(&Claimed {
            first: 0,
            claim: None,
            other: AnyTag::new(61, PAYLOAD),
        }),
        Err(ErrorKind::OutOfRange)
    );
}

#[test]
fn a_number_outside_an_absent_fields_set_round_trips() {
    let value = Claimed {
        first: 0,
        claim: None,
        other: AnyTag::new(99, PAYLOAD),
    };
    assert_eq!(reencoded(&value, &mut [0; 16]), Ok(value));
}

#[test]
fn a_refused_variant_reports_the_field_holding_its_enum() {
    assert_eq!(
        refused_field(&Held {
            first: 0,
            stamp: Stamp::Other(AnyTag::new(1, PAYLOAD)),
        }),
        Some(field(1))
    );
}

#[test]
fn a_refused_sequence_field_reports_its_own_index() {
    assert_eq!(
        cbor_static::to_sequence(
            &Stamped {
                first: 0,
                stamp: None,
                other: AnyTag::new(1, PAYLOAD),
            },
            &mut [0u8; 16]
        )
        .err()
        .map(|e| e.field),
        Some(field(2))
    );
}

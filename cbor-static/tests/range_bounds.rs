#![forbid(unsafe_code)]
//! Ranges that hold a value, or that only running the check can tell about, compile.

use core::cmp::Ordering;

mod common;

use std::borrow::Cow;
use std::ops::Deref;

use cbor_static::{Cbor, Int};
use rstest::rstest;

/// A type of the user's own that a `u8` field may be compared with.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
struct Volts(u8);

impl PartialEq<u8> for Volts {
    fn eq(&self, other: &u8) -> bool {
        self.0 == *other
    }
}

impl PartialOrd<u8> for Volts {
    fn partial_cmp(&self, other: &u8) -> Option<Ordering> {
        self.0.partial_cmp(other)
    }
}

impl PartialEq<Volts> for u8 {
    fn eq(&self, other: &Volts) -> bool {
        *self == other.0
    }
}

impl PartialOrd<Volts> for u8 {
    fn partial_cmp(&self, other: &Volts) -> Option<Ordering> {
        self.partial_cmp(&other.0)
    }
}

const LOW: Volts = Volts(1);
const HIGH: Volts = Volts(5);
const LAST: u8 = 4;
static TOP: u8 = 9;

fn most() -> u8 {
    3
}

macro_rules! between {
    ($name:ident, $first:expr, $last:expr) => {
        #[derive(Cbor)]
        struct $name {
            #[cbor(range = $first..=$last)]
            level: u8,
        }
    };
}

between!(Expanded, 1, LAST);

/// `u8`, spelled with a lifetime.
type Spelled<'a> = <Cow<'a, u8> as Deref>::Target;

#[derive(Cbor, Debug, PartialEq)]
struct Borrowing<'a> {
    #[cbor(range = 1..=5)]
    level: Spelled<'a>,
    #[cbor(range = 1..=5)]
    optional: Option<<Cow<'a, u8> as Deref>::Target>,
    name: &'a str,
}

#[derive(Cbor, Debug, PartialEq)]
struct Ranges {
    #[cbor(range = b'a'..=b'z')]
    between_bytes: u8,
    #[cbor(range = LOW..=HIGH)]
    users_own_type: u8,
    #[cbor(range = LOW..)]
    from_users_own_type: Option<u8>,
    #[cbor(range = 0..=most())]
    to_a_call: u8,
    #[cbor(range = most()..)]
    from_a_call: u8,
    #[cbor(range = 0..=LAST)]
    to_a_constant: u8,
    #[cbor(range = 1..=TOP)]
    to_a_static: Option<u8>,
    #[cbor(range = LAST..=TOP)]
    between_names: u8,
    #[cbor(range = 5..=5)]
    one_value: u8,
    #[cbor(range = 5..6)]
    one_value_half_open: u8,
    #[cbor(range = ..1)]
    only_the_least: u8,
    #[cbor(range = ..=0)]
    to_the_least: u8,
    #[cbor(range = 255..)]
    only_the_greatest: u8,
    #[cbor(range = i64::MIN..=-1)]
    negative: i64,
    #[cbor(range = 0..=usize::MAX)]
    pointer_sized: usize,
    #[cbor(range = (-(5)..=(5)))]
    parenthesized: i8,
    #[cbor(range = 1..=1 + 1)]
    to_a_sum: u8,
    #[cbor(range = Int::Negative(u64::MAX)..=Int::new(-1))]
    cddl_int: Int,
}

#[test]
fn ranges_that_hold_a_value_compile_and_admit_it() {
    use common::encode;

    let ranges = Ranges {
        between_bytes: b'a',
        users_own_type: 5,
        from_users_own_type: Some(1),
        to_a_call: 3,
        from_a_call: 3,
        to_a_constant: 4,
        to_a_static: Some(9),
        between_names: 4,
        one_value: 5,
        one_value_half_open: 5,
        only_the_least: 0,
        to_the_least: 0,
        only_the_greatest: 255,
        negative: -1,
        pointer_sized: 0,
        parenthesized: 5,
        to_a_sum: 2,
        cddl_int: Int::new(-1),
    };
    assert_eq!(cbor_static::from_slice(&encode(&ranges)), Ok(ranges));
    let borrowing = Borrowing {
        level: 1,
        optional: Some(5),
        name: "a",
    };
    assert_eq!(cbor_static::from_slice(&encode(&borrowing)), Ok(borrowing));
    assert!(cbor_static::to_slice(&Expanded { level: 1 }, &mut [0; 16]).is_ok());
}

#[rstest]
#[case::level(b"\xa3\x65level\x00\x68optional\x05\x64name\x61a")]
#[case::optional(b"\xa3\x65level\x01\x68optional\x06\x64name\x61a")]
fn a_type_spelled_with_a_lifetime_keeps_its_range(#[case] bytes: &[u8]) {
    use cbor_static::ErrorKind;

    assert_eq!(
        cbor_static::from_slice::<Borrowing<'_>>(bytes).map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

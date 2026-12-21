#![cfg(feature = "serde")]
//! What follows the last item a container's type reads, which the serde layer refuses as the native
//! decoder does, but where `serde_divergences` pins otherwise.

use cbor_static::ErrorKind;
use rstest::rstest;
use serde::Deserialize;

type Refused = (ErrorKind, u32);

fn refused<T>(outcome: Result<T, cbor_static::Error>) -> Option<Refused> {
    outcome.err().map(|error| (error.kind, error.offset))
}

/// How each layer refuses `input` as `T`, the native one first.
fn lax<T>(input: &[u8]) -> [Option<Refused>; 2]
where
    T: for<'de> Deserialize<'de> + for<'de> cbor_static::Decode<'de>,
{
    [
        refused(cbor_static::from_slice::<T>(input)),
        refused(cbor_static::serde::from_slice::<T>(input)),
    ]
}

/// Where the head at `start` puts an error `past` bytes on.
fn at(start: &[u8], past: u32) -> u32 {
    u32::try_from(start.len()).expect("a short input") + past
}

/// `T` in a variant, in a struct whose second field is owed as the variant's map opens.
#[derive(Deserialize, cbor_static::Decode)]
#[allow(dead_code)]
struct Owing<T> {
    a: Held<T>,
    b: u8,
}

#[derive(Deserialize, cbor_static::Decode)]
#[allow(dead_code)]
enum Held<T> {
    V(T),
}

type Owing4<T> = Owing<Owing<Owing<Owing<T>>>>;

/// The tokens refuse another indefinite array or map this deep, but not the native decoder, which
/// opens neither.
#[rstest]
#[case::a_scalar(b"\xa2\x61b")]
#[case::a_variants_second_entry(b"\xa2\x61b\x00\x61a\xbf\x61V\x00")]
fn an_indefinite_container_eight_owing_levels_deep_is_refused_at_its_head(
    #[case] innermost: &[u8],
    #[values(b"\x9f", b"\xbf")] next: &[u8],
) {
    let before = [&b"\xa2\x61a\xbf\x61V".repeat(8), innermost].concat();
    assert_eq!(
        lax::<Owing4<Owing4<Owing<u8>>>>(&[&before, next].concat()),
        [Some((ErrorKind::TypeMismatch, at(&before, 1))); 2]
    );
}

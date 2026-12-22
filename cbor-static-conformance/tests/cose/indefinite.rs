//! Header maps the indefinite-length encoder refuses rather than write a form that it or the
//! decoder cannot read back, each from an input the daily fuzz run found.

use cbor_static::ErrorKind;

fn reformed(input: &[u8]) -> Result<Vec<u8>, ErrorKind> {
    use crate::common::encode_indefinite;
    use cbor_static_conformance::cose::GenericHeaders;

    encode_indefinite(&cbor_static::from_slice::<GenericHeaders>(input).expect("decodes"))
        .map_err(|error| error.kind)
}

/// Ten arrays deep in a raw key, around an empty one: its indefinite form `9f ff` opens a level, so
/// it takes one in the definite input too.
#[test]
fn an_empty_array_at_the_bottom_of_raw_contents_takes_a_level() {
    assert_eq!(
        reformed(
            b"\xbf\x81\xfb\x8e\x00\x00\x00\x06\x00\x81\x81\x80\x81\x81\x81\x81\x81\x81\x81\x81\
              \x81\x81\x80\x81\x81\x81\x81\x81\x81\x81\xd9\x3b\x3b\x3b\x00\x3b\xbe\xff\xff\xfe\
              \x38\x17\x0e\x0e\xff"
        ),
        Err(ErrorKind::LimitExceeded)
    );
}

/// Maps nested as one another's keys in a raw entry, more of them than a skip saves outer counts
/// for once each is indefinite-length.
#[test]
fn maps_nested_as_keys_past_what_a_skip_saves_are_refused() {
    assert_eq!(
        reformed(
            b"\xbf\x21\x00\x00\x4a\x4a\x4a\x4a\x15\xbf\x4a\x4a\x4a\x4a\xa1\xa1\xa1\xa1\xa1\xa1\
              \xa1\xa1\xa1\xa1\xa1\x00\x2e\x3b\x3b\xff\xff\xff\xff\xff\x2f\xff\x01\x3b\x00\x2e\
              \xff\x3b\x00\xff\xd1\x00\x00\x2e\x3b\x3b\xff\xff\xff\xff\x00\x46\xff\x01\x3b\x3b\
              \x38\x3b\x3b\x0e\x4e\xff\x17\x0e\x60\xff"
        ),
        Err(ErrorKind::LimitExceeded)
    );
}

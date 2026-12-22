//! Map keys compared as the values they encode, each from an input the daily fuzz run found.

/// A CCS whose unknown claims are keyed `[]` and `[_ ]`: one key, written two ways.
#[test]
fn a_ccs_keyed_by_an_empty_array_written_two_ways_holds_a_duplicate_key() {
    use cbor_static::ErrorKind;
    use cbor_static_conformance::edhoc::Cred;

    assert_eq!(
        cbor_static::from_slice::<Cred>(
            b"\xbf\x80\x04\x1a\x5a\x1a\x1a\xff\x1a\x1a\x1a\x00\x00\xc2\x00\x00\x9f\xff\xc3\xc3\
              \xc3\xc3\xc3\xc3\xc3\xc3\xc3\xc3\xc3\xc3\x00\xff"
        )
        .map_err(|error| error.kind),
        Err(ErrorKind::DuplicateKey)
    );
}

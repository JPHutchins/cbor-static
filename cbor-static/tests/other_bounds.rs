//! `#[cbor(other, max_len = N)]` bounds the entries an `other` field takes: entry `N + 1` is
//! `LimitExceeded`, refused before the capture compares it with the entries it holds, and encoding
//! a capture of more than `N` is refused alike.

use cbor_static::{ErrorKind, Skipped};

#[derive(cbor_static::Cbor, Debug)]
struct Counted {
    id: u8,
    #[cbor(other, max_len = 2)]
    unknown: Skipped,
}

fn counted(bytes: &[u8]) -> Result<u32, ErrorKind> {
    let mut slot = core::mem::MaybeUninit::<Counted>::uninit();
    cbor_static::decode_into(bytes, &mut slot)
        .map(|counted| counted.unknown.count())
        .map_err(|e| e.kind)
}

#[test]
fn a_count_at_its_limit_decodes() {
    assert_eq!(counted(b"\xa3\x62id\x07\x01\x02\x03\x04"), Ok(2));
}

#[test]
fn a_count_past_its_limit_is_over_it() {
    assert_eq!(
        counted(b"\xa4\x62id\x07\x01\x02\x03\x04\x05\x06"),
        Err(ErrorKind::LimitExceeded)
    );
}

#[test]
fn a_count_past_its_limit_in_an_indefinite_map_is_over_it() {
    assert_eq!(
        counted(b"\xbf\x62id\x07\x01\x02\x03\x04\x05\x06\xff"),
        Err(ErrorKind::LimitExceeded)
    );
}

#[cfg(feature = "heapless")]
mod bounded {
    use cbor_static::{ErrorKind, RawEntry};

    #[derive(cbor_static::Cbor, Debug)]
    struct Captured<'a> {
        id: u8,
        #[cbor(other, max_len = 2)]
        rest: heapless::Vec<RawEntry<'a>, 4>,
    }

    fn captured(bytes: &[u8]) -> Result<usize, ErrorKind> {
        let mut slot = core::mem::MaybeUninit::<Captured>::uninit();
        cbor_static::decode_into(bytes, &mut slot)
            .map(|captured| captured.rest.len())
            .map_err(|e| e.kind)
    }

    #[test]
    fn a_capture_at_its_limit_round_trips() {
        let input = b"\xa3\x62id\x07\x01\x02\x03\x04";
        let mut slot = core::mem::MaybeUninit::<Captured>::uninit();
        let decoded = cbor_static::decode_into(input, &mut slot).expect("decodes");
        let mut out = [0u8; 16];
        let len = cbor_static::to_slice(&*decoded, &mut out).expect("encodes");
        assert_eq!(&out[..len], input);
    }

    #[test]
    fn a_capture_past_its_limit_is_over_it() {
        assert_eq!(
            captured(b"\xa4\x62id\x07\x01\x02\x03\x04\x05\x06"),
            Err(ErrorKind::LimitExceeded)
        );
    }

    #[test]
    fn a_capture_past_its_limit_in_an_indefinite_map_is_over_it() {
        assert_eq!(
            captured(b"\xbf\x62id\x07\x01\x02\x03\x04\x05\x06\xff"),
            Err(ErrorKind::LimitExceeded)
        );
    }

    /// The third entry repeats the first's key, so only a limit checked first refuses it as over.
    #[test]
    fn the_limit_is_checked_before_the_duplicate() {
        assert_eq!(
            captured(b"\xa4\x62id\x07\x01\x02\x03\x04\x01\x06"),
            Err(ErrorKind::LimitExceeded)
        );
    }

    #[test]
    fn a_repeated_key_within_the_limit_is_still_a_duplicate() {
        assert_eq!(
            captured(b"\xa3\x62id\x07\x01\x02\x01\x04"),
            Err(ErrorKind::DuplicateKey)
        );
    }

    #[test]
    fn encoding_a_capture_past_its_limit_is_over_it() {
        let mut slot = core::mem::MaybeUninit::<Captured>::uninit();
        let decoded = cbor_static::decode_into(b"\xa3\x62id\x07\x01\x02\x03\x04", &mut slot)
            .expect("decodes");
        decoded
            .rest
            .push(RawEntry {
                key: decoded.rest[0].value,
                ..decoded.rest[1]
            })
            .expect("room");
        assert_eq!(
            cbor_static::to_slice(&*decoded, &mut [0u8; 16]).map_err(|e| e.kind),
            Err(ErrorKind::LimitExceeded)
        );
    }
}

#[cfg(feature = "alloc")]
mod allocated {
    extern crate alloc;

    use alloc::vec::Vec;

    use cbor_static::{ErrorKind, RawEntry};

    #[derive(cbor_static::Cbor, Debug)]
    struct Captured<'a> {
        id: u8,
        #[cbor(other, max_len = 2)]
        rest: Vec<RawEntry<'a>>,
    }

    fn captured(bytes: &[u8]) -> Result<usize, ErrorKind> {
        cbor_static::from_slice::<Captured>(bytes)
            .map(|captured| captured.rest.len())
            .map_err(|e| e.kind)
    }

    #[test]
    fn a_capture_at_its_limit_decodes() {
        assert_eq!(captured(b"\xa3\x62id\x07\x01\x02\x03\x04"), Ok(2));
    }

    #[test]
    fn a_capture_past_its_limit_is_over_it() {
        assert_eq!(
            captured(b"\xa4\x62id\x07\x01\x02\x03\x04\x05\x06"),
            Err(ErrorKind::LimitExceeded)
        );
    }

    #[test]
    fn a_capture_past_its_limit_in_an_indefinite_map_is_over_it() {
        assert_eq!(
            captured(b"\xbf\x62id\x07\x01\x02\x03\x04\x05\x06\xff"),
            Err(ErrorKind::LimitExceeded)
        );
    }

    #[test]
    fn the_limit_is_checked_before_the_duplicate() {
        assert_eq!(
            captured(b"\xa4\x62id\x07\x01\x02\x03\x04\x01\x06"),
            Err(ErrorKind::LimitExceeded)
        );
    }

    #[test]
    fn a_repeated_key_within_the_limit_is_still_a_duplicate() {
        assert_eq!(
            captured(b"\xa3\x62id\x07\x01\x02\x01\x04"),
            Err(ErrorKind::DuplicateKey)
        );
    }

    #[test]
    fn encoding_a_capture_past_its_limit_is_over_it() {
        let mut decoded: Captured =
            cbor_static::from_slice(b"\xa3\x62id\x07\x01\x02\x03\x04").expect("decodes");
        decoded.rest.push(RawEntry {
            key: decoded.rest[0].value,
            ..decoded.rest[1]
        });
        assert_eq!(
            cbor_static::to_vec(&decoded).map_err(|e| e.kind),
            Err(ErrorKind::LimitExceeded)
        );
    }
}

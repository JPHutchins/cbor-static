//! Every CDDL construct RFC 9528 Appendix C.2 uses, one test each: how the EDHOC types express it,
//! or, where the derive cannot yet, the nearest form and the check it needs after decoding.

use cbor_static::ErrorKind;
use cbor_static_conformance::edhoc::{ConnectionId, Suites};

/// `info = ( info_label : int, context : bstr, length : uint )`: a group sent as a CBOR sequence,
/// not an array, is a `#[cbor(sequence)]` struct.
#[test]
fn a_group_sent_as_a_sequence_is_a_sequence_struct() {
    use cbor_static_conformance::edhoc::Info;

    let written = b"\x0a\x40\x18\x20";
    let info = cbor_static::from_sequence::<Info>(written).expect("decodes");
    let mut out = [0u8; 8];
    assert_eq!(
        cbor_static::to_sequence(&info, &mut out).map(|len| &out[..len]),
        Ok(written.as_slice())
    );
}

#[test]
fn a_group_sent_as_a_sequence_is_not_an_array() {
    use cbor_static_conformance::edhoc::Info;

    assert_eq!(
        cbor_static::from_sequence::<Info>(b"\x83\x0a\x40\x18\x20").map_err(|e| e.kind),
        Err(ErrorKind::TypeMismatch)
    );
}

/// `message_1 = ( METHOD : int, SUITES_I : suites, G_X : bstr, C_I : bstr / -24..23, ? EAD_1 )`
/// ends in EAD items, each a label and a value the next item's head decides: a sequence struct
/// whose last field flattens a `Vec` of `array` groups.
#[test]
fn a_group_sent_as_a_sequence_ends_in_a_flattened_vec() {
    use cbor_static_conformance::edhoc::Message1;

    assert_eq!(
        cbor_static::from_sequence::<Message1>(b"\x03\x02\x41\x00\x2d").map(|message| (
            message.method,
            message.suites_i,
            message.g_x,
            message.c_i
        )),
        Ok((
            3,
            Suites::One(2),
            b"\x00".as_slice(),
            ConnectionId::Int(-14)
        ))
    );
    assert_eq!(
        cbor_static::from_sequence::<Message1>(b"\x84\x03\x02\x41\x00\x2d").map_err(|e| e.kind),
        Err(ErrorKind::TypeMismatch)
    );
}

/// `message_2 = ( G_Y_CIPHERTEXT_2 : bstr )`: a one-item group is the item, a newtype struct.
#[test]
fn a_one_item_group_is_a_newtype() {
    use crate::common::reencode;
    use cbor_static_conformance::edhoc::Message2;

    assert_eq!(
        reencode::<Message2>(b"\x41\x00").as_deref(),
        Ok(b"\x41\x00".as_slice())
    );
    assert_eq!(
        cbor_static::from_slice::<Message2>(b"\x41\x00\x41\x00").map_err(|e| e.kind),
        Err(ErrorKind::TrailingInput)
    );
}

/// `suites = [ 2* int ] / int`: alternatives by major type are an untagged enum, and the array
/// takes `min_len = 2`, so an array of one is out of range.
#[test]
fn an_array_of_one_suite_is_out_of_range() {
    assert_eq!(
        cbor_static::from_slice::<Suites>(b"\x81\x02").map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

/// Two suites are the array's fewest.
#[test]
fn an_array_of_two_suites_decodes() {
    let Ok(Suites::Many(two)) = cbor_static::from_slice::<Suites>(b"\x82\x06\x02") else {
        panic!("an array of two decodes")
    };
    assert_eq!(two, [6, 2]);
}

/// `C_I : bstr / -24..23`: an untagged enum whose integer takes `range = -24..=23`, so -24 is its
/// lowest.
#[test]
fn a_connection_identifier_of_minus_24_is_in_range() {
    assert_eq!(
        cbor_static::from_slice::<ConnectionId>(b"\x37"),
        Ok(ConnectionId::Int(-24))
    );
}

/// `-24..23`'s highest.
#[test]
fn a_connection_identifier_of_23_is_in_range() {
    assert_eq!(
        cbor_static::from_slice::<ConnectionId>(b"\x17"),
        Ok(ConnectionId::Int(23))
    );
}

#[test]
fn a_connection_identifier_of_minus_25_is_out_of_range() {
    assert_eq!(
        cbor_static::from_slice::<ConnectionId>(b"\x38\x18").map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

#[test]
fn a_connection_identifier_of_24_is_out_of_range() {
    assert_eq!(
        cbor_static::from_slice::<ConnectionId>(b"\x18\x18").map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

/// `ID_CRED_x`'s integer is `-24..23` too.
#[test]
fn an_identifier_integer_of_24_is_out_of_range() {
    use cbor_static_conformance::edhoc::IdCred;

    assert_eq!(
        cbor_static::from_slice::<IdCred>(b"\x18\x18").map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

/// `ID_CRED_R : header_map / bstr / -24..23`: three alternatives by major type, the map as
/// written.
#[test]
fn an_identifier_is_a_map_bytes_or_an_int() {
    use cbor_static_conformance::cose::Label;
    use cbor_static_conformance::edhoc::IdCred;

    assert!(matches!(
        cbor_static::from_slice::<IdCred>(b"\xa1\x04\x41\x32"),
        Ok(IdCred::Map(map)) if map.keys().eq([Label::int(4)].iter())
    ));
    assert_eq!(
        [b"\x41\x32".as_slice(), b"\x32"].map(cbor_static::from_slice::<IdCred>),
        [Ok(IdCred::Bytes(b"\x32")), Ok(IdCred::Int(-19))]
    );
}

/// `ead = ( ead_label : int, ? ead_value : bstr )`: an optional item inside a sequence is present
/// when the next item's head says it is.
#[test]
fn an_optional_item_in_a_sequence_is_read_by_its_head() {
    use cbor_static_conformance::edhoc::Ead;

    use crate::items::EadItems;

    assert_eq!(
        [b"\x00\x41\x00".as_slice(), b"\x00\x01"]
            .map(|input| cbor_static::from_sequence::<EadItems>(input).map(|items| items.eads)),
        [
            Ok(heapless::Vec::from_iter([Ead {
                label: 0,
                value: Some(b"\x00")
            }])),
            Ok(heapless::Vec::from_iter([
                Ead {
                    label: 0,
                    value: None
                },
                Ead {
                    label: 1,
                    value: None
                }
            ]))
        ]
    );
}

/// `EAD_1 = (+ ead)` in `? EAD_1`: one or more, or none at the end of the message. Absent and
/// empty are the same bytes, so the minimum is not a decoding rule.
#[test]
fn trailing_ead_items_are_zero_or_more() {
    use crate::items::EadItems;

    assert_eq!(
        [b"".as_slice(), b"\x00", b"\x00\x20\x41\x01"]
            .map(
                |input| cbor_static::from_sequence::<EadItems>(input).map(|items| items.eads.len())
            ),
        [Ok(0), Ok(1), Ok(2)]
    );
}

/// `ERR_INFO : any`: a raw item.
#[test]
fn any_is_a_raw_item() {
    use cbor_static_conformance::edhoc::ErrorMessage;

    let error = cbor_static::from_sequence::<ErrorMessage>(b"\x01\x63abc").expect("decodes");
    assert_eq!(
        (error.err_code, error.err_info.as_bytes()),
        (1, b"\x63abc".as_slice())
    );
}

/// `length : uint`: an unsigned integer is out of range for a negative one.
#[test]
fn a_uint_rejects_a_negative_integer() {
    use cbor_static_conformance::edhoc::Info;

    assert_eq!(
        cbor_static::from_sequence::<Info>(b"\x00\x40\x20").map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

/// RFC 9528 §5.3.2's message to be signed, whose external AAD is `<< TH_2, CRED_R, ? EAD_2 >>`: a
/// sequence in a byte string, without tag 24, is a `Wrapped` sequence struct.
#[derive(cbor_static::Cbor, Debug, PartialEq)]
#[cbor(array)]
struct Signed2<'a> {
    context: cbor_static_conformance::cose::SigContext,
    #[serde(borrow)]
    id_cred_r: cbor_static_conformance::cose::Protected<'a>,
    external_aad: cbor_static::Wrapped<cbor_static_conformance::edhoc::ExternalAad<'a>>,
    mac_2: &'a [u8],
}

/// RFC 9529 §2.2's message to be signed, which has no EAD items.
fn signed_2() -> Signed2<'static> {
    cbor_static::from_slice(rfc9529!(section_2_2_message_to_be_signed_in_message_2))
        .expect("decodes")
}

#[test]
fn a_wrapped_sequence_holds_its_transcript_hash() {
    assert_eq!(
        Ok(signed_2().external_aad.0.th),
        cbor_static::from_slice::<&[u8]>(rfc9529!(section_2_2_th_2))
    );
}

#[test]
fn a_wrapped_sequence_holds_its_credential() {
    use cbor_static_conformance::edhoc::Cred;

    assert!(matches!(
        signed_2().external_aad.0.cred,
        Cred::Certificate(_)
    ));
}

#[test]
fn a_wrapped_sequence_re_encodes_as_written() {
    use crate::common::reencode;

    let written = rfc9529!(section_2_2_message_to_be_signed_in_message_2);
    assert_eq!(reencode::<Signed2>(written).as_deref(), Ok(written));
}

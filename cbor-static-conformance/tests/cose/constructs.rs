//! Every CDDL construct RFC 9052 and RFC 9053 use, one test each: how the COSE types express it,
//! or, where the derive cannot yet, the nearest form and the check it needs after decoding.

use cbor_static::{Cbor, ErrorKind, Nullable, RawCbor, TooDeep, Wrapped};
use cbor_static_conformance::cose::{
    GenericHeaders, HeaderMap, Key, KeySet, Label, Message, Protected, Recipient, Recipients,
    SigStructure, Sign, Sign1,
};

use crate::common::{encode, reencode};

/// `COSE_Sign1_Tagged = #6.18(COSE_Sign1)` and the other five: a variant per tag.
#[test]
fn a_tag_selects_the_message() {
    let tagged = b"\xd2\x84\x40\xa0\xf6\x41\x00";
    assert!(matches!(
        cbor_static::from_slice::<Message>(tagged),
        Ok(Message::Sign1(_))
    ));
    assert_eq!(
        reencode::<Message>(tagged).as_deref(),
        Ok(tagged.as_slice())
    );
    assert_eq!(
        cbor_static::from_slice::<Message>(b"\xd1\x84\x40\xa0\xf6\x41\x00")
            .map(|m| matches!(m, Message::Mac0(_))),
        Ok(true)
    );
}

/// A message under a tag RFC 9052 does not define, such as one a later document registers: a
/// catch-all after the tagged messages keeps its number and its item as written.
#[test]
fn a_tag_number_known_at_runtime_is_any_tag() {
    use cbor_static::AnyTag;

    #[derive(Cbor, Debug)]
    #[serde(untagged)]
    #[expect(
        clippy::large_enum_variant,
        reason = "decoded once, in place, as the message types are"
    )]
    enum Received<'a> {
        Known(#[serde(borrow)] Message<'a>),
        Unknown(AnyTag<RawCbor<'a>>),
    }

    let unknown = b"\xd8\x63\x84\x40\xa0\xf6\x41\x00";
    assert!(matches!(
        cbor_static::from_slice::<Received>(unknown),
        Ok(Received::Unknown(AnyTag { number: 99, .. }))
    ));
    assert_eq!(
        reencode::<Received>(unknown).as_deref(),
        Ok(unknown.as_slice())
    );
}

/// `COSE_Untagged_Message = COSE_Sign / COSE_Sign1 / ...`: every alternative is an array, so the
/// first byte cannot choose; the application knows the type from context and decodes that
/// struct.
#[test]
fn an_untagged_message_is_decoded_as_the_type_its_context_names() {
    let untagged = b"\x84\x40\xa0\xf6\x41\x00";
    assert!(cbor_static::from_slice::<Message>(untagged).is_err());
    assert!(cbor_static::from_slice::<Sign1>(untagged).is_ok());
}

/// `label = int / tstr`, `bstr / int / nil`, `uint / tstr`: alternatives that
/// start with different major types are an untagged enum.
#[test]
fn a_type_choice_by_major_type_is_an_untagged_enum() {
    use cbor_static_conformance::cose::{ContentType, Nonce};

    assert_eq!(
        [b"\x20".as_slice(), b"\x61a"].map(cbor_static::from_slice::<Label>),
        [Ok(Label::int(-1)), Ok(Label::Text("a"))]
    );
    assert_eq!(cbor_static::from_slice::<Nonce>(b"\x01"), Ok(Nonce::Int(1)));
    assert_eq!(
        cbor_static::from_slice::<ContentType>(b"\x20").map_err(|e| e.kind),
        Err(ErrorKind::TypeMismatch)
    );
}

/// `context : "Signature" / "Signature1"`: a choice of text values is an enum of unit variants
/// written as their names.
#[test]
fn a_choice_of_text_values_is_an_enum_of_names() {
    use cbor_static_conformance::cose::EncContext;

    let structure = SigStructure {
        context: cbor_static_conformance::cose::SigContext::Signature1,
        body_protected: cbor_static::from_slice(b"\x40").expect("decodes"),
        sign_protected: None,
        external_aad: b"",
        payload: b"",
    };
    assert_eq!(
        encode(&structure).expect("encodes")[1..12],
        *b"\x6aSignature1"
    );
    assert_eq!(
        cbor_static::from_slice::<EncContext>(b"\x6dEnc_Recipient"),
        Ok(EncContext::EncRecipient)
    );
}

/// `COSE_Sign1 = [ Headers, payload : bstr / nil, signature : bstr ]`: positional entries are an
/// array struct.
#[test]
fn an_array_of_named_entries_is_an_array_struct() {
    let sign1: Sign1 = cbor_static::from_slice(b"\x84\x41\xa0\xa0\x40\x41\x00").expect("decodes");
    assert_eq!(
        (encode(&sign1.headers.protected), sign1.signature),
        (Ok(b"\x41\xa0".to_vec()), b"\x00".as_slice())
    );
}

/// `Headers = ( protected : ..., unprotected : header_map )`, a group spliced into every
/// message's array: one array struct, `Headers`, which each message flattens.
#[test]
fn a_group_spliced_into_an_array_is_flattened() {
    use cbor_static_conformance::cose::Signature;

    let signature: Signature =
        cbor_static::from_slice(b"\x83\x40\xa1\x04\x41\x31\x40").expect("decodes");
    let sign1: Sign1 =
        cbor_static::from_slice(b"\x84\x40\xa1\x04\x41\x31\xf6\x40").expect("decodes");
    assert_eq!(signature.headers, sign1.headers);
    assert_eq!(
        encode(&sign1.headers).expect("encodes"),
        b"\x82\x40\xa1\x04\x41\x31"
    );
}

/// `? recipients`, `? other`, `? SuppPrivInfo`: an optional last element is an `Option`, absent
/// when `None`.
#[test]
fn an_optional_last_element_is_an_option() {
    use cbor_static_conformance::cose::SuppPubInfo;

    let info: SuppPubInfo = cbor_static::from_slice(b"\x82\x18\x80\x40").expect("decodes");
    assert_eq!(info.other, None);
    assert_eq!(encode(&info).expect("encodes"), b"\x82\x18\x80\x40");
}

/// `ciphertext : bstr / nil` last in `COSE_Encrypt0`: `Nullable<&[u8]>` always writes its nil.
#[test]
fn a_nullable_last_element_keeps_its_nil() {
    let written = b"\x83\x40\xa0\xf6";
    assert_eq!(
        reencode::<cbor_static_conformance::cose::Encrypt0>(written).as_deref(),
        Ok(written.as_slice())
    );
}

/// An `Option` last in an array struct drops a written nil, where `Nullable` keeps it.
#[test]
fn an_option_last_element_drops_its_nil() {
    #[derive(Cbor, Debug, PartialEq)]
    #[cbor(array)]
    struct OptionLast<'a> {
        protected: &'a [u8],
        ciphertext: Option<&'a [u8]>,
    }

    assert_eq!(
        reencode::<OptionLast>(b"\x82\x40\xf6").as_deref(),
        Ok(b"\x81\x40".as_slice())
    );
}

#[test]
fn nil_decodes_as_no_nullable_bytes() {
    assert_eq!(
        cbor_static::from_slice::<Nullable<&[u8]>>(b"\xf6"),
        Ok(Nullable(None))
    );
}

#[test]
fn a_missing_nullable_last_element_is_a_missing_field() {
    assert_eq!(
        cbor_static::from_slice::<cbor_static_conformance::cose::Encrypt0>(b"\x82\x40\xa0")
            .map_err(|e| e.kind),
        Err(ErrorKind::MissingField)
    );
}

/// `[ context, body_protected, ? sign_protected, external_aad, payload ]`: an optional element
/// before required ones takes `skip_serializing_if`, and the element count says whether it is
/// there.
#[test]
fn an_optional_element_mid_array_is_present_in_five_elements() {
    assert_eq!(
        cbor_static::from_slice::<SigStructure>(b"\x85\x69Signature\x40\x41\xa0\x40\x40")
            .map(|structure| structure.sign_protected.map(|protected| encode(&protected))),
        Ok(Some(Ok(b"\x41\xa0".to_vec())))
    );
}

#[test]
fn an_optional_element_mid_array_is_absent_in_four_elements() {
    assert_eq!(
        cbor_static::from_slice::<SigStructure>(b"\x84\x6aSignature1\x40\x41\x01\x40")
            .map(|structure| (structure.sign_protected, structure.external_aad)),
        Ok((None, b"\x01".as_slice()))
    );
}

#[test]
fn a_sig_structure_of_three_elements_is_a_missing_field() {
    assert_eq!(
        cbor_static::from_slice::<SigStructure>(b"\x83\x6aSignature1\x40\x40").map_err(|e| e.kind),
        Err(ErrorKind::MissingField)
    );
}

#[test]
fn a_sig_structure_of_six_elements_is_a_type_mismatch() {
    assert_eq!(
        cbor_static::from_slice::<SigStructure>(b"\x86\x69Signature\x40\x40\x40\x40\x40")
            .map_err(|e| e.kind),
        Err(ErrorKind::TypeMismatch)
    );
}

/// `COSE_recipient = [ Headers, ciphertext, ? recipients : [+ COSE_recipient] ]` refers to
/// itself: recipients nest to the depth of their type, each level typed.
#[test]
fn a_recursive_rule_is_typed_to_a_fixed_depth() {
    let two_deep = b"\x84\x40\xa0\xf6\x81\x83\x40\xa1\x01\x01\x41\x00";
    let outer: Recipients = cbor_static::from_slice(two_deep).expect("decodes");
    assert_eq!(
        outer
            .recipients
            .iter()
            .flatten()
            .map(|inner: &Recipient<TooDeep>| (
                inner.headers.unprotected.len(),
                inner.ciphertext,
                inner.recipients.is_none()
            ))
            .collect::<Vec<_>>(),
        [(1, Nullable(Some(b"\x00".as_slice())), true)]
    );
    assert_eq!(encode(&outer).expect("encodes"), two_deep);
}

/// A recipient nested a level deeper than its type is refused where the `TooDeep` sits: the first
/// element of the deepest recipients array.
#[test]
fn a_recipient_deeper_than_its_type_is_limit_exceeded() {
    assert_eq!(
        cbor_static::from_slice::<Recipients>(
            b"\x84\x40\xa0\xf6\x81\x84\x40\xa0\xf6\x81\x83\x40\xa0\xf6"
        )
        .map_err(|e| (e.kind, e.field, e.offset)),
        Err((ErrorKind::LimitExceeded, 0, 11))
    );
}

/// At the deepest level, `[+ COSE_recipient]` of `TooDeep` can only be empty, which `min_len = 1`
/// refuses to write.
#[test]
fn the_deepest_recipients_cannot_be_written() {
    assert_eq!(
        encode(&Recipient::<TooDeep> {
            recipients: Some(heapless::Vec::new()),
            ..cbor_static::from_slice(b"\x83\x40\xa0\xf6").expect("decodes")
        })
        .map_err(|e| (e.kind, e.field)),
        Err((ErrorKind::OutOfRange, 3))
    );
}

/// A message's recipients nest no deeper than `Recipients`: a third layer inside a tagged
/// `COSE_Encrypt` is refused, where a raw tail once kept it.
#[test]
fn an_encrypt_with_a_third_recipient_layer_is_limit_exceeded() {
    assert_eq!(
        cbor_static::from_slice::<Message>(
            b"\xd8\x60\x84\x40\xa0\xf6\x81\x84\x40\xa0\xf6\x81\x84\x40\xa0\xf6\x81\x83\x40\xa0\xf6"
        )
        .map_err(|e| e.kind),
        Err(ErrorKind::LimitExceeded)
    );
}

/// `[+ COSE_Signature]`: a bounded vector under `min_len = 1`, so an empty one is out of range.
#[test]
fn an_empty_signature_array_is_out_of_range() {
    assert_eq!(
        cbor_static::from_slice::<Sign>(b"\x84\x40\xa0\xf6\x80").map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

/// `[+ COSE_recipient]` in `COSE_Encrypt`.
#[test]
fn an_empty_recipient_array_is_out_of_range() {
    use cbor_static_conformance::cose::Encrypt;

    assert_eq!(
        cbor_static::from_slice::<Encrypt>(b"\x84\x40\xa0\xf6\x80").map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

/// `[+ COSE_recipient]` in `COSE_Mac`.
#[test]
fn an_empty_mac_recipient_array_is_out_of_range() {
    use cbor_static_conformance::cose::Mac;

    assert_eq!(
        cbor_static::from_slice::<Mac>(b"\x85\x40\xa0\xf6\x40\x80").map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

/// `? recipients : [+ COSE_recipient]` in a recipient: absent decodes, empty does not.
#[test]
fn an_empty_nested_recipient_array_is_out_of_range() {
    assert_eq!(
        cbor_static::from_slice::<Recipients>(b"\x84\x40\xa0\xf6\x80").map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

/// `crit : [+ label]`.
#[test]
fn an_empty_crit_is_out_of_range() {
    assert_eq!(
        cbor_static::from_slice::<GenericHeaders>(b"\xa1\x02\x80").map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

/// One label is `crit`'s fewest.
#[test]
fn a_crit_of_one_label_decodes() {
    let headers: GenericHeaders = cbor_static::from_slice(b"\xa1\x02\x81\x01").expect("decodes");
    assert_eq!(headers.crit.map(|labels| labels.len()), Some(1));
}

/// `key_ops : [+ (tstr / int)]`.
#[test]
fn empty_key_ops_are_out_of_range() {
    assert_eq!(
        cbor_static::from_slice::<Key>(b"\xa2\x01\x04\x04\x80").map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

/// `COSE_KeySet = [+ COSE_Key]`.
#[test]
fn an_empty_key_set_is_out_of_range() {
    assert_eq!(
        cbor_static::from_slice::<KeySet>(b"\x80").map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

/// Encoding refuses an empty `[+ COSE_Signature]` too.
#[test]
fn encoding_an_empty_signature_array_is_out_of_range() {
    let signed: Sign =
        cbor_static::from_slice(b"\x84\x40\xa0\xf6\x81\x83\x40\xa0\x40").expect("decodes");
    assert_eq!(
        encode(&Sign {
            signatures: heapless::Vec::new(),
            ..signed
        })
        .map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

/// `header_map = { Generic_Headers, * label => values }`: known labels are fields with integer
/// keys, and the wildcard is `other`; or the whole map is an order-keeping map of raw values.
#[test]
fn a_map_with_known_and_wildcard_entries_is_fields_and_other() {
    use cbor_static::RawEntry;

    let written = b"\xa2\x01\x26\x20\x01";
    let typed: GenericHeaders = cbor_static::from_slice(written).expect("decodes");
    assert_eq!(typed.alg, Some(Label::int(-7)));
    assert_eq!(
        typed
            .other
            .iter()
            .map(|RawEntry { key, value }| (key.as_bytes(), value.as_bytes()))
            .collect::<Vec<_>>(),
        [(b"\x20".as_slice(), b"\x01".as_slice())]
    );
    assert_eq!(
        reencode::<HeaderMap>(written).as_deref(),
        Ok(written.as_slice())
    );
}

/// `Generic_Headers` spliced into `header_map`: a group spliced into a map is a flattened
/// struct.
#[test]
fn a_group_spliced_into_a_map_is_a_flattened_struct() {
    #[derive(Cbor, Debug, PartialEq)]
    struct Generic {
        #[cbor(key = 1)]
        alg: i32,
    }
    #[derive(Cbor, Debug, PartialEq)]
    struct Map {
        #[serde(flatten)]
        generic: Generic,
        #[cbor(key = 4)]
        kid: u8,
    }
    let written = b"\xa2\x01\x26\x04\x01";
    assert_eq!(
        cbor_static::from_slice::<Map>(written),
        Ok(Map {
            generic: Generic { alg: -7 },
            kid: 1
        })
    );
    assert_eq!(reencode::<Map>(written).as_deref(), Ok(written.as_slice()));
}

/// `? ( 5 => bstr // 6 => bstr )`, IV or Partial IV but not both: a flattened `Option` of a keyed
/// enum, whose variants' keys are entries of the header map.
#[test]
fn a_group_choice_is_a_flattened_enum() {
    use cbor_static_conformance::cose::Iv;

    assert_eq!(
        cbor_static::from_slice::<GenericHeaders>(b"\xa1\x05\x41\x00").map(|headers| headers.iv),
        Ok(Some(Iv::Full(b"\x00")))
    );
}

#[test]
fn a_group_choice_absent_is_none() {
    assert_eq!(
        cbor_static::from_slice::<GenericHeaders>(b"\xa0").map(|headers| headers.iv),
        Ok(None)
    );
}

#[test]
fn a_group_choice_refuses_both_of_its_keys() {
    assert_eq!(
        cbor_static::from_slice::<GenericHeaders>(b"\xa2\x05\x40\x06\x40").map_err(|e| e.kind),
        Err(ErrorKind::DuplicateKey)
    );
}

/// `empty_or_serialized_map = bstr .cbor header_map / bstr .size 0`: a `Wrapped` option, whose
/// empty byte string is `None`. A signature covers the bytes as written, though, and a decoded map
/// re-encodes minimally, so `Protected` is `Verbatim`: the map typed beside the bytes as written.
type SerializedMap<'a> = Wrapped<Option<HeaderMap<'a>>>;

#[test]
fn an_empty_byte_string_is_no_serialized_map() {
    assert_eq!(
        cbor_static::from_slice::<SerializedMap>(b"\x40").map(|map| map.0.is_none()),
        Ok(true)
    );
}

#[test]
fn a_serialized_map_is_a_wrapped_option() {
    assert_eq!(
        cbor_static::from_slice::<SerializedMap>(b"\x43\xa1\x01\x26")
            .map(|map| map.0.map(|headers| headers.len())),
        Ok(Some(1))
    );
}

#[test]
fn a_non_minimal_serialized_map_re_encodes_minimally() {
    assert_eq!(
        reencode::<SerializedMap>(b"\x44\xa1\x18\x01\x26").as_deref(),
        Ok(b"\x43\xa1\x01\x26".as_slice())
    );
}

#[test]
fn a_protected_header_keeps_a_non_minimal_map_as_written() {
    assert_eq!(
        reencode::<Protected>(b"\x44\xa1\x18\x01\x26").as_deref(),
        Ok(b"\x44\xa1\x18\x01\x26".as_slice())
    );
}

#[test]
fn a_protected_header_is_typed_beside_its_bytes() {
    let protected: Protected = cbor_static::from_slice(b"\x43\xa1\x01\x26").expect("decodes");
    let map = protected.0.expect("a map");
    assert_eq!(
        (map.value().len(), map.bytes()),
        (1, b"\xa1\x01\x26".as_slice())
    );
}

/// A Sign1 whose protected header is `protected` re-encodes with its protected header as `kept`.
fn a_sign1_keeps_its_protected_header(protected: &[u8], kept: &[u8]) {
    let written = [b"\x84".as_slice(), protected, b"\xa0\x41\x00\x40"].concat();
    let sign1: Sign1 = cbor_static::from_slice(&written).expect("decodes");
    assert_eq!(
        encode(&sign1).as_deref(),
        Ok([b"\x84".as_slice(), kept, b"\xa0\x41\x00\x40"]
            .concat()
            .as_slice())
    );
}

#[test]
fn an_empty_protected_header_re_encodes_as_itself() {
    a_sign1_keeps_its_protected_header(b"\x40", b"\x40");
}

#[test]
fn an_empty_protected_map_re_encodes_as_itself() {
    a_sign1_keeps_its_protected_header(b"\x41\xa0", b"\x41\xa0");
}

#[test]
fn a_non_minimal_protected_map_re_encodes_as_itself() {
    a_sign1_keeps_its_protected_header(b"\x44\xa1\x18\x01\x26", b"\x44\xa1\x18\x01\x26");
}

/// The byte string's head is the shortest in the deterministic structures a signature is computed
/// over, so only the map inside is kept as written.
#[test]
fn a_long_protected_head_is_written_shortest_around_the_map_as_written() {
    a_sign1_keeps_its_protected_header(b"\x58\x04\xa1\x18\x01\x26", b"\x44\xa1\x18\x01\x26");
}

#[test]
fn a_sig_structure_from_a_long_protected_head_carries_the_signed_bytes() {
    let sign1: Sign1 =
        cbor_static::from_slice(b"\x84\x58\x04\xa1\x18\x01\x26\xa0\x41\x00\x40").expect("decodes");
    let structure = SigStructure {
        context: cbor_static_conformance::cose::SigContext::Signature1,
        body_protected: sign1.headers.protected,
        sign_protected: None,
        external_aad: b"",
        payload: b"\x00",
    };
    assert_eq!(
        encode(&structure).as_deref(),
        Ok(b"\x84\x6aSignature1\x44\xa1\x18\x01\x26\x40\x41\x00".as_slice())
    );
}

#[test]
fn a_protected_header_nests_two_decoders() {
    assert_eq!(<Protected as cbor_static::Decode>::NESTED_DECODERS, 2);
}

/// A `Sig_structure` built from a decoded message carries the protected bytes the signer signed,
/// however they were written.
#[test]
fn a_sig_structure_built_from_a_message_carries_its_signed_bytes() {
    let sign1: Sign1 =
        cbor_static::from_slice(b"\x84\x44\xa1\x18\x01\x26\xa0\x41\x00\x40").expect("decodes");
    let structure = SigStructure {
        context: cbor_static_conformance::cose::SigContext::Signature1,
        body_protected: sign1.headers.protected,
        sign_protected: None,
        external_aad: b"",
        payload: b"\x00",
    };
    assert_eq!(
        encode(&structure).as_deref(),
        Ok(b"\x84\x6aSignature1\x44\xa1\x18\x01\x26\x40\x41\x00".as_slice())
    );
}

/// The typed header map holds `ENTRIES` labels; a protected header with more fails the message
/// out of range, as a full heapless map does anywhere.
#[test]
fn a_protected_header_with_more_labels_than_the_map_holds_fails_the_message() {
    let labels = (0u8..9).flat_map(|label| [label, 0]);
    let map = [0xa9].into_iter().chain(labels).collect::<Vec<u8>>();
    let written = [b"\x84\x53".as_slice(), &map, b"\xa0\xf6\x40"].concat();
    assert_eq!(
        cbor_static::from_slice::<Sign1>(&written)
            .map(|_| ())
            .map_err(|e| e.kind),
        Err(ErrorKind::OutOfRange)
    );
}

#[test]
fn a_protected_byte_string_that_holds_no_map_is_a_type_mismatch() {
    assert_eq!(
        cbor_static::from_slice::<Protected>(b"\x41\x01").map_err(|e| e.kind),
        Err(ErrorKind::TypeMismatch)
    );
}

/// `COSE_Key = { 1 => tstr / int, ? 2 => bstr, ..., * label => values }`: required and optional
/// integer-keyed fields with a wildcard.
#[test]
fn a_map_of_required_optional_and_wildcard_entries() {
    let key: Key = cbor_static::from_slice(b"\xa2\x01\x04\x20\x01").expect("decodes");
    assert_eq!(
        (key.kty, key.kid, key.parameters.len()),
        (Label::int(4), None, 1)
    );
    assert_eq!(
        cbor_static::from_slice::<Key>(b"\xa1\x02\x40").map_err(|e| e.kind),
        Err(ErrorKind::MissingField)
    );
}

/// `COSE_KeySet = [+ COSE_Key]`: a homogeneous array is a bounded vector.
#[test]
fn a_homogeneous_array_is_a_bounded_vector() {
    let set: KeySet = cbor_static::from_slice(b"\x81\xa1\x01\x04").expect("decodes");
    assert_eq!(set.0.len(), 1);
}

/// `int`: CBOR integers span -2^64 to 2^64-1, and an integer label is an `Int`, which holds them
/// all.
#[test]
fn an_integer_label_spans_cddl_int_upward() {
    use cbor_static::Int;

    assert_eq!(
        cbor_static::from_slice::<Label>(b"\x1b\xff\xff\xff\xff\xff\xff\xff\xff"),
        Ok(Label::Int(Int::Unsigned(u64::MAX)))
    );
}

/// `int`'s smallest value, -2^64, is an integer label too.
#[test]
fn an_integer_label_spans_cddl_int_downward() {
    use cbor_static::Int;

    assert_eq!(
        cbor_static::from_slice::<Label>(b"\x3b\xff\xff\xff\xff\xff\xff\xff\xff"),
        Ok(Label::Int(Int::Negative(u64::MAX)))
    );
}

/// `int` is no bignum: a tag 2 or 3 label is not an integer label.
#[test]
fn a_bignum_label_is_not_an_integer_label() {
    assert_eq!(
        cbor_static::from_slice::<Label>(b"\xc2\x41\x01").map_err(|e| e.kind),
        Err(ErrorKind::TypeMismatch)
    );
}

/// `values = any`: an unconstrained item is kept raw and written back verbatim.
#[test]
fn any_is_a_raw_item() {
    let map: HeaderMap = cbor_static::from_slice(b"\xa1\x21\x82\x19\x01\x00\x80").expect("decodes");
    assert_eq!(
        map.get(&Label::int(-2)).map(RawCbor::as_bytes),
        Some(b"\x82\x19\x01\x00\x80".as_slice())
    );
}

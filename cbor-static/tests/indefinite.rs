//! The indefinite-length twins: every map and array the output holds is indefinite-length, the
//! value decodes back, and byte strings' contents are left as they are.

use cbor_static::ErrorKind;

/// `value`'s indefinite-length encoding, which decodes back to `value`, and which a vector holds
/// in exactly its length.
fn indefinite<T>(value: &T) -> Vec<u8>
where
    T: cbor_static::Encode + for<'de> cbor_static::Decode<'de> + PartialEq + core::fmt::Debug,
{
    let mut out = [0u8; 64];
    let len = cbor_static::to_slice_indefinite(value, &mut out).expect("encodes");
    assert_eq!(
        cbor_static::from_slice::<T>(&out[..len]).as_ref(),
        Ok(value)
    );
    #[cfg(feature = "alloc")]
    assert_eq!(
        cbor_static::to_vec_indefinite(value).map(|vec| (vec.capacity(), vec)),
        Ok((len, out[..len].to_vec()))
    );
    out[..len].to_vec()
}

#[cfg(feature = "alloc")]
#[test]
fn a_vector_holds_an_indefinite_encoding_longer_than_its_counting_scratch() {
    let value = [[7u8; 40]; 3];
    let encoded = cbor_static::to_vec_indefinite(&value).expect("encodes");
    assert_eq!((encoded.len(), encoded.capacity()), (128, 128));
    assert_eq!(
        cbor_static::from_slice::<[[u8; 40]; 3]>(&encoded),
        Ok(value)
    );
}

#[derive(cbor_static::Cbor, Clone, Copy, Debug, PartialEq)]
struct Group {
    group: u8,
    rc: u8,
}

#[derive(cbor_static::Cbor, Debug, PartialEq)]
#[serde(tag = "t")]
enum Internal {
    B { y: [u8; 2] },
}

#[derive(cbor_static::Cbor, Debug, PartialEq)]
#[serde(tag = "t", content = "c")]
enum Adjacent {
    B(Group),
}

#[derive(cbor_static::Cbor, Debug, PartialEq)]
enum External {
    A([[u8; 1]; 2]),
    C,
}

#[derive(cbor_static::Cbor, Debug, PartialEq)]
struct Flat {
    a: u8,
    #[serde(flatten)]
    g: Group,
}

#[derive(cbor_static::Cbor, Debug, PartialEq)]
#[cbor(length_first)]
struct Ordered {
    group: u8,
    rc: u8,
}

#[test]
fn a_map_in_a_map_closes_each_with_a_break() {
    #[derive(cbor_static::Cbor, Debug, PartialEq)]
    struct Err {
        err: Group,
    }

    assert_eq!(
        indefinite(&Err {
            err: Group { group: 0, rc: 2 }
        }),
        b"\xbf\x63err\xbf\x65group\x00\x62rc\x02\xff\xff"
    );
}

#[test]
fn an_empty_array_opens_and_closes_at_once() {
    assert_eq!(
        indefinite(&([[0u8; 0]; 2], 'a')),
        b"\x9f\x9f\x9f\xff\x9f\xff\xff\x61a\xff"
    );
}

#[test]
fn an_internally_tagged_variant_is_one_map() {
    assert_eq!(
        indefinite(&Internal::B { y: [1, 2] }),
        b"\xbf\x61t\x61B\x61y\x9f\x01\x02\xff\xff"
    );
}

#[test]
fn an_adjacently_tagged_variant_closes_its_content_then_itself() {
    assert_eq!(
        indefinite(&Adjacent::B(Group { group: 1, rc: 2 })),
        b"\xbf\x61t\x61B\x61c\xbf\x65group\x01\x62rc\x02\xff\xff"
    );
}

#[test]
fn an_externally_tagged_variant_is_a_map_and_a_unit_one_its_name() {
    assert_eq!(
        indefinite(&[External::A([[1], [2]]), External::C]),
        b"\x9f\xbf\x61A\x9f\x9f\x01\xff\x9f\x02\xff\xff\xff\x61C\xff"
    );
}

#[test]
fn a_flattened_struct_joins_its_parents_map() {
    assert_eq!(
        indefinite(&Flat {
            a: 1,
            g: Group { group: 1, rc: 2 }
        }),
        b"\xbf\x61a\x01\x65group\x01\x62rc\x02\xff"
    );
}

#[test]
fn nested_options_write_their_arrays_and_nulls() {
    assert_eq!(
        indefinite(&Some(Some([Some([1u8]), None]))),
        b"\x9f\x9f\x01\xff\xf6\xff"
    );
}

#[test]
fn a_length_first_map_keeps_its_order() {
    assert_eq!(
        indefinite(&Ordered { group: 0, rc: 2 }),
        b"\xbf\x62rc\x02\x65group\x00\xff"
    );
}

#[cfg(feature = "heapless")]
#[test]
fn a_linear_map_of_arrays() {
    let mut map = heapless::LinearMap::<u8, [u8; 1], 2>::new();
    map.insert(1, [2]).expect("fits");
    assert_eq!(indefinite(&map), b"\xbf\x01\x9f\x02\xff\xff");
}

#[cfg(feature = "alloc")]
#[test]
fn vecs_of_vecs() {
    assert_eq!(
        indefinite(&vec![vec![vec![1u8]], vec![]]),
        b"\x9f\x9f\x9f\x01\xff\xff\x9f\xff\xff"
    );
}

#[test]
fn a_raw_items_arrays_are_re_formed() {
    use cbor_static::RawCbor;

    let raw: RawCbor = cbor_static::from_slice(b"\x82\x01\x81\x02").expect("decodes");
    let mut out = [0u8; 16];
    let len = cbor_static::to_slice_indefinite(&raw, &mut out).expect("encodes");
    assert_eq!(&out[..len], b"\x9f\x01\x9f\x02\xff\xff");
}

#[test]
fn an_array_views_array_is_re_formed() {
    use cbor_static::ArrayRef;

    let view: ArrayRef<u8> = cbor_static::from_slice(b"\x82\x01\x02").expect("decodes");
    let mut out = [0u8; 16];
    let len = cbor_static::to_slice_indefinite(&view, &mut out).expect("encodes");
    assert_eq!(&out[..len], b"\x9f\x01\x02\xff");
}

#[test]
fn a_map_views_map_is_re_formed() {
    use cbor_static::MapRef;

    let view: MapRef<u8, u8> = cbor_static::from_slice(b"\xa1\x01\x02").expect("decodes");
    let mut out = [0u8; 16];
    let len = cbor_static::to_slice_indefinite(&view, &mut out).expect("encodes");
    assert_eq!(&out[..len], b"\xbf\x01\x02\xff");
}

#[cfg(feature = "heapless")]
#[test]
fn a_raw_entrys_value_is_re_formed() {
    #[derive(cbor_static::Cbor, Debug, PartialEq)]
    struct Open<'a> {
        a: u8,
        #[cbor(other)]
        other: heapless::Vec<cbor_static::RawEntry<'a>, 1>,
    }

    let open: Open = cbor_static::from_slice(b"\xa2\x61a\x01\x61b\x81\x02").expect("decodes");
    let mut out = [0u8; 16];
    let len = cbor_static::to_slice_indefinite(&open, &mut out).expect("encodes");
    assert_eq!(&out[..len], b"\xbf\x61a\x01\x61b\x9f\x02\xff\xff");
}

#[test]
fn a_wrapped_values_bytes_stay_definite() {
    use cbor_static::Wrapped;

    assert_eq!(
        indefinite(&(Wrapped([1u8, 2]), [3u8])),
        b"\x9f\x43\x82\x01\x02\x9f\x03\xff\xff"
    );
}

#[test]
fn an_embedded_values_bytes_stay_definite() {
    assert_eq!(
        indefinite(&cbor_static::Embedded([1u8])),
        b"\xd8\x18\x42\x81\x01"
    );
}

#[test]
fn a_buffer_one_byte_short_is_too_small_at_its_length() {
    assert_eq!(
        cbor_static::to_slice_indefinite(&[[1u8]], &mut [0u8; 4]).map_err(|e| (e.kind, e.offset)),
        Err((ErrorKind::BufferTooSmall, 4))
    );
}

#[test]
fn an_encode_error_is_reported_at_the_bytes_written_before_it() {
    #[derive(cbor_static::Cbor, Debug, PartialEq)]
    struct Short<'a> {
        #[cbor(max_len = 1)]
        name: &'a str,
    }

    let shorts: [Short; 25] = core::array::from_fn(|at| Short {
        name: if at < 24 { "a" } else { "ab" },
    });
    assert_eq!(
        cbor_static::to_slice_indefinite(&shorts, &mut [0u8; 256]).map_err(|e| (e.kind, e.offset)),
        Err((ErrorKind::LimitExceeded, 1 + 24 * 9 + 1 + 5))
    );
    assert_eq!(
        cbor_static::to_slice(&shorts, &mut [0u8; 256]).map_err(|e| (e.kind, e.offset)),
        Err((ErrorKind::LimitExceeded, 2 + 24 * 8 + 1 + 5))
    );
}

#[cfg(feature = "embedded-io")]
#[test]
fn a_writer_takes_the_encoding_a_byte_at_a_time() {
    let mut out = [0u8; 64];
    let value = [Group { group: 1, rc: 2 }; 2];
    let written = cbor_static::embedded_io::to_writer_indefinite(
        &value,
        &mut out.as_mut_slice(),
        &mut [0u8; 1],
    )
    .ok();
    assert_eq!(
        written.map(|len| out[..len].to_vec()),
        Some(indefinite(&value))
    );
}

#[cfg(feature = "std")]
#[test]
fn a_std_writer_takes_the_whole_encoding() {
    let mut out = Vec::new();
    let value = [Group { group: 1, rc: 2 }; 2];
    let written = cbor_static::io::to_writer_indefinite(&value, &mut out).ok();
    assert_eq!(written, Some(out.len()));
    assert_eq!(out, indefinite(&value));
}

#[cfg(feature = "embedded-io")]
#[test]
fn an_empty_scratch_buffer_is_too_small() {
    let mut out = [0u8; 4];
    assert!(matches!(
        cbor_static::embedded_io::to_writer_indefinite(&[1u8], &mut out.as_mut_slice(), &mut []),
        Err(cbor_static::IoError::Cbor(e)) if e.kind == ErrorKind::BufferTooSmall
    ));
}

/// An array whose count says which optional elements are present refuses indefinite-length input,
/// its own indefinite-length form included (#123).
#[test]
fn a_counted_arrays_own_indefinite_form_is_unsupported() {
    #[derive(cbor_static::Cbor, Debug, PartialEq)]
    #[cbor(array)]
    struct Counted {
        label: u8,
        #[serde(skip_serializing_if = "Option::is_none")]
        value: Option<u8>,
    }

    let mut out = [0u8; 8];
    let len = cbor_static::to_slice_indefinite(
        &Counted {
            label: 0,
            value: None,
        },
        &mut out,
    )
    .expect("encodes");
    assert_eq!(&out[..len], b"\x9f\x00\xff");
    assert_eq!(
        cbor_static::from_slice::<Counted>(&out[..len]).map_err(|e| e.kind),
        Err(ErrorKind::Unsupported)
    );
}

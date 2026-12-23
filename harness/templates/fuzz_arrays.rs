use super::{Deserialize, Serialize};

/// Arrays of a fixed length and of any, among a map's entries.
#[derive(cbor_static::Cbor, Serialize, Deserialize)]
pub struct Arrays {
    pair: (u8, Option<u8>),
    fixed: [u8; 2],
    list: Vec<u8>,
}

/// Arrays of two elements and of other lengths, each on its own and as every field of [`Arrays`]: the
/// generated messages hold none.
pub fn seeds() -> Vec<(String, Vec<u8>)> {
    let lengths: [(&str, &[u8]); 11] = [
        ("whole", WHOLE),
        ("whole_indefinite", b"\x9f\x01\x02\xff"),
        ("holding_a_pair", b"\x81\x82\x01\x81\x02"),
        ("short", b"\x81\x01"),
        ("short_indefinite", b"\x9f\x01\xff"),
        ("long", b"\x83\x01\x02\x03"),
        ("long_indefinite", b"\x9f\x01\x02\x03\xff"),
        ("long_cut_short", b"\x83\x01"),
        ("counted_2_64_minus_2", b"\x9b\xff\xff\xff\xff\xff\xff\xff\xfe"),
        ("counted_2_64_minus_2_holding_three", b"\x9b\xff\xff\xff\xff\xff\xff\xff\xfe\x83"),
        ("counted_2_64_minus_1", b"\x9b\xff\xff\xff\xff\xff\xff\xff\xff"),
    ];
    lengths
        .iter()
        .flat_map(|&(length, array)| {
            [
                (length.to_owned(), array.to_vec()),
                (format!("pair_{length}"), arrays(array, WHOLE, WHOLE)),
                (format!("fixed_{length}"), arrays(WHOLE, array, WHOLE)),
                (format!("list_{length}"), arrays(WHOLE, WHOLE, array)),
            ]
        })
        .collect()
}

const WHOLE: &[u8] = b"\x82\x01\x02";

fn arrays(pair: &[u8], fixed: &[u8], list: &[u8]) -> Vec<u8> {
    [b"\xa3\x64pair", pair, b"\x65fixed", fixed, b"\x64list", list].concat()
}

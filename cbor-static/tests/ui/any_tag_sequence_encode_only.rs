use cbor_static::{AnyTag, Tagged};

#[derive(cbor_static::Encode)]
#[cbor(sequence)]
struct Stamped {
    first: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    stamp: Option<Tagged<1, u8>>,
    other: AnyTag<u8>,
}

fn main() {
    let stamped = Stamped {
        first: 0,
        stamp: None,
        other: AnyTag::new(7, 0),
    };
    let _ = cbor_static::to_sequence(&stamped, &mut [0u8; 8]);
}

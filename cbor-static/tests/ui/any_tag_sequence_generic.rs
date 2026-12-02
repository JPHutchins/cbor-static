use cbor_static::{AnyTag, Tagged};

#[derive(cbor_static::Cbor)]
#[cbor(sequence)]
struct Stamped<T> {
    first: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    stamp: Option<Tagged<1, T>>,
    other: AnyTag<T>,
}

fn main() {
    let stamped = Stamped {
        first: 0,
        stamp: None,
        other: AnyTag::new(7, 0u8),
    };
    let _ = cbor_static::to_sequence(&stamped, &mut [0u8; 8]);
}

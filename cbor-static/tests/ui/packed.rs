#[derive(cbor_static::Cbor)]
#[repr(C, packed)]
struct Second {
    a: u8,
    b: u32,
}

#[derive(cbor_static::Cbor)]
#[repr(C, packed(2))]
struct AlignedOffsets {
    b: u32,
    a: u8,
}

#[derive(cbor_static::Encode)]
#[repr(packed)]
struct EncodeOnly {
    b: u32,
}

#[derive(cbor_static::Decode)]
#[repr(C, packed)]
struct SkippedDecodeOnly {
    a: u8,
    #[serde(skip)]
    b: u32,
}

#[derive(cbor_static::Cbor)]
#[repr(C, packed)]
struct Generic<T> {
    a: u8,
    b: T,
}

#[derive(cbor_static::Cbor)]
#[cbor(array, streaming)]
#[repr(C, packed)]
struct Streamed<'a> {
    a: u8,
    b: &'a str,
}

#[derive(cbor_static::Cbor)]
#[cbor(streaming)]
#[repr(packed)]
struct Newtype(u32);

#[derive(cbor_static::Cbor)]
#[repr(C, packed)]
struct GenericLength<const N: usize> {
    a: u8,
    b: [u8; N],
}

macro_rules! packed {
    ($(#[$repr:meta])* $name:ident, $ty:ty) => {
        #[derive(cbor_static::Cbor)]
        $(#[$repr])*
        struct $name {
            a: u8,
            b: $ty,
        }
    };
}

packed!(#[cfg_attr(all(), repr(C, packed))] FromMacro, u32);

fn main() {}

use cbor_static::ArrayRef;

fn views(input: &[u8]) -> ArrayRef<'_, &'static str> {
    cbor_static::from_slice(input).unwrap()
}

fn main() {
    views(b"\x80");
}

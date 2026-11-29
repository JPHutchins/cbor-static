#[derive(cbor_static::Cbor)]
struct Suites<'a> {
    #[cbor(min_len = 1, min_len = 2)]
    ids: &'a [u8],
}

fn main() {}

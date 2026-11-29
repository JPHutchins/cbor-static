#[derive(cbor_static::Cbor)]
struct Suites<'a> {
    #[cbor(default, min_len = 2)]
    ids: &'a [u8],
}

fn main() {}

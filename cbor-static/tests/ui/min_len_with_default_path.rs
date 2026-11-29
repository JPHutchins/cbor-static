fn two() -> &'static [u8] {
    &[6, 2]
}

#[derive(cbor_static::Cbor)]
struct Suites<'a> {
    #[cbor(default = "two", min_len = 2)]
    ids: &'a [u8],
}

fn main() {}

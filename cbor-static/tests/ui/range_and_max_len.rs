#[derive(cbor_static::Cbor)]
struct Name<'a> {
    #[cbor(max_len = 4, literal = "mode")]
    name: &'a str,
}

fn main() {}

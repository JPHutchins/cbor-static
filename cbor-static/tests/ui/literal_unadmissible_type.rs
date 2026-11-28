#[derive(cbor_static::Cbor)]
struct Initial {
    #[cbor(literal = 'a')]
    initial: char,
}

fn main() {}

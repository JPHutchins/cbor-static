use cbor_static::Skipped;

#[derive(cbor_static::Cbor)]
struct Header {
    #[cbor(other, min_len = 1)]
    unknown: Skipped,
}

fn main() {}

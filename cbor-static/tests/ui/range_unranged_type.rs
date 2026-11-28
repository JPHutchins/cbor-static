#[derive(cbor_static::Cbor)]
struct Reading {
    #[cbor(range = 0.0..=1.0)]
    level: f64,
}

#[derive(cbor_static::Cbor)]
struct Flag {
    #[cbor(range = false..=true)]
    on: bool,
}

fn main() {}

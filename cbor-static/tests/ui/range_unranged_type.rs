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

#[derive(cbor_static::Cbor)]
struct Letter {
    #[cbor(range = 'a'..='z')]
    letter: char,
}

#[derive(cbor_static::Cbor)]
struct Whole {
    #[cbor(range = 1..=5)]
    level: f32,
}

fn main() {}

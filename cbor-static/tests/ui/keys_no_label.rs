#[derive(Clone, Copy)]
enum Label {
    Alg = 1,
}

#[derive(cbor_static::Cbor)]
#[cbor(keys = Label)]
struct Digit {
    _1: u8,
}

#[derive(cbor_static::Cbor)]
#[cbor(keys = Label)]
struct Underscores {
    __: u8,
}

#[derive(cbor_static::Cbor)]
#[cbor(keys = Label)]
struct Keyword {
    self_: u8,
}

fn main() {}

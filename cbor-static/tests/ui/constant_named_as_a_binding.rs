const __value: &str = "x";

#[derive(cbor_static::Encode)]
enum Newtype<'a> {
    Text(&'a str),
}

#[derive(cbor_static::Encode)]
enum Struct<'a> {
    Text { text: &'a str },
}

#[derive(cbor_static::Encode)]
#[cbor(deterministic)]
enum Deterministic<'a> {
    Text { b: &'a str },
}

mod keyed {
    const __field: u8 = 0;

    #[derive(cbor_static::Decode)]
    struct Keyed {
        #[cbor(key = 1)]
        a: u8,
    }
}

fn main() {}

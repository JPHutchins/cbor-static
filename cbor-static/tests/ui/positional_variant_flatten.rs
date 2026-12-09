#[derive(cbor_static::Cbor)]
#[cbor(array)]
struct Header {
    alg: u8,
}

#[derive(cbor_static::Cbor)]
#[cbor(index)]
enum Message {
    #[cbor(array)]
    Signed {
        #[serde(flatten)]
        header: Header,
        sig: u8,
    },
}

fn main() {}

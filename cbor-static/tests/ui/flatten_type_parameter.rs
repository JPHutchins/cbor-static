#[derive(cbor_static::Cbor)]
struct Envelope<T> {
    id: u8,
    #[cbor(flatten)]
    body: T,
}

macro_rules! envelope {
    ($body:ty) => {
        #[derive(cbor_static::Cbor)]
        struct Grouped<T> {
            id: u8,
            #[cbor(flatten)]
            body: $body,
        }
    };
}

envelope!(T);

fn main() {}

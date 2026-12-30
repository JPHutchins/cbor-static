use cbor_static::ArrayRef;

type Children<'a, T> = ArrayRef<'a, T>;

#[derive(cbor_static::Cbor)]
struct Node<'a, T> {
    value: T,
    children: Children<'a, Node<'a, T>>,
}

fn main() {
    let _ = cbor_static::from_slice::<Node<u8>>(b"\xa0");
}

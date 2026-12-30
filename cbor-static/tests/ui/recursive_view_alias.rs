use cbor_static::ArrayRef;

type Children<'a, T> = ArrayRef<'a, T>;

#[derive(cbor_static::Cbor)]
struct Node<'a> {
    value: u32,
    children: Children<'a, Node<'a>>,
}

fn main() {}

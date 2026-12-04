use cbor_static::ArrayRef;

#[derive(cbor_static::Cbor)]
struct Node<'a> {
    value: u32,
    children: ArrayRef<'a, self::Node<'a>>,
}

fn main() {}

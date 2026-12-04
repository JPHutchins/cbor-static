use cbor_static::{ArrayRef, Wrapped};

#[derive(cbor_static::Cbor)]
struct Node<'a> {
    value: u32,
    children: ArrayRef<'a, Wrapped<Node<'a>>>,
}

fn main() {}

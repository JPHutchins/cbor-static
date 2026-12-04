use cbor_static::{ArrayRef, Embedded};

#[derive(cbor_static::Cbor)]
struct Node<'a> {
    value: u32,
    children: ArrayRef<'a, Embedded<Node<'a>>>,
}

fn main() {}

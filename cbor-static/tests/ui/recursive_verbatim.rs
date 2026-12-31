use cbor_static::{ArrayRef, Verbatim};

#[derive(cbor_static::Cbor)]
struct Node<'a> {
    value: u32,
    children: ArrayRef<'a, Verbatim<'a, Node<'a>>>,
}

fn main() {}

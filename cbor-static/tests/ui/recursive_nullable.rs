use cbor_static::{ArrayRef, Nullable};

#[derive(cbor_static::Cbor)]
struct Node<'a> {
    value: u32,
    children: ArrayRef<'a, Nullable<Node<'a>>>,
}

fn main() {}

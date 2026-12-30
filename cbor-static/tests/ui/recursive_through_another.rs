#[derive(cbor_static::Cbor)]
struct Tree {
    branches: Vec<Branch>,
}

#[derive(cbor_static::Cbor)]
struct Branch {
    tree: Option<Box<Tree>>,
}

fn main() {}

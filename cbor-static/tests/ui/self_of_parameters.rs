extern crate alloc;

#[derive(cbor_static::Cbor)]
struct Limited<T> {
    a: T,
    #[cbor(max_len = Self::LEN)]
    b: alloc::vec::Vec<u8>,
}

impl<T> Limited<T> {
    const LEN: usize = 3;
}

#[derive(cbor_static::Cbor)]
struct Ranged<T> {
    a: T,
    #[cbor(range = Self::LEAST..=9)]
    b: u8,
}

impl<T> Ranged<T> {
    const LEAST: u8 = 3;
}

fn main() {}

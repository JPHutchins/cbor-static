#![allow(dead_code, clippy::all)]
mod common;

#[derive(cbor_static::Cbor, Debug)]
#[cbor(array)]
pub struct Inner<'a> {
    a: u32,
    b: &'a str,
}

#[derive(cbor_static::Cbor, Debug)]
#[cbor(array)]
pub struct Outer<'a> {
    x: bool,
    inner: Inner<'a>,
    opt: Option<Inner<'a>>,
    s: Option<&'a str>,
}

#[derive(cbor_static::Cbor, Debug)]
pub struct Pair<'a>(u32, Option<&'a str>, Inner<'a>);

#[derive(cbor_static::Cbor, Debug)]
#[cbor(array)]
pub struct Deep<'a> {
    pair: Pair<'a>,
    outer: Option<Outer<'a>>,
    n: Option<i64>,
}

fn inner() -> Inner<'static> {
    Inner { a: 70000, b: "héllo" }
}

fn outer(some: bool) -> Outer<'static> {
    Outer { x: true, inner: inner(), opt: some.then(inner), s: some.then_some("ok") }
}

#[test]
fn outer_struct() {
    let values = [outer(true), outer(false)];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Array, |bytes: &[u8]| common::same::<Outer>(bytes));
}

#[test]
fn tuple_struct() {
    let values = [Pair(1, Some("x"), inner()), Pair(u32::MAX, None, inner())];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Array, |bytes: &[u8]| common::same::<Pair>(bytes));
}

#[test]
fn deep() {
    let values = [
        Deep { pair: Pair(1, Some("x"), inner()), outer: Some(outer(true)), n: Some(-5) },
        Deep { pair: Pair(2, None, inner()), outer: None, n: None },
        Deep { pair: Pair(3, None, inner()), outer: Some(outer(false)), n: None },
    ];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Array, |bytes: &[u8]| common::same::<Deep>(bytes));
}

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Pair {
    a: u16,
    b: bool,
}

#[derive(Clone, Copy)]
pub enum Label {
    Alg = 1,
    Crv = -1,
    Kid = 4,
}

#[derive(cbor_static::Cbor)]
#[cbor(keys = Label)]
pub struct Labelled<'a> {
    alg: i32,
    crv: Option<u32>,
    kid: &'a [u8],
}

#[derive(cbor_static::Cbor)]
#[cbor(deny_unknown_fields)]
pub struct Denied {
    #[cbor(key = 0)]
    id: u32,
    #[cbor(key = 1, default, skip_serializing_if = "Option::is_none")]
    rc: Option<i32>,
}

#[derive(cbor_static::Cbor)]
#[cbor(index)]
pub enum Kind {
    A,
    B(u32),
    C {
        #[cbor(key = 0)]
        x: u32,
        #[cbor(key = 1)]
        y: bool,
    },
}

#[derive(cbor_static::Cbor)]
pub struct Message<'a> {
    #[cbor(key = 0)]
    off: u32,
    #[cbor(key = 1)]
    len: u64,
    #[cbor(key = 2)]
    rsn: i32,
    #[cbor(key = 3)]
    ok: bool,
    #[cbor(key = 4)]
    name: &'a str,
    #[cbor(key = 5)]
    data: &'a [u8],
    #[cbor(key = 6, default, skip_serializing_if = "Option::is_none")]
    err: Option<u32>,
    #[cbor(key = 7)]
    pair: Pair,
    #[cbor(key = 8)]
    kind: Kind,
    #[cbor(key = -9, default = "nine")]
    nine: u8,
    #[cbor(skip)]
    cached: u8,
    #[cbor(key = 1000)]
    denied: Option<Denied>,
}

const fn nine() -> u8 {
    9
}

/// Each integer-keyed fixture's encodings, by name: seeds for the targets that read them.
pub fn seeds() -> Vec<(&'static str, Vec<u8>)> {
    let message = |kind, err, denied| Message {
        off: 70_000,
        len: u64::MAX,
        rsn: -3,
        ok: true,
        name: "probe",
        data: b"ab",
        err,
        pair: Pair { a: 1, b: false },
        kind,
        nine: 9,
        cached: 0,
        denied,
    };
    vec![
        ("labelled", encoded(&Labelled { alg: -7, crv: Some(1), kid: b"k" })),
        ("denied", encoded(&Denied { id: 5, rc: Some(-1) })),
        ("kind_c", encoded(&Kind::C { x: 3, y: true })),
        ("message_a", encoded(&message(Kind::A, None, None))),
        ("message_b", encoded(&message(Kind::B(2), Some(7), Some(Denied { id: 1, rc: None })))),
        ("message_c", encoded(&message(Kind::C { x: 1, y: false }, None, Some(Denied { id: 0, rc: Some(4) })))),
    ]
}

fn encoded<T: cbor_static::Encode>(value: &T) -> Vec<u8> {
    cbor_static::to_vec(value).expect("a fixture encodes")
}

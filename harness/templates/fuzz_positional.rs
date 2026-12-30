#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Point {
    x: u32,
    y: bool,
}

#[derive(cbor_static::Cbor)]
#[cbor(index)]
pub enum Index<'a> {
    Unit,
    Newtype(u32),
    Pair(u32, Option<u32>),
    Nested(Point),
    Struct { x: u32 },
    Empty(),
    #[cbor(array)]
    Span { lo: u32, hi: Option<u32> },
    Text(u8, &'a str),
}

#[derive(cbor_static::Cbor)]
#[cbor(index)]
pub enum Counted {
    Unit,
    #[cbor(array)]
    Signed {
        alg: u8,
        #[serde(skip_serializing_if = "Option::is_none")]
        kid: Option<u8>,
        sig: u8,
    },
}

#[derive(cbor_static::Cbor)]
#[repr(C, u8)]
#[cbor(index)]
pub enum Tabled {
    Unit,
    Pair(u16, u64),
    #[cbor(array)]
    Span { lo: u8, hi: Option<u32> },
}

#[derive(cbor_static::Cbor)]
pub enum External {
    Unit,
    Pair(u32, bool),
    #[cbor(array)]
    Span { lo: u32, hi: Option<u32> },
}

#[derive(cbor_static::Cbor)]
#[serde(untagged)]
pub enum Untagged {
    Int(u32),
    Pair(u32, bool),
}

#[derive(cbor_static::Cbor)]
#[cbor(array)]
pub struct Reading<'a> {
    id: u32,
    name: &'a str,
    point: Point,
    command: Command<'a>,
    tabled: Tabled,
    #[cbor(skip)]
    cached: u8,
    note: Option<&'a [u8]>,
}

#[derive(cbor_static::Cbor)]
#[cbor(index)]
pub enum Command<'a> {
    Unit,
    Newtype(u32),
    Pair(i64, Option<u32>),
    Nested(Point),
    Empty(),
    #[cbor(array)]
    Span { lo: u32, hi: Option<u32> },
    Text(u8, &'a str),
    Maybe(Option<Point>),
}

/// Each array-form fixture's encodings, by name: seeds for the targets that read them.
pub fn seeds() -> Vec<(&'static str, Vec<u8>)> {
    let point = || Point { x: 7, y: true };
    let reading = |command, note| Reading {
        id: 70_000,
        name: "probe",
        point: point(),
        command,
        tabled: Tabled::Pair(1, u64::MAX),
        cached: 0,
        note,
    };
    vec![
        ("point", encoded(&point())),
        ("index_newtype", encoded(&Index::Newtype(7))),
        ("index_nested", encoded(&Index::Nested(point()))),
        ("index_struct", encoded(&Index::Struct { x: 7 })),
        ("index_text", encoded(&Index::Text(3, "t"))),
        ("counted_signed", encoded(&Counted::Signed { alg: 1, kid: None, sig: 3 })),
        ("counted_signed_kid", encoded(&Counted::Signed { alg: 1, kid: Some(2), sig: 3 })),
        ("external_unit", encoded(&External::Unit)),
        ("external_pair", encoded(&External::Pair(7, true))),
        ("external_span", encoded(&External::Span { lo: 1, hi: None })),
        ("untagged_int", encoded(&Untagged::Int(7))),
        ("untagged_pair", encoded(&Untagged::Pair(7, true))),
        ("tabled_unit", encoded(&Tabled::Unit)),
        ("tabled_span", encoded(&Tabled::Span { lo: 1, hi: None })),
        ("command_unit", encoded(&Command::Unit)),
        ("command_pair", encoded(&Command::Pair(-1, None))),
        ("command_span", encoded(&Command::Span { lo: 1, hi: Some(2) })),
        ("command_maybe", encoded(&Command::Maybe(Some(point())))),
        ("reading_text", encoded(&reading(Command::Text(3, "t"), Some(&b"ab"[..])))),
        ("reading_empty", encoded(&reading(Command::Empty(), None))),
        ("reading_nested", encoded(&reading(Command::Nested(point()), None))),
    ]
}

fn encoded<T: cbor_static::Encode>(value: &T) -> Vec<u8> {
    cbor_static::to_vec(value).expect("a fixture encodes")
}

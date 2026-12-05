use std::fmt::Debug;

use cbor_static::__private::direct::{self, Direct};

#[derive(Clone, Copy)]
pub enum Form {
    Array,
    Integer,
}

const SPECIAL: [u8; 40] = [
    0x00, 0x01, 0x17, 0x18, 0x19, 0x1a, 0x1b, 0x1c, 0x1f, 0x20, 0x38, 0x3f, 0x40, 0x41, 0x58, 0x5f,
    0x60, 0x61, 0x78, 0x7f, 0x80, 0x81, 0x98, 0x9f, 0xa0, 0xa1, 0xb8, 0xbf, 0xc0, 0xc1, 0xd8, 0xf4,
    0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa, 0xfb, 0xff,
];

fn extras() -> Vec<Vec<u8>> {
    let mut extras: Vec<Vec<u8>> = [
        &b"\x00"[..],
        b"\x1b\x00\x00\x00\x00\x00\x00\x00\x05",
        b"\x3b\xff\xff\xff\xff\xff\xff\xff\xff",
        b"\x40",
        b"\x5f\x41\x00\xff",
        b"\x5f\x61\x00\xff",
        b"\x7f\x61\x61\xff",
        b"\x7f\x61\xc3\x61\xa9\xff",
        b"\x62\xc3\x28",
        b"\x80",
        b"\x9f\xff",
        b"\xa0",
        b"\xbf\xff",
        b"\xbf\x00\xff",
        b"\xc1\x00",
        b"\xd9\xd9\xf7\x00",
        b"\xf5",
        b"\xf7",
        b"\xf9\x3c\x00",
        b"\xfb\x3f\xf0\x00\x00\x00\x00\x00\x00",
        b"\xf8\x20",
        b"\xf8\x10",
        b"\x1c",
        b"\xff",
        b"\x5b\xff\xff\xff\xff\xff\xff\xff\xff",
        b"\x9b\xff\xff\xff\xff\xff\xff\xff\xff",
        b"\xbb\x7f\xff\xff\xff\xff\xff\xff\xff",
    ]
    .iter()
    .map(|e| e.to_vec())
    .collect();
    extras.push([vec![0x81; 300], vec![0x00]].concat());
    for depth in [63, 64, 65, 70] {
        extras.push([vec![0x9f; depth], vec![0xff; depth]].concat());
    }
    for saved in [7, 8, 9] {
        extras.push([b"\x82\x9f".repeat(saved), b"\xff\x00".repeat(saved)].concat());
    }
    extras
}

const KEYS: [&[u8]; 9] = [
    b"\x18\x64", b"\x38\x63", b"\x61\x78", b"\x41\x00", b"\x81\x00", b"\xf5", b"\xfa\x00\x00\x00\x00",
    b"\xc1\x01", b"\x3b\xff\xff\xff\xff\xff\xff\xff\xff",
];

pub fn encoded<T: cbor_static::Encode>(value: &T) -> Vec<u8> {
    let mut out = [0u8; 4096];
    let len = cbor_static::to_slice(value, &mut out).expect("the engine encodes the harness values");
    out[..len].to_vec()
}

pub fn same<'a, E, D>(bytes: &'a [u8]) -> Result<(), String>
where
    E: cbor_static::Decode<'a> + cbor_static::Encode + Debug,
    D: Direct<'a> + Debug,
{
    match (cbor_static::from_slice::<E>(bytes), direct::from_slice::<D>(bytes)) {
        (Ok(engine), Ok(direct)) => {
            let (e, d) = (format!("{engine:?}"), format!("{direct:?}"));
            if e != d {
                return Err(format!("{bytes:02x?}: values differ: engine {e}, direct {d}"));
            }
            let (mut eo, mut dout) = ([0u8; 4096], [0u8; 4096]);
            let el = cbor_static::to_slice(&engine, &mut eo).map_err(|x| format!("{x:?}"))?;
            let dl = direct::to_slice(&direct, &mut dout).map_err(|x| format!("{x:?}"))?;
            if eo[..el] == dout[..dl] {
                Ok(())
            } else {
                Err(format!(
                    "{bytes:02x?}: encodings differ: engine {:02x?}, direct {:02x?}",
                    &eo[..el],
                    &dout[..dl]
                ))
            }
        }
        (Err(_), Err(_)) => Ok(()),
        (engine, direct) => Err(format!(
            "{bytes:02x?}: engine {:?}, direct {:?}",
            engine.map(|_| ()).map_err(|e| e.kind),
            direct.map(|_| ())
        )),
    }
}

pub fn check(valid: &[Vec<u8>], form: Form, same: impl Fn(&[u8]) -> Result<(), String>) {
    let all = inputs(valid, form);
    let skips: Vec<String> = all
        .iter()
        .flat_map(|input| (0..input.len()).map(move |at| &input[at..]))
        .filter(|rest| direct::item_length(rest).is_ok() != direct::engine_item_len(rest).is_ok()
            || direct::item_length(rest).ok() != direct::engine_item_len(rest).ok())
        .map(|rest| format!("skip {rest:02x?}: direct {:?}, engine {:?}", direct::item_length(rest), direct::engine_item_len(rest)))
        .collect();
    assert!(skips.is_empty(), "{} skips differ:\n{}", skips.len(), skips.iter().take(12).cloned().collect::<Vec<_>>().join("\n"));
    let failures: Vec<String> = all.iter().filter_map(|input| same(input).err()).collect();
    assert!(
        failures.is_empty(),
        "{} of {} inputs differ:\n{}",
        failures.len(),
        all.len(),
        failures.iter().take(12).cloned().collect::<Vec<_>>().join("\n")
    );
}

fn inputs(valid: &[Vec<u8>], form: Form) -> Vec<Vec<u8>> {
    let mut all = Vec::new();
    let mut rng = 0x2545_f491_4f6c_dd1du64;
    for v in valid {
        all.push(v.clone());
        for i in 0..=v.len() {
            all.push(v[..i].to_vec());
            for &b in &SPECIAL {
                all.push([&v[..i], &[b], &v[i..]].concat());
            }
            if i < v.len() {
                all.push([&v[..i], &v[i + 1..]].concat());
                for &b in SPECIAL.iter().chain((0..8).map(|bit| v[i] ^ 1 << bit).collect::<Vec<_>>().iter()) {
                    let mut m = v.clone();
                    m[i] = b;
                    all.push(m);
                }
            }
        }
        all.extend(structural(v, form));
        for _ in 0..3000 {
            let mut m = v.clone();
            for _ in 0..1 + next(&mut rng) % 4 {
                let at = (next(&mut rng) as usize) % (m.len() + 1);
                let byte = next(&mut rng) as u8;
                match next(&mut rng) % 3 {
                    0 if at < m.len() => m[at] = byte,
                    1 => m.insert(at, byte),
                    _ if at < m.len() => {
                        m.remove(at);
                    }
                    _ => m.push(byte),
                }
            }
            all.push(m);
        }
    }
    all
}

fn next(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

fn structural(v: &[u8], form: Form) -> Vec<Vec<u8>> {
    let (count, items) = split(v);
    let (major, per) = match form {
        Form::Array => (0x80u8, 1),
        Form::Integer => (0xa0u8, 2),
    };
    let entries: Vec<Vec<u8>> = items.chunks(per).map(|c| c.concat()).collect();
    let with = |n: usize, body: &[Vec<u8>]| [head(major, n as u64), body.concat()].concat();
    let mut out = vec![
        [vec![major | 0x18, count as u8], items.concat()].concat(),
        [vec![major | 0x19, 0, count as u8], items.concat()].concat(),
        [vec![major | 0x1b, 0, 0, 0, 0, 0, 0, 0, count as u8], items.concat()].concat(),
        [vec![major | 0x1f], items.concat(), vec![0xff]].concat(),
        [vec![major | 0x1f], items.concat()].concat(),
        [b"\xc1".to_vec(), v.to_vec()].concat(),
        [b"\xd8\x18".to_vec(), v.to_vec()].concat(),
        [b"\xd9\xd9\xf7".to_vec(), v.to_vec()].concat(),
        [v.to_vec(), vec![0x00]].concat(),
    ];
    for drop in 0..entries.len() {
        let kept: Vec<Vec<u8>> = entries.iter().enumerate().filter(|(i, _)| *i != drop).map(|(_, e)| e.clone()).collect();
        out.push(with(entries.len() - 1, &kept));
    }
    if entries.len() > 1 {
        let mut swapped = entries.clone();
        swapped.swap(0, 1);
        out.push(with(entries.len(), &swapped));
        out.push(with(entries.len() - 2, &entries[..entries.len() - 2]));
    }
    for (i, item) in items.iter().enumerate() {
        if per == 2 && i % 2 == 0 {
            continue;
        }
        for replacement in [&b"\xf6"[..], b"\xf7", b"\xc1\x00", b"\x5f\xff", b"\x7f\xff", b"\xd8\x18\x41\x00"] {
            let mut changed = items.clone();
            changed[i] = replacement.to_vec();
            out.push(with(entries.len(), &[changed.concat()]));
        }
        if item[0] & 0x1f < 24 {
            let mut changed = items.clone();
            changed[i] = [vec![item[0] & 0xe0 | 0x18, item[0] & 0x1f], item[1..].to_vec()].concat();
            out.push(with(entries.len(), &[changed.concat()]));
        }
    }
    match form {
        Form::Array => {
            for extra in extras() {
                out.push(with(entries.len() + 1, &[items.concat(), extra]));
            }
        }
        Form::Integer => {
            if let Some(first) = entries.first() {
                out.push(with(entries.len() + 1, &[items.concat(), first.clone()]));
            }
            for key in KEYS {
                for extra in extras() {
                    out.push(with(entries.len() + 1, &[items.concat(), key.to_vec(), extra.clone()]));
                    out.push(with(entries.len() + 2, &[items.concat(), key.to_vec(), extra.clone(), key.to_vec(), extra]));
                }
            }
        }
    }
    out
}

fn head(major: u8, n: u64) -> Vec<u8> {
    match n {
        0..24 => vec![major | n as u8],
        24..256 => vec![major | 0x18, n as u8],
        _ => vec![major | 0x19, (n >> 8) as u8, n as u8],
    }
}

/// The outer container's count and its items, for the engine's own (well-formed) output.
fn split(v: &[u8]) -> (usize, Vec<Vec<u8>>) {
    let (count, mut at) = match v[0] & 0x1f {
        n @ 0..24 => (n as usize, 1),
        24 => (v[1] as usize, 2),
        25 => ((v[1] as usize) << 8 | v[2] as usize, 3),
        info => panic!("unexpected outer head info {info}"),
    };
    let per = if v[0] >> 5 == 5 { 2 } else { 1 };
    let mut items = Vec::new();
    for _ in 0..count * per {
        let len = item(&v[at..]);
        items.push(v[at..at + len].to_vec());
        at += len;
    }
    (count, items)
}

fn item(v: &[u8]) -> usize {
    let info = v[0] & 0x1f;
    let (arg, head) = match info {
        0..24 => (info as u64, 1),
        24..28 => {
            let n = 1usize << (info - 24);
            (v[1..=n].iter().fold(0u64, |a, &b| a << 8 | b as u64), 1 + n)
        }
        _ => panic!("unexpected info {info} in engine output"),
    };
    match v[0] >> 5 {
        0 | 1 | 7 => head,
        2 | 3 => head + arg as usize,
        4 => (0..arg).fold(head, |at, _| at + item(&v[at..])),
        5 => (0..arg * 2).fold(head, |at, _| at + item(&v[at..])),
        _ => head + item(&v[head..]),
    }
}

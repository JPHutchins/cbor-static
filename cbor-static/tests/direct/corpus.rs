//! Inputs around a type's own encodings: every truncation, deletion, insertion and one-byte
//! replacement, random multi-byte edits, and structural variants of the outer array or map.

const SPECIAL: [u8; 40] = [
    0x00, 0x01, 0x17, 0x18, 0x19, 0x1a, 0x1b, 0x1c, 0x1f, 0x20, 0x38, 0x3f, 0x40, 0x41, 0x58, 0x5f,
    0x60, 0x61, 0x78, 0x7f, 0x80, 0x81, 0x98, 0x9f, 0xa0, 0xa1, 0xb8, 0xbf, 0xc0, 0xc1, 0xd8, 0xf4,
    0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa, 0xfb, 0xff,
];

const EXTRA_ELEMENTS: [&[u8]; 27] = [
    b"\x00",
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
];

const REPLACEMENTS: [&[u8]; 6] = [
    b"\xf6",
    b"\xf7",
    b"\xc1\x00",
    b"\x5f\xff",
    b"\x7f\xff",
    b"\xd8\x18\x41\x00",
];

/// Keys a map struct does not name, each the start of an unknown entry: integers past the fields'
/// keys in several widths, and every other major type.
const UNKNOWN_KEYS: [&[u8]; 13] = [
    b"\x7f\x61\x61\xff",
    b"\x62\xc3\x28",
    b"\x5f\x41\x00\xff",
    b"\x17",
    b"\x18\x64",
    b"\x39\x03\xe7",
    b"\x20",
    b"\x61\x61",
    b"\x40",
    b"\xc1\x00",
    b"\x80",
    b"\xa0",
    b"\xf6",
];

const RANDOM_EDITS: usize = if cfg!(miri) { 0 } else { 3000 };

/// Each of `valid`, an encoding of the type under test, and what is derived from it: edits of its
/// bytes and, where its outer item is an array or a map, of its structure.
pub fn inputs(valid: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut rng = 0x2545_f491_4f6c_dd1d_u64;
    valid
        .iter()
        .flat_map(|v| {
            let edits: Vec<Vec<u8>> = (0..RANDOM_EDITS).map(|_| edited(v, &mut rng)).collect();
            core::iter::once(v.clone())
                .chain(local(v))
                .chain(structural(v))
                .chain(edits)
                .collect::<Vec<_>>()
        })
        .collect()
}

fn local(v: &[u8]) -> Vec<Vec<u8>> {
    let specials: &[u8] = if cfg!(miri) { &[0x00, 0xff] } else { &SPECIAL };
    (0..=v.len())
        .flat_map(|i| {
            let (before, after) = v.split_at(i);
            let inserted = specials
                .iter()
                .map(move |&b| [before, &[b], after].concat());
            let changed = after.first().map_or_else(Vec::new, |&old| {
                core::iter::once([before, &after[1..]].concat())
                    .chain(
                        specials
                            .iter()
                            .copied()
                            .chain((0..8).map(|bit| old ^ 1 << bit))
                            .map(|b| [before, &[b], &after[1..]].concat()),
                    )
                    .collect()
            });
            core::iter::once(before.to_vec())
                .chain(inserted)
                .chain(changed)
        })
        .collect()
}

fn edited(v: &[u8], rng: &mut u64) -> Vec<u8> {
    let mut m = v.to_vec();
    for _ in 0..=next(rng) % 4 {
        let at = usize::try_from(next(rng)).unwrap_or(0) % (m.len() + 1);
        let byte = next(rng).to_le_bytes()[0];
        match next(rng) % 3 {
            0 if at < m.len() => m[at] = byte,
            1 => m.insert(at, byte),
            _ if at < m.len() => {
                m.remove(at);
            }
            _ => m.push(byte),
        }
    }
    m
}

const fn next(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

fn structural(v: &[u8]) -> Vec<Vec<u8>> {
    let Some((major, items)) = elements(v) else {
        return Vec::new();
    };
    let count = items.len();
    let count_byte = u8::try_from(count).unwrap_or(u8::MAX);
    let body = items.concat();
    let array_of = |n: usize, body: &[u8]| [head(major, n), body.to_vec()].concat();
    let widened = |info: u8, arg: &[u8]| [&[major | info][..], arg, &body].concat();
    let replaced = |at: usize, item: Vec<u8>| {
        array_of(
            count,
            &[&items[..at], &[item], &items[at + 1..]].concat().concat(),
        )
    };
    let around = [
        widened(0x18, &[count_byte]),
        widened(0x19, &[0, count_byte]),
        widened(0x1b, &[0, 0, 0, 0, 0, 0, 0, count_byte]),
        [&[major | 0x1f][..], &body, &[0xff]].concat(),
        [&[major | 0x1f][..], &body].concat(),
        [b"\xc1", v].concat(),
        [b"\xd8\x18", v].concat(),
        [b"\xd9\xd9\xf7", v].concat(),
        [v, b"\x00"].concat(),
    ];
    let one_dropped = (0..count).map(|drop| {
        array_of(
            count - 1,
            &[&items[..drop], &items[drop + 1..]].concat().concat(),
        )
    });
    let first_two_swapped_and_last_two_dropped = match items.as_slice() {
        [first, second, rest @ ..] => vec![
            array_of(count, &[&second[..], first, &rest.concat()].concat()),
            array_of(count - 2, &items[..count - 2].concat()),
        ],
        _ => Vec::new(),
    };
    let more_entries = if major == MAP {
        entries(&items, count, &array_of)
    } else {
        Vec::new()
    };
    let one_replaced_or_widened = items.iter().enumerate().flat_map(|(at, item)| {
        let key = if major == MAP {
            item_len(item).unwrap_or(0)
        } else {
            0
        };
        REPLACEMENTS
            .iter()
            .map(move |replacement| [&item[..key], replacement].concat())
            .chain(
                (item[0] & 0x1f < 24)
                    .then(|| [&[item[0] & 0xe0 | 0x18, item[0] & 0x1f][..], &item[1..]].concat()),
            )
            .map(move |changed| replaced(at, changed))
    });
    let more_elements = EXTRA_ELEMENTS
        .iter()
        .filter(|_| major == ARRAY)
        .map(|extra| array_of(count + 1, &[&body[..], extra].concat()));
    around
        .into_iter()
        .chain(one_dropped)
        .chain(first_two_swapped_and_last_two_dropped)
        .chain(more_entries)
        .chain(one_replaced_or_widened)
        .chain(more_elements)
        .chain([
            [&[0x81; 300][..], &[0x00]].concat(),
            [&[0x9f; 64][..], &[0xff; 64]].concat(),
        ])
        .collect()
}

const ARRAY: u8 = 0x80;
const MAP: u8 = 0xa0;

/// A map's entry-level variants: each entry twice, and an unknown entry under every unknown key
/// with every extra value, before the first entry and after the last.
fn entries(
    items: &[Vec<u8>],
    count: usize,
    map_of: &dyn Fn(usize, &[u8]) -> Vec<u8>,
) -> Vec<Vec<u8>> {
    let body = items.concat();
    let duplicated = items
        .iter()
        .map(|entry| map_of(count + 1, &[&body[..], entry].concat()));
    let values: Vec<Vec<u8>> = EXTRA_ELEMENTS
        .iter()
        .map(|value| value.to_vec())
        .chain(deep_values())
        .collect();
    let unknown = UNKNOWN_KEYS.iter().flat_map(|key| {
        let body = &body;
        values.iter().flat_map(move |value| {
            let entry = [*key, value].concat();
            [
                map_of(count + 1, &[&entry[..], body].concat()),
                map_of(count + 1, &[&body[..], &entry].concat()),
            ]
        })
    });
    duplicated.chain(unknown).collect()
}

/// Values whose skip reaches the engine skip's limits: definite and indefinite nesting at and past
/// its depth, and two-element arrays nested past its saved counts.
fn deep_values() -> Vec<Vec<u8>> {
    let pairs = |depth: usize| [vec![0x82; depth], vec![0x00; depth + 1]].concat();
    vec![
        [&[0x81; 300][..], &[0x00]].concat(),
        [&[0x9f; 64][..], &[0xff; 64]].concat(),
        [&[0x9f; 65][..], &[0xff; 65]].concat(),
        [&[0xbf; 64][..], &[0xff; 64]].concat(),
        pairs(7),
        pairs(8),
        pairs(9),
    ]
}

fn head(major: u8, n: usize) -> Vec<u8> {
    match u8::try_from(n) {
        Ok(small @ 0..24) => vec![major | small],
        Ok(byte) => vec![major | 0x18, byte],
        Err(_) => [
            &[major | 0x19][..],
            &u16::try_from(n).unwrap_or(u16::MAX).to_be_bytes(),
        ]
        .concat(),
    }
}

/// The major bits of `v`'s outer definite array or map, as the engine writes it, and its elements
/// or entries, each a key and its value.
fn elements(v: &[u8]) -> Option<(u8, Vec<Vec<u8>>)> {
    let (count, head) = argument(v)?;
    let major = v[0] & 0xe0;
    let items_per = match major {
        ARRAY => 1,
        MAP => 2,
        _ => return None,
    };
    (0..count)
        .try_fold((&v[head..], Vec::new()), |(left, items), _| {
            let (item, left) = left.split_at(
                (0..items_per).try_fold(0, |len, _| Some(len + item_len(&left[len..])?))?,
            );
            Some((left, [items, vec![item.to_vec()]].concat()))
        })
        .map(|(_, items)| (major, items))
}

fn argument(v: &[u8]) -> Option<(usize, usize)> {
    let info = v.first()? & 0x1f;
    match info {
        0..24 => Some((usize::from(info), 1)),
        24..28 => {
            let n = 1usize << (info - 24);
            let arg = v
                .get(1..=n)?
                .iter()
                .fold(0u64, |a, &b| a << 8 | u64::from(b));
            Some((usize::try_from(arg).ok()?, 1 + n))
        }
        _ => None,
    }
}

fn item_len(v: &[u8]) -> Option<usize> {
    let (arg, head) = argument(v)?;
    match v[0] >> 5 {
        0 | 1 | 7 => Some(head),
        2 | 3 => Some(head + arg),
        4 => (0..arg).try_fold(head, |at, _| Some(at + item_len(v.get(at..)?)?)),
        5 => (0..arg * 2).try_fold(head, |at, _| Some(at + item_len(v.get(at..)?)?)),
        _ => Some(head + item_len(v.get(head..)?)?),
    }
}

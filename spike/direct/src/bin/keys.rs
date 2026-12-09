#![no_std]
#![no_main]

use core::hint::black_box;

#[path = "../wire.rs"]
mod wire;
use wire::{Arg, Reader, Writer};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

pub struct Msg0<'a> {
    pub f_value: bool,
    pub f_buf: bool,
    pub f_confirmed: &'a [u8],
    pub f_len: &'a [u8],
    pub f_rsn: i32,
    pub f_name: bool,
}

const SKIP_DEPTH: u8 = 16;

fn set<T>(slot: &mut Option<T>, v: Option<T>) -> Option<()> {
    slot.replace(v?).is_none().then_some(())
}

pub fn decode(input: &[u8]) -> Option<Msg0<'_>> {
    let mut r = Reader { buf: input, pos: 0 };
    let mut remaining = match r.head()? {
        (5, Arg::Definite(n)) => Some(n),
        (5, Arg::Indefinite) => None,
        _ => return None,
    };
    let (mut value, mut buf, mut confirmed, mut len, mut rsn, mut name) = (None, None, None, None, None, None);
    loop {
        match &mut remaining {
            Some(0) => break,
            Some(n) => *n -= 1,
            None if r.peek()? == 0xff => {
                r.pos += 1;
                break;
            }
            None => {}
        }
        match r.head()? {
            (0, Arg::Definite(0)) => set(&mut value, r.bool())?,
            (0, Arg::Definite(1)) => set(&mut buf, r.bool())?,
            (0, Arg::Definite(2)) => set(&mut confirmed, r.bytes())?,
            (0, Arg::Definite(3)) => set(&mut len, r.bytes())?,
            (0, Arg::Definite(4)) => set(&mut rsn, r.i32())?,
            (0, Arg::Definite(5)) => set(&mut name, r.bool())?,
            (0 | 1, Arg::Definite(_)) => r.skip(SKIP_DEPTH)?,
            _ => return None,
        }
    }
    r.end()?;
    Some(Msg0 {
        f_value: value?,
        f_buf: buf?,
        f_confirmed: confirmed?,
        f_len: len?,
        f_rsn: rsn?,
        f_name: name?,
    })
}

pub fn encode(m: &Msg0, out: &mut [u8]) -> Option<usize> {
    let mut w = Writer { buf: out, pos: 0 };
    w.head(5, 6)?;
    w.head(0, 0)?;
    w.bool(m.f_value)?;
    w.head(0, 1)?;
    w.bool(m.f_buf)?;
    w.head(0, 2)?;
    w.bytes(m.f_confirmed)?;
    w.head(0, 3)?;
    w.bytes(m.f_len)?;
    w.head(0, 4)?;
    w.i32(m.f_rsn)?;
    w.head(0, 5)?;
    w.bool(m.f_name)?;
    Some(w.pos)
}

fn roundtrip_msg0(input: &[u8], out: &mut [u8]) -> usize {
    decode(input).and_then(|m| encode(&m, out)).unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let input: &[u8] = unsafe { core::slice::from_raw_parts(black_box(0x2000_0000usize) as *const u8, black_box(256)) };
    let out: &mut [u8] = unsafe { core::slice::from_raw_parts_mut(black_box(0x2000_1000usize) as *mut u8, black_box(256)) };
    black_box(roundtrip_msg0(input, out));
    loop {}
}

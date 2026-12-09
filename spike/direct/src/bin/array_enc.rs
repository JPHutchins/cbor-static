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

fn fields<'a>(r: &mut Reader<'a>) -> Option<Msg0<'a>> {
    Some(Msg0 {
        f_value: r.bool()?,
        f_buf: r.bool()?,
        f_confirmed: r.bytes()?,
        f_len: r.bytes()?,
        f_rsn: r.i32()?,
        f_name: r.bool()?,
    })
}

pub fn decode(input: &[u8]) -> Option<Msg0<'_>> {
    let mut r = Reader { buf: input, pos: 0 };
    let m = match r.head()? {
        (4, Arg::Definite(6)) => fields(&mut r)?,
        (4, Arg::Indefinite) => {
            let m = fields(&mut r)?;
            r.brk()?;
            m
        }
        _ => return None,
    };
    r.end()?;
    Some(m)
}

pub fn encode(m: &Msg0, out: &mut [u8]) -> Option<usize> {
    let mut w = Writer { buf: out, pos: 0 };
    w.head(4, 6)?;
    w.bool(m.f_value)?;
    w.bool(m.f_buf)?;
    w.bytes(m.f_confirmed)?;
    w.bytes(m.f_len)?;
    w.i32(m.f_rsn)?;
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
    let value: &Msg0 = unsafe { &*(black_box(0x2000_2000usize) as *const Msg0) };
    black_box(encode(value, out));
    loop {}
}

#![no_std]
#![no_main]
#![allow(dead_code)]

use core::hint::black_box;

use cbor_static::ErrorKind;
use cbor_static::__private::direct::{self, Direct, Key, Reader, Writer};

fn roundtrip<'a, T: Direct<'a>>(input: &'a [u8], out: &mut [u8]) -> usize {
    direct::from_slice::<T>(input).and_then(|value| direct::to_slice(&value, out)).unwrap_or(0)
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

pub struct Msg0<'de> {
    pub f_value: bool,
    pub f_buf: bool,
    pub f_confirmed: &'de [u8],
    pub f_len: &'de [u8],
    pub f_rsn: i32,
    pub f_name: bool,
}

impl<'de> Direct<'de> for Msg0<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut f_value = None;
        let mut f_buf = None;
        let mut f_confirmed = None;
        let mut f_len = None;
        let mut f_rsn = None;
        let mut f_name = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_value, reader.bool()?)?,
                Key::Uint(1) => Reader::once(&mut f_buf, reader.bool()?)?,
                Key::Uint(2) => Reader::once(&mut f_confirmed, reader.bytes()?)?,
                Key::Uint(3) => Reader::once(&mut f_len, reader.bytes()?)?,
                Key::Uint(4) => Reader::once(&mut f_rsn, reader.i32()?)?,
                Key::Uint(5) => Reader::once(&mut f_name, reader.bool()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_value: f_value.ok_or(ErrorKind::MissingField)?,
            f_buf: f_buf.ok_or(ErrorKind::MissingField)?,
            f_confirmed: f_confirmed.ok_or(ErrorKind::MissingField)?,
            f_len: f_len.ok_or(ErrorKind::MissingField)?,
            f_rsn: f_rsn.ok_or(ErrorKind::MissingField)?,
            f_name: f_name.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(6)?;
        writer.key(0)?;
        writer.bool(self.f_value)?;
        writer.key(1)?;
        writer.bool(self.f_buf)?;
        writer.key(2)?;
        writer.bytes(self.f_confirmed)?;
        writer.key(3)?;
        writer.bytes(self.f_len)?;
        writer.key(4)?;
        writer.i32(self.f_rsn)?;
        writer.key(5)?;
        writer.bool(self.f_name)?;
        Ok(())
    }
}
fn roundtrip_msg0(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg0>(input, out) }

pub struct Msg1 {
    pub f_count: u32,
    pub f_err: i32,
    pub f_status: u32,
    pub f_value: bool,
}

impl<'de> Direct<'de> for Msg1 {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut f_count = None;
        let mut f_err = None;
        let mut f_status = None;
        let mut f_value = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_count, reader.u32()?)?,
                Key::Uint(1) => Reader::once(&mut f_err, reader.i32()?)?,
                Key::Uint(2) => Reader::once(&mut f_status, reader.u32()?)?,
                Key::Uint(3) => Reader::once(&mut f_value, reader.bool()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_count: f_count.ok_or(ErrorKind::MissingField)?,
            f_err: f_err.ok_or(ErrorKind::MissingField)?,
            f_status: f_status.ok_or(ErrorKind::MissingField)?,
            f_value: f_value.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(4)?;
        writer.key(0)?;
        writer.u32(self.f_count)?;
        writer.key(1)?;
        writer.i32(self.f_err)?;
        writer.key(2)?;
        writer.u32(self.f_status)?;
        writer.key(3)?;
        writer.bool(self.f_value)?;
        Ok(())
    }
}
fn roundtrip_msg1(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg1>(input, out) }

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let input: &[u8] = unsafe { core::slice::from_raw_parts(black_box(0x2000_0000usize) as *const u8, black_box(256)) };
    let out: &mut [u8] = unsafe { core::slice::from_raw_parts_mut(black_box(0x2000_1000usize) as *mut u8, black_box(256)) };
    black_box(roundtrip_msg0(input, out));
    black_box(roundtrip_msg1(input, out));
    loop {}
}

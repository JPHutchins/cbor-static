#![no_std]
#![no_main]
#![allow(dead_code)]

use core::hint::black_box;

use cbor_static::ErrorKind;
use cbor_static::__private::direct::{Direct, Items, Reader, Writer};

fn roundtrip<'a, T: cbor_static::Decode<'a> + cbor_static::Encode>(input: &'a [u8], out: &mut [u8]) -> usize {
    cbor_static::from_slice::<T>(input).ok().and_then(|value| cbor_static::to_slice(&value, out).ok()).unwrap_or(0)
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

#[derive(cbor_static::Cbor)]
#[cbor(array, direct)]
pub struct Msg0<'a> {
    pub f_value: bool,
    pub f_buf: bool,
    pub f_confirmed: &'a [u8],
    pub f_len: &'a [u8],
    pub f_rsn: i32,
    pub f_name: bool,
}
impl<'de> Direct<'de> for Msg0<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut items = reader.array()?;
        let value = Self {
            f_value: items.required(reader, Reader::bool)?,
            f_buf: items.required(reader, Reader::bool)?,
            f_confirmed: items.required(reader, Reader::bytes)?,
            f_len: items.required(reader, Reader::bytes)?,
            f_rsn: items.required(reader, Reader::i32)?,
            f_name: items.required(reader, Reader::bool)?,
        };
        items.finish(reader)?;
        Ok(value)
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.array(6)?;
        writer.bool(self.f_value)?;
        writer.bool(self.f_buf)?;
        writer.bytes(self.f_confirmed)?;
        writer.bytes(self.f_len)?;
        writer.i32(self.f_rsn)?;
        writer.bool(self.f_name)?;
        Ok(())
    }
}
fn roundtrip_msg0(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg0>(input, out) }

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let input: &[u8] = unsafe { core::slice::from_raw_parts(black_box(0x2000_0000usize) as *const u8, black_box(256)) };
    let out: &mut [u8] = unsafe { core::slice::from_raw_parts_mut(black_box(0x2000_1000usize) as *mut u8, black_box(256)) };
    black_box(roundtrip_msg0(input, out));
    loop {}
}

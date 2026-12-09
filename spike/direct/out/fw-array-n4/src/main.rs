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

pub struct Msg1 {
    pub f_count: u32,
    pub f_err: i32,
    pub f_status: u32,
    pub f_value: bool,
}

impl<'de> Direct<'de> for Msg1 {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut items = reader.array()?;
        let value = Self {
            f_count: items.required(reader, Reader::u32)?,
            f_err: items.required(reader, Reader::i32)?,
            f_status: items.required(reader, Reader::u32)?,
            f_value: items.required(reader, Reader::bool)?,
        };
        items.finish(reader)?;
        Ok(value)
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.array(4)?;
        writer.u32(self.f_count)?;
        writer.i32(self.f_err)?;
        writer.u32(self.f_status)?;
        writer.bool(self.f_value)?;
        Ok(())
    }
}
fn roundtrip_msg1(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg1>(input, out) }

pub struct Msg2<'de> {
    pub f_data: u64,
    pub f_bootable: &'de str,
    pub f_msg: &'de [u8],
}

impl<'de> Direct<'de> for Msg2<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut items = reader.array()?;
        let value = Self {
            f_data: items.required(reader, Reader::u64)?,
            f_bootable: items.required(reader, Reader::str)?,
            f_msg: items.required(reader, Reader::bytes)?,
        };
        items.finish(reader)?;
        Ok(value)
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.array(3)?;
        writer.u64(self.f_data)?;
        writer.str(self.f_bootable)?;
        writer.bytes(self.f_msg)?;
        Ok(())
    }
}
fn roundtrip_msg2(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg2>(input, out) }

pub struct Msg3<'de> {
    pub f_count: Option<u32>,
    pub f_mtu: bool,
    pub f_upgrade: &'de str,
    pub f_bootable: Option<u32>,
}

impl<'de> Direct<'de> for Msg3<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut items = reader.array()?;
        let value = Self {
            f_count: items.optional(reader, Reader::option_u32)?,
            f_mtu: items.required(reader, Reader::bool)?,
            f_upgrade: items.required(reader, Reader::str)?,
            f_bootable: items.optional(reader, Reader::option_u32)?,
        };
        items.finish(reader)?;
        Ok(value)
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        let len = if self.f_bootable.is_some() { 4 } else { 3 };
        writer.array(len)?;
        writer.option_u32(self.f_count)?;
        writer.bool(self.f_mtu)?;
        writer.str(self.f_upgrade)?;
        if len > 3 {
            writer.option_u32(self.f_bootable)?;
        }
        Ok(())
    }
}
fn roundtrip_msg3(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg3>(input, out) }

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let input: &[u8] = unsafe { core::slice::from_raw_parts(black_box(0x2000_0000usize) as *const u8, black_box(256)) };
    let out: &mut [u8] = unsafe { core::slice::from_raw_parts_mut(black_box(0x2000_1000usize) as *mut u8, black_box(256)) };
    black_box(roundtrip_msg0(input, out));
    black_box(roundtrip_msg1(input, out));
    black_box(roundtrip_msg2(input, out));
    black_box(roundtrip_msg3(input, out));
    loop {}
}

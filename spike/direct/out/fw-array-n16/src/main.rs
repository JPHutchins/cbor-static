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

pub struct Msg4 {
    pub f_version: bool,
    pub f_sha: u64,
    pub f_ts: u32,
    pub f_pending: u32,
}

impl<'de> Direct<'de> for Msg4 {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut items = reader.array()?;
        let value = Self {
            f_version: items.required(reader, Reader::bool)?,
            f_sha: items.required(reader, Reader::u64)?,
            f_ts: items.required(reader, Reader::u32)?,
            f_pending: items.required(reader, Reader::u32)?,
        };
        items.finish(reader)?;
        Ok(value)
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.array(4)?;
        writer.bool(self.f_version)?;
        writer.u64(self.f_sha)?;
        writer.u32(self.f_ts)?;
        writer.u32(self.f_pending)?;
        Ok(())
    }
}
fn roundtrip_msg4(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg4>(input, out) }

pub struct Msg5<'de> {
    pub f_ts: &'de str,
    pub f_bootable: &'de str,
    pub f_status: Option<u32>,
    pub f_flags: u32,
    pub f_msg: &'de [u8],
}

impl<'de> Direct<'de> for Msg5<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut items = reader.array()?;
        let value = Self {
            f_ts: items.required(reader, Reader::str)?,
            f_bootable: items.required(reader, Reader::str)?,
            f_status: items.optional(reader, Reader::option_u32)?,
            f_flags: items.required(reader, Reader::u32)?,
            f_msg: items.required(reader, Reader::bytes)?,
        };
        items.finish(reader)?;
        Ok(value)
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.array(5)?;
        writer.str(self.f_ts)?;
        writer.str(self.f_bootable)?;
        writer.option_u32(self.f_status)?;
        writer.u32(self.f_flags)?;
        writer.bytes(self.f_msg)?;
        Ok(())
    }
}
fn roundtrip_msg5(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg5>(input, out) }

pub struct Msg6 {
    pub f_permanent: u32,
    pub f_value: u32,
    pub f_rsn: u64,
}

impl<'de> Direct<'de> for Msg6 {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut items = reader.array()?;
        let value = Self {
            f_permanent: items.required(reader, Reader::u32)?,
            f_value: items.required(reader, Reader::u32)?,
            f_rsn: items.required(reader, Reader::u64)?,
        };
        items.finish(reader)?;
        Ok(value)
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.array(3)?;
        writer.u32(self.f_permanent)?;
        writer.u32(self.f_value)?;
        writer.u64(self.f_rsn)?;
        Ok(())
    }
}
fn roundtrip_msg6(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg6>(input, out) }

pub struct Msg7<'de> {
    pub f_upgrade: &'de [u8],
    pub f_pending: Option<u32>,
    pub f_group: u32,
    pub f_len: i32,
    pub f_data: Option<u32>,
}

impl<'de> Direct<'de> for Msg7<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut items = reader.array()?;
        let value = Self {
            f_upgrade: items.required(reader, Reader::bytes)?,
            f_pending: items.optional(reader, Reader::option_u32)?,
            f_group: items.required(reader, Reader::u32)?,
            f_len: items.required(reader, Reader::i32)?,
            f_data: items.optional(reader, Reader::option_u32)?,
        };
        items.finish(reader)?;
        Ok(value)
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        let len = if self.f_data.is_some() { 5 } else { 4 };
        writer.array(len)?;
        writer.bytes(self.f_upgrade)?;
        writer.option_u32(self.f_pending)?;
        writer.u32(self.f_group)?;
        writer.i32(self.f_len)?;
        if len > 4 {
            writer.option_u32(self.f_data)?;
        }
        Ok(())
    }
}
fn roundtrip_msg7(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg7>(input, out) }

pub struct Msg8<'de> {
    pub f_bootable: &'de str,
    pub f_pending: u32,
    pub f_upgrade: u32,
    pub f_slot: u64,
}

impl<'de> Direct<'de> for Msg8<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut items = reader.array()?;
        let value = Self {
            f_bootable: items.required(reader, Reader::str)?,
            f_pending: items.required(reader, Reader::u32)?,
            f_upgrade: items.required(reader, Reader::u32)?,
            f_slot: items.required(reader, Reader::u64)?,
        };
        items.finish(reader)?;
        Ok(value)
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.array(4)?;
        writer.str(self.f_bootable)?;
        writer.u32(self.f_pending)?;
        writer.u32(self.f_upgrade)?;
        writer.u64(self.f_slot)?;
        Ok(())
    }
}
fn roundtrip_msg8(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg8>(input, out) }

pub struct Msg9 {
    pub f_seq: u32,
    pub f_bootable: i32,
    pub f_rsn: Option<u32>,
    pub f_upgrade: bool,
    pub f_image: Option<u32>,
    pub f_id: u32,
}

impl<'de> Direct<'de> for Msg9 {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut items = reader.array()?;
        let value = Self {
            f_seq: items.required(reader, Reader::u32)?,
            f_bootable: items.required(reader, Reader::i32)?,
            f_rsn: items.optional(reader, Reader::option_u32)?,
            f_upgrade: items.required(reader, Reader::bool)?,
            f_image: items.optional(reader, Reader::option_u32)?,
            f_id: items.required(reader, Reader::u32)?,
        };
        items.finish(reader)?;
        Ok(value)
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.array(6)?;
        writer.u32(self.f_seq)?;
        writer.i32(self.f_bootable)?;
        writer.option_u32(self.f_rsn)?;
        writer.bool(self.f_upgrade)?;
        writer.option_u32(self.f_image)?;
        writer.u32(self.f_id)?;
        Ok(())
    }
}
fn roundtrip_msg9(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg9>(input, out) }

pub struct Msg10 {
    pub f_confirmed: u32,
    pub f_permanent: u64,
    pub f_count: bool,
}

impl<'de> Direct<'de> for Msg10 {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut items = reader.array()?;
        let value = Self {
            f_confirmed: items.required(reader, Reader::u32)?,
            f_permanent: items.required(reader, Reader::u64)?,
            f_count: items.required(reader, Reader::bool)?,
        };
        items.finish(reader)?;
        Ok(value)
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.array(3)?;
        writer.u32(self.f_confirmed)?;
        writer.u64(self.f_permanent)?;
        writer.bool(self.f_count)?;
        Ok(())
    }
}
fn roundtrip_msg10(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg10>(input, out) }

pub struct Msg11<'de> {
    pub f_err: Option<u32>,
    pub f_mtu: &'de [u8],
    pub f_size: Option<u32>,
    pub f_value: u64,
    pub f_active: u64,
    pub f_status: &'de [u8],
}

impl<'de> Direct<'de> for Msg11<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut items = reader.array()?;
        let value = Self {
            f_err: items.optional(reader, Reader::option_u32)?,
            f_mtu: items.required(reader, Reader::bytes)?,
            f_size: items.optional(reader, Reader::option_u32)?,
            f_value: items.required(reader, Reader::u64)?,
            f_active: items.required(reader, Reader::u64)?,
            f_status: items.required(reader, Reader::bytes)?,
        };
        items.finish(reader)?;
        Ok(value)
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.array(6)?;
        writer.option_u32(self.f_err)?;
        writer.bytes(self.f_mtu)?;
        writer.option_u32(self.f_size)?;
        writer.u64(self.f_value)?;
        writer.u64(self.f_active)?;
        writer.bytes(self.f_status)?;
        Ok(())
    }
}
fn roundtrip_msg11(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg11>(input, out) }

pub struct Msg12<'de> {
    pub f_rsn: bool,
    pub f_id: u32,
    pub f_name: i32,
    pub f_buf: bool,
    pub f_bootable: i32,
    pub f_upgrade: &'de str,
}

impl<'de> Direct<'de> for Msg12<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut items = reader.array()?;
        let value = Self {
            f_rsn: items.required(reader, Reader::bool)?,
            f_id: items.required(reader, Reader::u32)?,
            f_name: items.required(reader, Reader::i32)?,
            f_buf: items.required(reader, Reader::bool)?,
            f_bootable: items.required(reader, Reader::i32)?,
            f_upgrade: items.required(reader, Reader::str)?,
        };
        items.finish(reader)?;
        Ok(value)
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.array(6)?;
        writer.bool(self.f_rsn)?;
        writer.u32(self.f_id)?;
        writer.i32(self.f_name)?;
        writer.bool(self.f_buf)?;
        writer.i32(self.f_bootable)?;
        writer.str(self.f_upgrade)?;
        Ok(())
    }
}
fn roundtrip_msg12(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg12>(input, out) }

pub struct Msg13<'de> {
    pub f_version: u64,
    pub f_id: &'de str,
    pub f_size: u64,
    pub f_status: &'de str,
    pub f_err: u64,
}

impl<'de> Direct<'de> for Msg13<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut items = reader.array()?;
        let value = Self {
            f_version: items.required(reader, Reader::u64)?,
            f_id: items.required(reader, Reader::str)?,
            f_size: items.required(reader, Reader::u64)?,
            f_status: items.required(reader, Reader::str)?,
            f_err: items.required(reader, Reader::u64)?,
        };
        items.finish(reader)?;
        Ok(value)
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.array(5)?;
        writer.u64(self.f_version)?;
        writer.str(self.f_id)?;
        writer.u64(self.f_size)?;
        writer.str(self.f_status)?;
        writer.u64(self.f_err)?;
        Ok(())
    }
}
fn roundtrip_msg13(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg13>(input, out) }

pub struct Msg14<'de> {
    pub f_seq: &'de str,
    pub f_flags: Option<u32>,
    pub f_value: u64,
}

impl<'de> Direct<'de> for Msg14<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut items = reader.array()?;
        let value = Self {
            f_seq: items.required(reader, Reader::str)?,
            f_flags: items.optional(reader, Reader::option_u32)?,
            f_value: items.required(reader, Reader::u64)?,
        };
        items.finish(reader)?;
        Ok(value)
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.array(3)?;
        writer.str(self.f_seq)?;
        writer.option_u32(self.f_flags)?;
        writer.u64(self.f_value)?;
        Ok(())
    }
}
fn roundtrip_msg14(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg14>(input, out) }

pub struct Msg15 {
    pub f_off: u64,
    pub f_name: u64,
    pub f_ts: u32,
    pub f_len: u32,
}

impl<'de> Direct<'de> for Msg15 {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut items = reader.array()?;
        let value = Self {
            f_off: items.required(reader, Reader::u64)?,
            f_name: items.required(reader, Reader::u64)?,
            f_ts: items.required(reader, Reader::u32)?,
            f_len: items.required(reader, Reader::u32)?,
        };
        items.finish(reader)?;
        Ok(value)
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.array(4)?;
        writer.u64(self.f_off)?;
        writer.u64(self.f_name)?;
        writer.u32(self.f_ts)?;
        writer.u32(self.f_len)?;
        Ok(())
    }
}
fn roundtrip_msg15(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg15>(input, out) }

#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let input: &[u8] = unsafe { core::slice::from_raw_parts(black_box(0x2000_0000usize) as *const u8, black_box(256)) };
    let out: &mut [u8] = unsafe { core::slice::from_raw_parts_mut(black_box(0x2000_1000usize) as *mut u8, black_box(256)) };
    black_box(roundtrip_msg0(input, out));
    black_box(roundtrip_msg1(input, out));
    black_box(roundtrip_msg2(input, out));
    black_box(roundtrip_msg3(input, out));
    black_box(roundtrip_msg4(input, out));
    black_box(roundtrip_msg5(input, out));
    black_box(roundtrip_msg6(input, out));
    black_box(roundtrip_msg7(input, out));
    black_box(roundtrip_msg8(input, out));
    black_box(roundtrip_msg9(input, out));
    black_box(roundtrip_msg10(input, out));
    black_box(roundtrip_msg11(input, out));
    black_box(roundtrip_msg12(input, out));
    black_box(roundtrip_msg13(input, out));
    black_box(roundtrip_msg14(input, out));
    black_box(roundtrip_msg15(input, out));
    loop {}
}

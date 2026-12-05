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
        const KEYS: &[i64] = &[0, 1, 2, 3, 4, 5];
        let mut f_value = None;
        let mut f_buf = None;
        let mut f_confirmed = None;
        let mut f_len = None;
        let mut f_rsn = None;
        let mut f_name = None;
        let mut entries = reader.map()?;
        let mut seen = 0;
        while let Some(field) = reader.field(&mut entries, KEYS, &mut seen, Reader::skip_entry)? {
            match field {
                0 => f_value = Some(reader.bool()?),
                1 => f_buf = Some(reader.bool()?),
                2 => f_confirmed = Some(reader.bytes()?),
                3 => f_len = Some(reader.bytes()?),
                4 => f_rsn = Some(reader.i32()?),
                5 => f_name = Some(reader.bool()?),
                _ => {}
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
        const KEYS: &[i64] = &[0, 1, 2, 3];
        let mut f_count = None;
        let mut f_err = None;
        let mut f_status = None;
        let mut f_value = None;
        let mut entries = reader.map()?;
        let mut seen = 0;
        while let Some(field) = reader.field(&mut entries, KEYS, &mut seen, Reader::skip_entry)? {
            match field {
                0 => f_count = Some(reader.u32()?),
                1 => f_err = Some(reader.i32()?),
                2 => f_status = Some(reader.u32()?),
                3 => f_value = Some(reader.bool()?),
                _ => {}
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

pub struct Msg2<'de> {
    pub f_data: u64,
    pub f_bootable: &'de str,
    pub f_msg: &'de [u8],
}

impl<'de> Direct<'de> for Msg2<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        const KEYS: &[i64] = &[0, 1, 2];
        let mut f_data = None;
        let mut f_bootable = None;
        let mut f_msg = None;
        let mut entries = reader.map()?;
        let mut seen = 0;
        while let Some(field) = reader.field(&mut entries, KEYS, &mut seen, Reader::skip_entry)? {
            match field {
                0 => f_data = Some(reader.u64()?),
                1 => f_bootable = Some(reader.str()?),
                2 => f_msg = Some(reader.bytes()?),
                _ => {}
            }
        }
        Ok(Self {
            f_data: f_data.ok_or(ErrorKind::MissingField)?,
            f_bootable: f_bootable.ok_or(ErrorKind::MissingField)?,
            f_msg: f_msg.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(3)?;
        writer.key(0)?;
        writer.u64(self.f_data)?;
        writer.key(1)?;
        writer.str(self.f_bootable)?;
        writer.key(2)?;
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
        const KEYS: &[i64] = &[0, 1, 2, 3];
        let mut f_count = None;
        let mut f_mtu = None;
        let mut f_upgrade = None;
        let mut f_bootable = None;
        let mut entries = reader.map()?;
        let mut seen = 0;
        while let Some(field) = reader.field(&mut entries, KEYS, &mut seen, Reader::skip_entry)? {
            match field {
                0 => f_count = Some(reader.option_u32()?),
                1 => f_mtu = Some(reader.bool()?),
                2 => f_upgrade = Some(reader.str()?),
                3 => f_bootable = Some(reader.option_u32()?),
                _ => {}
            }
        }
        Ok(Self {
            f_count: f_count.flatten(),
            f_mtu: f_mtu.ok_or(ErrorKind::MissingField)?,
            f_upgrade: f_upgrade.ok_or(ErrorKind::MissingField)?,
            f_bootable: f_bootable.flatten(),
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(2 + u64::from(self.f_count.is_some()) + u64::from(self.f_bootable.is_some()))?;
        if let Some(value) = self.f_count {
            writer.key(0)?;
            writer.u32(value)?;
        }
        writer.key(1)?;
        writer.bool(self.f_mtu)?;
        writer.key(2)?;
        writer.str(self.f_upgrade)?;
        if let Some(value) = self.f_bootable {
            writer.key(3)?;
            writer.u32(value)?;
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
        const KEYS: &[i64] = &[0, 1, 2, 3];
        let mut f_version = None;
        let mut f_sha = None;
        let mut f_ts = None;
        let mut f_pending = None;
        let mut entries = reader.map()?;
        let mut seen = 0;
        while let Some(field) = reader.field(&mut entries, KEYS, &mut seen, Reader::skip_entry)? {
            match field {
                0 => f_version = Some(reader.bool()?),
                1 => f_sha = Some(reader.u64()?),
                2 => f_ts = Some(reader.u32()?),
                3 => f_pending = Some(reader.u32()?),
                _ => {}
            }
        }
        Ok(Self {
            f_version: f_version.ok_or(ErrorKind::MissingField)?,
            f_sha: f_sha.ok_or(ErrorKind::MissingField)?,
            f_ts: f_ts.ok_or(ErrorKind::MissingField)?,
            f_pending: f_pending.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(4)?;
        writer.key(0)?;
        writer.bool(self.f_version)?;
        writer.key(1)?;
        writer.u64(self.f_sha)?;
        writer.key(2)?;
        writer.u32(self.f_ts)?;
        writer.key(3)?;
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
        const KEYS: &[i64] = &[0, 1, 2, 3, 4];
        let mut f_ts = None;
        let mut f_bootable = None;
        let mut f_status = None;
        let mut f_flags = None;
        let mut f_msg = None;
        let mut entries = reader.map()?;
        let mut seen = 0;
        while let Some(field) = reader.field(&mut entries, KEYS, &mut seen, Reader::skip_entry)? {
            match field {
                0 => f_ts = Some(reader.str()?),
                1 => f_bootable = Some(reader.str()?),
                2 => f_status = Some(reader.option_u32()?),
                3 => f_flags = Some(reader.u32()?),
                4 => f_msg = Some(reader.bytes()?),
                _ => {}
            }
        }
        Ok(Self {
            f_ts: f_ts.ok_or(ErrorKind::MissingField)?,
            f_bootable: f_bootable.ok_or(ErrorKind::MissingField)?,
            f_status: f_status.flatten(),
            f_flags: f_flags.ok_or(ErrorKind::MissingField)?,
            f_msg: f_msg.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(4 + u64::from(self.f_status.is_some()))?;
        writer.key(0)?;
        writer.str(self.f_ts)?;
        writer.key(1)?;
        writer.str(self.f_bootable)?;
        if let Some(value) = self.f_status {
            writer.key(2)?;
            writer.u32(value)?;
        }
        writer.key(3)?;
        writer.u32(self.f_flags)?;
        writer.key(4)?;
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
        const KEYS: &[i64] = &[0, 1, 2];
        let mut f_permanent = None;
        let mut f_value = None;
        let mut f_rsn = None;
        let mut entries = reader.map()?;
        let mut seen = 0;
        while let Some(field) = reader.field(&mut entries, KEYS, &mut seen, Reader::skip_entry)? {
            match field {
                0 => f_permanent = Some(reader.u32()?),
                1 => f_value = Some(reader.u32()?),
                2 => f_rsn = Some(reader.u64()?),
                _ => {}
            }
        }
        Ok(Self {
            f_permanent: f_permanent.ok_or(ErrorKind::MissingField)?,
            f_value: f_value.ok_or(ErrorKind::MissingField)?,
            f_rsn: f_rsn.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(3)?;
        writer.key(0)?;
        writer.u32(self.f_permanent)?;
        writer.key(1)?;
        writer.u32(self.f_value)?;
        writer.key(2)?;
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
        const KEYS: &[i64] = &[0, 1, 2, 3, 4];
        let mut f_upgrade = None;
        let mut f_pending = None;
        let mut f_group = None;
        let mut f_len = None;
        let mut f_data = None;
        let mut entries = reader.map()?;
        let mut seen = 0;
        while let Some(field) = reader.field(&mut entries, KEYS, &mut seen, Reader::skip_entry)? {
            match field {
                0 => f_upgrade = Some(reader.bytes()?),
                1 => f_pending = Some(reader.option_u32()?),
                2 => f_group = Some(reader.u32()?),
                3 => f_len = Some(reader.i32()?),
                4 => f_data = Some(reader.option_u32()?),
                _ => {}
            }
        }
        Ok(Self {
            f_upgrade: f_upgrade.ok_or(ErrorKind::MissingField)?,
            f_pending: f_pending.flatten(),
            f_group: f_group.ok_or(ErrorKind::MissingField)?,
            f_len: f_len.ok_or(ErrorKind::MissingField)?,
            f_data: f_data.flatten(),
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(3 + u64::from(self.f_pending.is_some()) + u64::from(self.f_data.is_some()))?;
        writer.key(0)?;
        writer.bytes(self.f_upgrade)?;
        if let Some(value) = self.f_pending {
            writer.key(1)?;
            writer.u32(value)?;
        }
        writer.key(2)?;
        writer.u32(self.f_group)?;
        writer.key(3)?;
        writer.i32(self.f_len)?;
        if let Some(value) = self.f_data {
            writer.key(4)?;
            writer.u32(value)?;
        }
        Ok(())
    }
}
fn roundtrip_msg7(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg7>(input, out) }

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
    loop {}
}

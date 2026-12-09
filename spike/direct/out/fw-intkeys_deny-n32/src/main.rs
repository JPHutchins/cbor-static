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

pub struct Msg2<'de> {
    pub f_data: u64,
    pub f_bootable: &'de str,
    pub f_msg: &'de [u8],
}

impl<'de> Direct<'de> for Msg2<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut f_data = None;
        let mut f_bootable = None;
        let mut f_msg = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_data, reader.u64()?)?,
                Key::Uint(1) => Reader::once(&mut f_bootable, reader.str()?)?,
                Key::Uint(2) => Reader::once(&mut f_msg, reader.bytes()?)?,
                _ => return Err(ErrorKind::UnknownField),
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
        let mut f_count = None;
        let mut f_mtu = None;
        let mut f_upgrade = None;
        let mut f_bootable = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_count, reader.option_u32()?)?,
                Key::Uint(1) => Reader::once(&mut f_mtu, reader.bool()?)?,
                Key::Uint(2) => Reader::once(&mut f_upgrade, reader.str()?)?,
                Key::Uint(3) => Reader::once(&mut f_bootable, reader.option_u32()?)?,
                _ => return Err(ErrorKind::UnknownField),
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
        let mut f_version = None;
        let mut f_sha = None;
        let mut f_ts = None;
        let mut f_pending = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_version, reader.bool()?)?,
                Key::Uint(1) => Reader::once(&mut f_sha, reader.u64()?)?,
                Key::Uint(2) => Reader::once(&mut f_ts, reader.u32()?)?,
                Key::Uint(3) => Reader::once(&mut f_pending, reader.u32()?)?,
                _ => return Err(ErrorKind::UnknownField),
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
        let mut f_ts = None;
        let mut f_bootable = None;
        let mut f_status = None;
        let mut f_flags = None;
        let mut f_msg = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_ts, reader.str()?)?,
                Key::Uint(1) => Reader::once(&mut f_bootable, reader.str()?)?,
                Key::Uint(2) => Reader::once(&mut f_status, reader.option_u32()?)?,
                Key::Uint(3) => Reader::once(&mut f_flags, reader.u32()?)?,
                Key::Uint(4) => Reader::once(&mut f_msg, reader.bytes()?)?,
                _ => return Err(ErrorKind::UnknownField),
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
        let mut f_permanent = None;
        let mut f_value = None;
        let mut f_rsn = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_permanent, reader.u32()?)?,
                Key::Uint(1) => Reader::once(&mut f_value, reader.u32()?)?,
                Key::Uint(2) => Reader::once(&mut f_rsn, reader.u64()?)?,
                _ => return Err(ErrorKind::UnknownField),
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
        let mut f_upgrade = None;
        let mut f_pending = None;
        let mut f_group = None;
        let mut f_len = None;
        let mut f_data = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_upgrade, reader.bytes()?)?,
                Key::Uint(1) => Reader::once(&mut f_pending, reader.option_u32()?)?,
                Key::Uint(2) => Reader::once(&mut f_group, reader.u32()?)?,
                Key::Uint(3) => Reader::once(&mut f_len, reader.i32()?)?,
                Key::Uint(4) => Reader::once(&mut f_data, reader.option_u32()?)?,
                _ => return Err(ErrorKind::UnknownField),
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

pub struct Msg8<'de> {
    pub f_bootable: &'de str,
    pub f_pending: u32,
    pub f_upgrade: u32,
    pub f_slot: u64,
}

impl<'de> Direct<'de> for Msg8<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut f_bootable = None;
        let mut f_pending = None;
        let mut f_upgrade = None;
        let mut f_slot = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_bootable, reader.str()?)?,
                Key::Uint(1) => Reader::once(&mut f_pending, reader.u32()?)?,
                Key::Uint(2) => Reader::once(&mut f_upgrade, reader.u32()?)?,
                Key::Uint(3) => Reader::once(&mut f_slot, reader.u64()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_bootable: f_bootable.ok_or(ErrorKind::MissingField)?,
            f_pending: f_pending.ok_or(ErrorKind::MissingField)?,
            f_upgrade: f_upgrade.ok_or(ErrorKind::MissingField)?,
            f_slot: f_slot.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(4)?;
        writer.key(0)?;
        writer.str(self.f_bootable)?;
        writer.key(1)?;
        writer.u32(self.f_pending)?;
        writer.key(2)?;
        writer.u32(self.f_upgrade)?;
        writer.key(3)?;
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
        let mut f_seq = None;
        let mut f_bootable = None;
        let mut f_rsn = None;
        let mut f_upgrade = None;
        let mut f_image = None;
        let mut f_id = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_seq, reader.u32()?)?,
                Key::Uint(1) => Reader::once(&mut f_bootable, reader.i32()?)?,
                Key::Uint(2) => Reader::once(&mut f_rsn, reader.option_u32()?)?,
                Key::Uint(3) => Reader::once(&mut f_upgrade, reader.bool()?)?,
                Key::Uint(4) => Reader::once(&mut f_image, reader.option_u32()?)?,
                Key::Uint(5) => Reader::once(&mut f_id, reader.u32()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_seq: f_seq.ok_or(ErrorKind::MissingField)?,
            f_bootable: f_bootable.ok_or(ErrorKind::MissingField)?,
            f_rsn: f_rsn.flatten(),
            f_upgrade: f_upgrade.ok_or(ErrorKind::MissingField)?,
            f_image: f_image.flatten(),
            f_id: f_id.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(4 + u64::from(self.f_rsn.is_some()) + u64::from(self.f_image.is_some()))?;
        writer.key(0)?;
        writer.u32(self.f_seq)?;
        writer.key(1)?;
        writer.i32(self.f_bootable)?;
        if let Some(value) = self.f_rsn {
            writer.key(2)?;
            writer.u32(value)?;
        }
        writer.key(3)?;
        writer.bool(self.f_upgrade)?;
        if let Some(value) = self.f_image {
            writer.key(4)?;
            writer.u32(value)?;
        }
        writer.key(5)?;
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
        let mut f_confirmed = None;
        let mut f_permanent = None;
        let mut f_count = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_confirmed, reader.u32()?)?,
                Key::Uint(1) => Reader::once(&mut f_permanent, reader.u64()?)?,
                Key::Uint(2) => Reader::once(&mut f_count, reader.bool()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_confirmed: f_confirmed.ok_or(ErrorKind::MissingField)?,
            f_permanent: f_permanent.ok_or(ErrorKind::MissingField)?,
            f_count: f_count.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(3)?;
        writer.key(0)?;
        writer.u32(self.f_confirmed)?;
        writer.key(1)?;
        writer.u64(self.f_permanent)?;
        writer.key(2)?;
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
        let mut f_err = None;
        let mut f_mtu = None;
        let mut f_size = None;
        let mut f_value = None;
        let mut f_active = None;
        let mut f_status = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_err, reader.option_u32()?)?,
                Key::Uint(1) => Reader::once(&mut f_mtu, reader.bytes()?)?,
                Key::Uint(2) => Reader::once(&mut f_size, reader.option_u32()?)?,
                Key::Uint(3) => Reader::once(&mut f_value, reader.u64()?)?,
                Key::Uint(4) => Reader::once(&mut f_active, reader.u64()?)?,
                Key::Uint(5) => Reader::once(&mut f_status, reader.bytes()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_err: f_err.flatten(),
            f_mtu: f_mtu.ok_or(ErrorKind::MissingField)?,
            f_size: f_size.flatten(),
            f_value: f_value.ok_or(ErrorKind::MissingField)?,
            f_active: f_active.ok_or(ErrorKind::MissingField)?,
            f_status: f_status.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(4 + u64::from(self.f_err.is_some()) + u64::from(self.f_size.is_some()))?;
        if let Some(value) = self.f_err {
            writer.key(0)?;
            writer.u32(value)?;
        }
        writer.key(1)?;
        writer.bytes(self.f_mtu)?;
        if let Some(value) = self.f_size {
            writer.key(2)?;
            writer.u32(value)?;
        }
        writer.key(3)?;
        writer.u64(self.f_value)?;
        writer.key(4)?;
        writer.u64(self.f_active)?;
        writer.key(5)?;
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
        let mut f_rsn = None;
        let mut f_id = None;
        let mut f_name = None;
        let mut f_buf = None;
        let mut f_bootable = None;
        let mut f_upgrade = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_rsn, reader.bool()?)?,
                Key::Uint(1) => Reader::once(&mut f_id, reader.u32()?)?,
                Key::Uint(2) => Reader::once(&mut f_name, reader.i32()?)?,
                Key::Uint(3) => Reader::once(&mut f_buf, reader.bool()?)?,
                Key::Uint(4) => Reader::once(&mut f_bootable, reader.i32()?)?,
                Key::Uint(5) => Reader::once(&mut f_upgrade, reader.str()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_rsn: f_rsn.ok_or(ErrorKind::MissingField)?,
            f_id: f_id.ok_or(ErrorKind::MissingField)?,
            f_name: f_name.ok_or(ErrorKind::MissingField)?,
            f_buf: f_buf.ok_or(ErrorKind::MissingField)?,
            f_bootable: f_bootable.ok_or(ErrorKind::MissingField)?,
            f_upgrade: f_upgrade.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(6)?;
        writer.key(0)?;
        writer.bool(self.f_rsn)?;
        writer.key(1)?;
        writer.u32(self.f_id)?;
        writer.key(2)?;
        writer.i32(self.f_name)?;
        writer.key(3)?;
        writer.bool(self.f_buf)?;
        writer.key(4)?;
        writer.i32(self.f_bootable)?;
        writer.key(5)?;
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
        let mut f_version = None;
        let mut f_id = None;
        let mut f_size = None;
        let mut f_status = None;
        let mut f_err = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_version, reader.u64()?)?,
                Key::Uint(1) => Reader::once(&mut f_id, reader.str()?)?,
                Key::Uint(2) => Reader::once(&mut f_size, reader.u64()?)?,
                Key::Uint(3) => Reader::once(&mut f_status, reader.str()?)?,
                Key::Uint(4) => Reader::once(&mut f_err, reader.u64()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_version: f_version.ok_or(ErrorKind::MissingField)?,
            f_id: f_id.ok_or(ErrorKind::MissingField)?,
            f_size: f_size.ok_or(ErrorKind::MissingField)?,
            f_status: f_status.ok_or(ErrorKind::MissingField)?,
            f_err: f_err.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(5)?;
        writer.key(0)?;
        writer.u64(self.f_version)?;
        writer.key(1)?;
        writer.str(self.f_id)?;
        writer.key(2)?;
        writer.u64(self.f_size)?;
        writer.key(3)?;
        writer.str(self.f_status)?;
        writer.key(4)?;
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
        let mut f_seq = None;
        let mut f_flags = None;
        let mut f_value = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_seq, reader.str()?)?,
                Key::Uint(1) => Reader::once(&mut f_flags, reader.option_u32()?)?,
                Key::Uint(2) => Reader::once(&mut f_value, reader.u64()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_seq: f_seq.ok_or(ErrorKind::MissingField)?,
            f_flags: f_flags.flatten(),
            f_value: f_value.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(2 + u64::from(self.f_flags.is_some()))?;
        writer.key(0)?;
        writer.str(self.f_seq)?;
        if let Some(value) = self.f_flags {
            writer.key(1)?;
            writer.u32(value)?;
        }
        writer.key(2)?;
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
        let mut f_off = None;
        let mut f_name = None;
        let mut f_ts = None;
        let mut f_len = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_off, reader.u64()?)?,
                Key::Uint(1) => Reader::once(&mut f_name, reader.u64()?)?,
                Key::Uint(2) => Reader::once(&mut f_ts, reader.u32()?)?,
                Key::Uint(3) => Reader::once(&mut f_len, reader.u32()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_off: f_off.ok_or(ErrorKind::MissingField)?,
            f_name: f_name.ok_or(ErrorKind::MissingField)?,
            f_ts: f_ts.ok_or(ErrorKind::MissingField)?,
            f_len: f_len.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(4)?;
        writer.key(0)?;
        writer.u64(self.f_off)?;
        writer.key(1)?;
        writer.u64(self.f_name)?;
        writer.key(2)?;
        writer.u32(self.f_ts)?;
        writer.key(3)?;
        writer.u32(self.f_len)?;
        Ok(())
    }
}
fn roundtrip_msg15(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg15>(input, out) }

pub struct Msg16<'de> {
    pub f_permanent: u32,
    pub f_version: bool,
    pub f_confirmed: &'de [u8],
    pub f_rc: &'de str,
    pub f_active: &'de str,
}

impl<'de> Direct<'de> for Msg16<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut f_permanent = None;
        let mut f_version = None;
        let mut f_confirmed = None;
        let mut f_rc = None;
        let mut f_active = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_permanent, reader.u32()?)?,
                Key::Uint(1) => Reader::once(&mut f_version, reader.bool()?)?,
                Key::Uint(2) => Reader::once(&mut f_confirmed, reader.bytes()?)?,
                Key::Uint(3) => Reader::once(&mut f_rc, reader.str()?)?,
                Key::Uint(4) => Reader::once(&mut f_active, reader.str()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_permanent: f_permanent.ok_or(ErrorKind::MissingField)?,
            f_version: f_version.ok_or(ErrorKind::MissingField)?,
            f_confirmed: f_confirmed.ok_or(ErrorKind::MissingField)?,
            f_rc: f_rc.ok_or(ErrorKind::MissingField)?,
            f_active: f_active.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(5)?;
        writer.key(0)?;
        writer.u32(self.f_permanent)?;
        writer.key(1)?;
        writer.bool(self.f_version)?;
        writer.key(2)?;
        writer.bytes(self.f_confirmed)?;
        writer.key(3)?;
        writer.str(self.f_rc)?;
        writer.key(4)?;
        writer.str(self.f_active)?;
        Ok(())
    }
}
fn roundtrip_msg16(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg16>(input, out) }

pub struct Msg17<'de> {
    pub f_status: &'de str,
    pub f_version: &'de str,
    pub f_bootable: Option<u32>,
    pub f_buf: &'de str,
    pub f_image: i32,
    pub f_value: u32,
}

impl<'de> Direct<'de> for Msg17<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut f_status = None;
        let mut f_version = None;
        let mut f_bootable = None;
        let mut f_buf = None;
        let mut f_image = None;
        let mut f_value = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_status, reader.str()?)?,
                Key::Uint(1) => Reader::once(&mut f_version, reader.str()?)?,
                Key::Uint(2) => Reader::once(&mut f_bootable, reader.option_u32()?)?,
                Key::Uint(3) => Reader::once(&mut f_buf, reader.str()?)?,
                Key::Uint(4) => Reader::once(&mut f_image, reader.i32()?)?,
                Key::Uint(5) => Reader::once(&mut f_value, reader.u32()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_status: f_status.ok_or(ErrorKind::MissingField)?,
            f_version: f_version.ok_or(ErrorKind::MissingField)?,
            f_bootable: f_bootable.flatten(),
            f_buf: f_buf.ok_or(ErrorKind::MissingField)?,
            f_image: f_image.ok_or(ErrorKind::MissingField)?,
            f_value: f_value.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(5 + u64::from(self.f_bootable.is_some()))?;
        writer.key(0)?;
        writer.str(self.f_status)?;
        writer.key(1)?;
        writer.str(self.f_version)?;
        if let Some(value) = self.f_bootable {
            writer.key(2)?;
            writer.u32(value)?;
        }
        writer.key(3)?;
        writer.str(self.f_buf)?;
        writer.key(4)?;
        writer.i32(self.f_image)?;
        writer.key(5)?;
        writer.u32(self.f_value)?;
        Ok(())
    }
}
fn roundtrip_msg17(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg17>(input, out) }

pub struct Msg18<'de> {
    pub f_sha: u64,
    pub f_id: u64,
    pub f_active: bool,
    pub f_hash: &'de str,
}

impl<'de> Direct<'de> for Msg18<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut f_sha = None;
        let mut f_id = None;
        let mut f_active = None;
        let mut f_hash = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_sha, reader.u64()?)?,
                Key::Uint(1) => Reader::once(&mut f_id, reader.u64()?)?,
                Key::Uint(2) => Reader::once(&mut f_active, reader.bool()?)?,
                Key::Uint(3) => Reader::once(&mut f_hash, reader.str()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_sha: f_sha.ok_or(ErrorKind::MissingField)?,
            f_id: f_id.ok_or(ErrorKind::MissingField)?,
            f_active: f_active.ok_or(ErrorKind::MissingField)?,
            f_hash: f_hash.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(4)?;
        writer.key(0)?;
        writer.u64(self.f_sha)?;
        writer.key(1)?;
        writer.u64(self.f_id)?;
        writer.key(2)?;
        writer.bool(self.f_active)?;
        writer.key(3)?;
        writer.str(self.f_hash)?;
        Ok(())
    }
}
fn roundtrip_msg18(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg18>(input, out) }

pub struct Msg19 {
    pub f_status: u32,
    pub f_buf: Option<u32>,
    pub f_name: u64,
}

impl<'de> Direct<'de> for Msg19 {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut f_status = None;
        let mut f_buf = None;
        let mut f_name = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_status, reader.u32()?)?,
                Key::Uint(1) => Reader::once(&mut f_buf, reader.option_u32()?)?,
                Key::Uint(2) => Reader::once(&mut f_name, reader.u64()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_status: f_status.ok_or(ErrorKind::MissingField)?,
            f_buf: f_buf.flatten(),
            f_name: f_name.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(2 + u64::from(self.f_buf.is_some()))?;
        writer.key(0)?;
        writer.u32(self.f_status)?;
        if let Some(value) = self.f_buf {
            writer.key(1)?;
            writer.u32(value)?;
        }
        writer.key(2)?;
        writer.u64(self.f_name)?;
        Ok(())
    }
}
fn roundtrip_msg19(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg19>(input, out) }

pub struct Msg20<'de> {
    pub f_rsn: u32,
    pub f_id: &'de [u8],
    pub f_group: i32,
    pub f_err: Option<u32>,
}

impl<'de> Direct<'de> for Msg20<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut f_rsn = None;
        let mut f_id = None;
        let mut f_group = None;
        let mut f_err = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_rsn, reader.u32()?)?,
                Key::Uint(1) => Reader::once(&mut f_id, reader.bytes()?)?,
                Key::Uint(2) => Reader::once(&mut f_group, reader.i32()?)?,
                Key::Uint(3) => Reader::once(&mut f_err, reader.option_u32()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_rsn: f_rsn.ok_or(ErrorKind::MissingField)?,
            f_id: f_id.ok_or(ErrorKind::MissingField)?,
            f_group: f_group.ok_or(ErrorKind::MissingField)?,
            f_err: f_err.flatten(),
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(3 + u64::from(self.f_err.is_some()))?;
        writer.key(0)?;
        writer.u32(self.f_rsn)?;
        writer.key(1)?;
        writer.bytes(self.f_id)?;
        writer.key(2)?;
        writer.i32(self.f_group)?;
        if let Some(value) = self.f_err {
            writer.key(3)?;
            writer.u32(value)?;
        }
        Ok(())
    }
}
fn roundtrip_msg20(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg20>(input, out) }

pub struct Msg21<'de> {
    pub f_confirmed: bool,
    pub f_flags: &'de [u8],
    pub f_group: u64,
    pub f_version: &'de [u8],
}

impl<'de> Direct<'de> for Msg21<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut f_confirmed = None;
        let mut f_flags = None;
        let mut f_group = None;
        let mut f_version = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_confirmed, reader.bool()?)?,
                Key::Uint(1) => Reader::once(&mut f_flags, reader.bytes()?)?,
                Key::Uint(2) => Reader::once(&mut f_group, reader.u64()?)?,
                Key::Uint(3) => Reader::once(&mut f_version, reader.bytes()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_confirmed: f_confirmed.ok_or(ErrorKind::MissingField)?,
            f_flags: f_flags.ok_or(ErrorKind::MissingField)?,
            f_group: f_group.ok_or(ErrorKind::MissingField)?,
            f_version: f_version.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(4)?;
        writer.key(0)?;
        writer.bool(self.f_confirmed)?;
        writer.key(1)?;
        writer.bytes(self.f_flags)?;
        writer.key(2)?;
        writer.u64(self.f_group)?;
        writer.key(3)?;
        writer.bytes(self.f_version)?;
        Ok(())
    }
}
fn roundtrip_msg21(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg21>(input, out) }

pub struct Msg22<'de> {
    pub f_rc: u64,
    pub f_off: &'de str,
    pub f_seq: u32,
    pub f_active: &'de str,
}

impl<'de> Direct<'de> for Msg22<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut f_rc = None;
        let mut f_off = None;
        let mut f_seq = None;
        let mut f_active = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_rc, reader.u64()?)?,
                Key::Uint(1) => Reader::once(&mut f_off, reader.str()?)?,
                Key::Uint(2) => Reader::once(&mut f_seq, reader.u32()?)?,
                Key::Uint(3) => Reader::once(&mut f_active, reader.str()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_rc: f_rc.ok_or(ErrorKind::MissingField)?,
            f_off: f_off.ok_or(ErrorKind::MissingField)?,
            f_seq: f_seq.ok_or(ErrorKind::MissingField)?,
            f_active: f_active.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(4)?;
        writer.key(0)?;
        writer.u64(self.f_rc)?;
        writer.key(1)?;
        writer.str(self.f_off)?;
        writer.key(2)?;
        writer.u32(self.f_seq)?;
        writer.key(3)?;
        writer.str(self.f_active)?;
        Ok(())
    }
}
fn roundtrip_msg22(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg22>(input, out) }

pub struct Msg23 {
    pub f_buf: i32,
    pub f_msg: bool,
    pub f_data: bool,
    pub f_off: Option<u32>,
    pub f_count: i32,
}

impl<'de> Direct<'de> for Msg23 {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut f_buf = None;
        let mut f_msg = None;
        let mut f_data = None;
        let mut f_off = None;
        let mut f_count = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_buf, reader.i32()?)?,
                Key::Uint(1) => Reader::once(&mut f_msg, reader.bool()?)?,
                Key::Uint(2) => Reader::once(&mut f_data, reader.bool()?)?,
                Key::Uint(3) => Reader::once(&mut f_off, reader.option_u32()?)?,
                Key::Uint(4) => Reader::once(&mut f_count, reader.i32()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_buf: f_buf.ok_or(ErrorKind::MissingField)?,
            f_msg: f_msg.ok_or(ErrorKind::MissingField)?,
            f_data: f_data.ok_or(ErrorKind::MissingField)?,
            f_off: f_off.flatten(),
            f_count: f_count.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(4 + u64::from(self.f_off.is_some()))?;
        writer.key(0)?;
        writer.i32(self.f_buf)?;
        writer.key(1)?;
        writer.bool(self.f_msg)?;
        writer.key(2)?;
        writer.bool(self.f_data)?;
        if let Some(value) = self.f_off {
            writer.key(3)?;
            writer.u32(value)?;
        }
        writer.key(4)?;
        writer.i32(self.f_count)?;
        Ok(())
    }
}
fn roundtrip_msg23(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg23>(input, out) }

pub struct Msg24<'de> {
    pub f_msg: u64,
    pub f_count: &'de str,
    pub f_image: &'de str,
    pub f_slot: u32,
    pub f_err: &'de str,
    pub f_size: &'de [u8],
}

impl<'de> Direct<'de> for Msg24<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut f_msg = None;
        let mut f_count = None;
        let mut f_image = None;
        let mut f_slot = None;
        let mut f_err = None;
        let mut f_size = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_msg, reader.u64()?)?,
                Key::Uint(1) => Reader::once(&mut f_count, reader.str()?)?,
                Key::Uint(2) => Reader::once(&mut f_image, reader.str()?)?,
                Key::Uint(3) => Reader::once(&mut f_slot, reader.u32()?)?,
                Key::Uint(4) => Reader::once(&mut f_err, reader.str()?)?,
                Key::Uint(5) => Reader::once(&mut f_size, reader.bytes()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_msg: f_msg.ok_or(ErrorKind::MissingField)?,
            f_count: f_count.ok_or(ErrorKind::MissingField)?,
            f_image: f_image.ok_or(ErrorKind::MissingField)?,
            f_slot: f_slot.ok_or(ErrorKind::MissingField)?,
            f_err: f_err.ok_or(ErrorKind::MissingField)?,
            f_size: f_size.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(6)?;
        writer.key(0)?;
        writer.u64(self.f_msg)?;
        writer.key(1)?;
        writer.str(self.f_count)?;
        writer.key(2)?;
        writer.str(self.f_image)?;
        writer.key(3)?;
        writer.u32(self.f_slot)?;
        writer.key(4)?;
        writer.str(self.f_err)?;
        writer.key(5)?;
        writer.bytes(self.f_size)?;
        Ok(())
    }
}
fn roundtrip_msg24(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg24>(input, out) }

pub struct Msg25<'de> {
    pub f_value: &'de str,
    pub f_msg: bool,
    pub f_buf: u32,
    pub f_off: &'de [u8],
    pub f_slot: &'de [u8],
    pub f_version: i32,
}

impl<'de> Direct<'de> for Msg25<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut f_value = None;
        let mut f_msg = None;
        let mut f_buf = None;
        let mut f_off = None;
        let mut f_slot = None;
        let mut f_version = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_value, reader.str()?)?,
                Key::Uint(1) => Reader::once(&mut f_msg, reader.bool()?)?,
                Key::Uint(2) => Reader::once(&mut f_buf, reader.u32()?)?,
                Key::Uint(3) => Reader::once(&mut f_off, reader.bytes()?)?,
                Key::Uint(4) => Reader::once(&mut f_slot, reader.bytes()?)?,
                Key::Uint(5) => Reader::once(&mut f_version, reader.i32()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_value: f_value.ok_or(ErrorKind::MissingField)?,
            f_msg: f_msg.ok_or(ErrorKind::MissingField)?,
            f_buf: f_buf.ok_or(ErrorKind::MissingField)?,
            f_off: f_off.ok_or(ErrorKind::MissingField)?,
            f_slot: f_slot.ok_or(ErrorKind::MissingField)?,
            f_version: f_version.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(6)?;
        writer.key(0)?;
        writer.str(self.f_value)?;
        writer.key(1)?;
        writer.bool(self.f_msg)?;
        writer.key(2)?;
        writer.u32(self.f_buf)?;
        writer.key(3)?;
        writer.bytes(self.f_off)?;
        writer.key(4)?;
        writer.bytes(self.f_slot)?;
        writer.key(5)?;
        writer.i32(self.f_version)?;
        Ok(())
    }
}
fn roundtrip_msg25(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg25>(input, out) }

pub struct Msg26<'de> {
    pub f_id: Option<u32>,
    pub f_slot: u32,
    pub f_confirmed: u64,
    pub f_seq: &'de [u8],
}

impl<'de> Direct<'de> for Msg26<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut f_id = None;
        let mut f_slot = None;
        let mut f_confirmed = None;
        let mut f_seq = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_id, reader.option_u32()?)?,
                Key::Uint(1) => Reader::once(&mut f_slot, reader.u32()?)?,
                Key::Uint(2) => Reader::once(&mut f_confirmed, reader.u64()?)?,
                Key::Uint(3) => Reader::once(&mut f_seq, reader.bytes()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_id: f_id.flatten(),
            f_slot: f_slot.ok_or(ErrorKind::MissingField)?,
            f_confirmed: f_confirmed.ok_or(ErrorKind::MissingField)?,
            f_seq: f_seq.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(3 + u64::from(self.f_id.is_some()))?;
        if let Some(value) = self.f_id {
            writer.key(0)?;
            writer.u32(value)?;
        }
        writer.key(1)?;
        writer.u32(self.f_slot)?;
        writer.key(2)?;
        writer.u64(self.f_confirmed)?;
        writer.key(3)?;
        writer.bytes(self.f_seq)?;
        Ok(())
    }
}
fn roundtrip_msg26(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg26>(input, out) }

pub struct Msg27<'de> {
    pub f_flags: i32,
    pub f_rsn: &'de [u8],
    pub f_version: Option<u32>,
    pub f_slot: i32,
    pub f_data: i32,
    pub f_status: i32,
}

impl<'de> Direct<'de> for Msg27<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut f_flags = None;
        let mut f_rsn = None;
        let mut f_version = None;
        let mut f_slot = None;
        let mut f_data = None;
        let mut f_status = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_flags, reader.i32()?)?,
                Key::Uint(1) => Reader::once(&mut f_rsn, reader.bytes()?)?,
                Key::Uint(2) => Reader::once(&mut f_version, reader.option_u32()?)?,
                Key::Uint(3) => Reader::once(&mut f_slot, reader.i32()?)?,
                Key::Uint(4) => Reader::once(&mut f_data, reader.i32()?)?,
                Key::Uint(5) => Reader::once(&mut f_status, reader.i32()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_flags: f_flags.ok_or(ErrorKind::MissingField)?,
            f_rsn: f_rsn.ok_or(ErrorKind::MissingField)?,
            f_version: f_version.flatten(),
            f_slot: f_slot.ok_or(ErrorKind::MissingField)?,
            f_data: f_data.ok_or(ErrorKind::MissingField)?,
            f_status: f_status.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(5 + u64::from(self.f_version.is_some()))?;
        writer.key(0)?;
        writer.i32(self.f_flags)?;
        writer.key(1)?;
        writer.bytes(self.f_rsn)?;
        if let Some(value) = self.f_version {
            writer.key(2)?;
            writer.u32(value)?;
        }
        writer.key(3)?;
        writer.i32(self.f_slot)?;
        writer.key(4)?;
        writer.i32(self.f_data)?;
        writer.key(5)?;
        writer.i32(self.f_status)?;
        Ok(())
    }
}
fn roundtrip_msg27(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg27>(input, out) }

pub struct Msg28<'de> {
    pub f_ts: Option<u32>,
    pub f_upgrade: &'de str,
    pub f_mtu: u64,
}

impl<'de> Direct<'de> for Msg28<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut f_ts = None;
        let mut f_upgrade = None;
        let mut f_mtu = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_ts, reader.option_u32()?)?,
                Key::Uint(1) => Reader::once(&mut f_upgrade, reader.str()?)?,
                Key::Uint(2) => Reader::once(&mut f_mtu, reader.u64()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_ts: f_ts.flatten(),
            f_upgrade: f_upgrade.ok_or(ErrorKind::MissingField)?,
            f_mtu: f_mtu.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(2 + u64::from(self.f_ts.is_some()))?;
        if let Some(value) = self.f_ts {
            writer.key(0)?;
            writer.u32(value)?;
        }
        writer.key(1)?;
        writer.str(self.f_upgrade)?;
        writer.key(2)?;
        writer.u64(self.f_mtu)?;
        Ok(())
    }
}
fn roundtrip_msg28(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg28>(input, out) }

pub struct Msg29 {
    pub f_bootable: Option<u32>,
    pub f_seq: i32,
    pub f_err: u32,
}

impl<'de> Direct<'de> for Msg29 {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut f_bootable = None;
        let mut f_seq = None;
        let mut f_err = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_bootable, reader.option_u32()?)?,
                Key::Uint(1) => Reader::once(&mut f_seq, reader.i32()?)?,
                Key::Uint(2) => Reader::once(&mut f_err, reader.u32()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_bootable: f_bootable.flatten(),
            f_seq: f_seq.ok_or(ErrorKind::MissingField)?,
            f_err: f_err.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(2 + u64::from(self.f_bootable.is_some()))?;
        if let Some(value) = self.f_bootable {
            writer.key(0)?;
            writer.u32(value)?;
        }
        writer.key(1)?;
        writer.i32(self.f_seq)?;
        writer.key(2)?;
        writer.u32(self.f_err)?;
        Ok(())
    }
}
fn roundtrip_msg29(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg29>(input, out) }

pub struct Msg30<'de> {
    pub f_seq: i32,
    pub f_off: u32,
    pub f_group: bool,
    pub f_msg: bool,
    pub f_slot: &'de str,
}

impl<'de> Direct<'de> for Msg30<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut f_seq = None;
        let mut f_off = None;
        let mut f_group = None;
        let mut f_msg = None;
        let mut f_slot = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_seq, reader.i32()?)?,
                Key::Uint(1) => Reader::once(&mut f_off, reader.u32()?)?,
                Key::Uint(2) => Reader::once(&mut f_group, reader.bool()?)?,
                Key::Uint(3) => Reader::once(&mut f_msg, reader.bool()?)?,
                Key::Uint(4) => Reader::once(&mut f_slot, reader.str()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_seq: f_seq.ok_or(ErrorKind::MissingField)?,
            f_off: f_off.ok_or(ErrorKind::MissingField)?,
            f_group: f_group.ok_or(ErrorKind::MissingField)?,
            f_msg: f_msg.ok_or(ErrorKind::MissingField)?,
            f_slot: f_slot.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(5)?;
        writer.key(0)?;
        writer.i32(self.f_seq)?;
        writer.key(1)?;
        writer.u32(self.f_off)?;
        writer.key(2)?;
        writer.bool(self.f_group)?;
        writer.key(3)?;
        writer.bool(self.f_msg)?;
        writer.key(4)?;
        writer.str(self.f_slot)?;
        Ok(())
    }
}
fn roundtrip_msg30(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg30>(input, out) }

pub struct Msg31<'de> {
    pub f_permanent: bool,
    pub f_sha: u64,
    pub f_value: &'de str,
}

impl<'de> Direct<'de> for Msg31<'de> {
    fn decode(reader: &mut Reader<'de>) -> Result<Self, ErrorKind> {
        let mut f_permanent = None;
        let mut f_sha = None;
        let mut f_value = None;
        let mut entries = reader.map()?;
        while entries.next(reader)? {
            match reader.key()? {
                Key::Uint(0) => Reader::once(&mut f_permanent, reader.bool()?)?,
                Key::Uint(1) => Reader::once(&mut f_sha, reader.u64()?)?,
                Key::Uint(2) => Reader::once(&mut f_value, reader.str()?)?,
                _ => return Err(ErrorKind::UnknownField),
            }
        }
        Ok(Self {
            f_permanent: f_permanent.ok_or(ErrorKind::MissingField)?,
            f_sha: f_sha.ok_or(ErrorKind::MissingField)?,
            f_value: f_value.ok_or(ErrorKind::MissingField)?,
        })
    }

    fn encode(&self, writer: &mut Writer<'_>) -> Result<(), ErrorKind> {
        writer.map(3)?;
        writer.key(0)?;
        writer.bool(self.f_permanent)?;
        writer.key(1)?;
        writer.u64(self.f_sha)?;
        writer.key(2)?;
        writer.str(self.f_value)?;
        Ok(())
    }
}
fn roundtrip_msg31(input: &[u8], out: &mut [u8]) -> usize { roundtrip::<Msg31>(input, out) }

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
    black_box(roundtrip_msg16(input, out));
    black_box(roundtrip_msg17(input, out));
    black_box(roundtrip_msg18(input, out));
    black_box(roundtrip_msg19(input, out));
    black_box(roundtrip_msg20(input, out));
    black_box(roundtrip_msg21(input, out));
    black_box(roundtrip_msg22(input, out));
    black_box(roundtrip_msg23(input, out));
    black_box(roundtrip_msg24(input, out));
    black_box(roundtrip_msg25(input, out));
    black_box(roundtrip_msg26(input, out));
    black_box(roundtrip_msg27(input, out));
    black_box(roundtrip_msg28(input, out));
    black_box(roundtrip_msg29(input, out));
    black_box(roundtrip_msg30(input, out));
    black_box(roundtrip_msg31(input, out));
    loop {}
}

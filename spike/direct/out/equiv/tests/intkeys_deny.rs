#![allow(dead_code, clippy::all)]
mod common;

mod engine {
#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg0<'a> {
    #[cbor(key = 0)] pub f_value: bool,
    #[cbor(key = 1)] pub f_buf: bool,
    #[cbor(key = 2)] pub f_confirmed: &'a [u8],
    #[cbor(key = 3)] pub f_len: &'a [u8],
    #[cbor(key = 4)] pub f_rsn: i32,
    #[cbor(key = 5)] pub f_name: bool,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg1 {
    #[cbor(key = 0)] pub f_count: u32,
    #[cbor(key = 1)] pub f_err: i32,
    #[cbor(key = 2)] pub f_status: u32,
    #[cbor(key = 3)] pub f_value: bool,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg2<'a> {
    #[cbor(key = 0)] pub f_data: u64,
    #[cbor(key = 1)] pub f_bootable: &'a str,
    #[cbor(key = 2)] pub f_msg: &'a [u8],
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg3<'a> {
    #[cbor(key = 0, default, skip_serializing_if = "Option::is_none")] pub f_count: Option<u32>,
    #[cbor(key = 1)] pub f_mtu: bool,
    #[cbor(key = 2)] pub f_upgrade: &'a str,
    #[cbor(key = 3, default, skip_serializing_if = "Option::is_none")] pub f_bootable: Option<u32>,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg4 {
    #[cbor(key = 0)] pub f_version: bool,
    #[cbor(key = 1)] pub f_sha: u64,
    #[cbor(key = 2)] pub f_ts: u32,
    #[cbor(key = 3)] pub f_pending: u32,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg5<'a> {
    #[cbor(key = 0)] pub f_ts: &'a str,
    #[cbor(key = 1)] pub f_bootable: &'a str,
    #[cbor(key = 2, default, skip_serializing_if = "Option::is_none")] pub f_status: Option<u32>,
    #[cbor(key = 3)] pub f_flags: u32,
    #[cbor(key = 4)] pub f_msg: &'a [u8],
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg6 {
    #[cbor(key = 0)] pub f_permanent: u32,
    #[cbor(key = 1)] pub f_value: u32,
    #[cbor(key = 2)] pub f_rsn: u64,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg7<'a> {
    #[cbor(key = 0)] pub f_upgrade: &'a [u8],
    #[cbor(key = 1, default, skip_serializing_if = "Option::is_none")] pub f_pending: Option<u32>,
    #[cbor(key = 2)] pub f_group: u32,
    #[cbor(key = 3)] pub f_len: i32,
    #[cbor(key = 4, default, skip_serializing_if = "Option::is_none")] pub f_data: Option<u32>,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg8<'a> {
    #[cbor(key = 0)] pub f_bootable: &'a str,
    #[cbor(key = 1)] pub f_pending: u32,
    #[cbor(key = 2)] pub f_upgrade: u32,
    #[cbor(key = 3)] pub f_slot: u64,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg9 {
    #[cbor(key = 0)] pub f_seq: u32,
    #[cbor(key = 1)] pub f_bootable: i32,
    #[cbor(key = 2, default, skip_serializing_if = "Option::is_none")] pub f_rsn: Option<u32>,
    #[cbor(key = 3)] pub f_upgrade: bool,
    #[cbor(key = 4, default, skip_serializing_if = "Option::is_none")] pub f_image: Option<u32>,
    #[cbor(key = 5)] pub f_id: u32,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg10 {
    #[cbor(key = 0)] pub f_confirmed: u32,
    #[cbor(key = 1)] pub f_permanent: u64,
    #[cbor(key = 2)] pub f_count: bool,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg11<'a> {
    #[cbor(key = 0, default, skip_serializing_if = "Option::is_none")] pub f_err: Option<u32>,
    #[cbor(key = 1)] pub f_mtu: &'a [u8],
    #[cbor(key = 2, default, skip_serializing_if = "Option::is_none")] pub f_size: Option<u32>,
    #[cbor(key = 3)] pub f_value: u64,
    #[cbor(key = 4)] pub f_active: u64,
    #[cbor(key = 5)] pub f_status: &'a [u8],
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg12<'a> {
    #[cbor(key = 0)] pub f_rsn: bool,
    #[cbor(key = 1)] pub f_id: u32,
    #[cbor(key = 2)] pub f_name: i32,
    #[cbor(key = 3)] pub f_buf: bool,
    #[cbor(key = 4)] pub f_bootable: i32,
    #[cbor(key = 5)] pub f_upgrade: &'a str,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg13<'a> {
    #[cbor(key = 0)] pub f_version: u64,
    #[cbor(key = 1)] pub f_id: &'a str,
    #[cbor(key = 2)] pub f_size: u64,
    #[cbor(key = 3)] pub f_status: &'a str,
    #[cbor(key = 4)] pub f_err: u64,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg14<'a> {
    #[cbor(key = 0)] pub f_seq: &'a str,
    #[cbor(key = 1, default, skip_serializing_if = "Option::is_none")] pub f_flags: Option<u32>,
    #[cbor(key = 2)] pub f_value: u64,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg15 {
    #[cbor(key = 0)] pub f_off: u64,
    #[cbor(key = 1)] pub f_name: u64,
    #[cbor(key = 2)] pub f_ts: u32,
    #[cbor(key = 3)] pub f_len: u32,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg16<'a> {
    #[cbor(key = 0)] pub f_permanent: u32,
    #[cbor(key = 1)] pub f_version: bool,
    #[cbor(key = 2)] pub f_confirmed: &'a [u8],
    #[cbor(key = 3)] pub f_rc: &'a str,
    #[cbor(key = 4)] pub f_active: &'a str,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg17<'a> {
    #[cbor(key = 0)] pub f_status: &'a str,
    #[cbor(key = 1)] pub f_version: &'a str,
    #[cbor(key = 2, default, skip_serializing_if = "Option::is_none")] pub f_bootable: Option<u32>,
    #[cbor(key = 3)] pub f_buf: &'a str,
    #[cbor(key = 4)] pub f_image: i32,
    #[cbor(key = 5)] pub f_value: u32,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg18<'a> {
    #[cbor(key = 0)] pub f_sha: u64,
    #[cbor(key = 1)] pub f_id: u64,
    #[cbor(key = 2)] pub f_active: bool,
    #[cbor(key = 3)] pub f_hash: &'a str,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg19 {
    #[cbor(key = 0)] pub f_status: u32,
    #[cbor(key = 1, default, skip_serializing_if = "Option::is_none")] pub f_buf: Option<u32>,
    #[cbor(key = 2)] pub f_name: u64,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg20<'a> {
    #[cbor(key = 0)] pub f_rsn: u32,
    #[cbor(key = 1)] pub f_id: &'a [u8],
    #[cbor(key = 2)] pub f_group: i32,
    #[cbor(key = 3, default, skip_serializing_if = "Option::is_none")] pub f_err: Option<u32>,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg21<'a> {
    #[cbor(key = 0)] pub f_confirmed: bool,
    #[cbor(key = 1)] pub f_flags: &'a [u8],
    #[cbor(key = 2)] pub f_group: u64,
    #[cbor(key = 3)] pub f_version: &'a [u8],
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg22<'a> {
    #[cbor(key = 0)] pub f_rc: u64,
    #[cbor(key = 1)] pub f_off: &'a str,
    #[cbor(key = 2)] pub f_seq: u32,
    #[cbor(key = 3)] pub f_active: &'a str,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg23 {
    #[cbor(key = 0)] pub f_buf: i32,
    #[cbor(key = 1)] pub f_msg: bool,
    #[cbor(key = 2)] pub f_data: bool,
    #[cbor(key = 3, default, skip_serializing_if = "Option::is_none")] pub f_off: Option<u32>,
    #[cbor(key = 4)] pub f_count: i32,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg24<'a> {
    #[cbor(key = 0)] pub f_msg: u64,
    #[cbor(key = 1)] pub f_count: &'a str,
    #[cbor(key = 2)] pub f_image: &'a str,
    #[cbor(key = 3)] pub f_slot: u32,
    #[cbor(key = 4)] pub f_err: &'a str,
    #[cbor(key = 5)] pub f_size: &'a [u8],
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg25<'a> {
    #[cbor(key = 0)] pub f_value: &'a str,
    #[cbor(key = 1)] pub f_msg: bool,
    #[cbor(key = 2)] pub f_buf: u32,
    #[cbor(key = 3)] pub f_off: &'a [u8],
    #[cbor(key = 4)] pub f_slot: &'a [u8],
    #[cbor(key = 5)] pub f_version: i32,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg26<'a> {
    #[cbor(key = 0, default, skip_serializing_if = "Option::is_none")] pub f_id: Option<u32>,
    #[cbor(key = 1)] pub f_slot: u32,
    #[cbor(key = 2)] pub f_confirmed: u64,
    #[cbor(key = 3)] pub f_seq: &'a [u8],
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg27<'a> {
    #[cbor(key = 0)] pub f_flags: i32,
    #[cbor(key = 1)] pub f_rsn: &'a [u8],
    #[cbor(key = 2, default, skip_serializing_if = "Option::is_none")] pub f_version: Option<u32>,
    #[cbor(key = 3)] pub f_slot: i32,
    #[cbor(key = 4)] pub f_data: i32,
    #[cbor(key = 5)] pub f_status: i32,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg28<'a> {
    #[cbor(key = 0, default, skip_serializing_if = "Option::is_none")] pub f_ts: Option<u32>,
    #[cbor(key = 1)] pub f_upgrade: &'a str,
    #[cbor(key = 2)] pub f_mtu: u64,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg29 {
    #[cbor(key = 0, default, skip_serializing_if = "Option::is_none")] pub f_bootable: Option<u32>,
    #[cbor(key = 1)] pub f_seq: i32,
    #[cbor(key = 2)] pub f_err: u32,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg30<'a> {
    #[cbor(key = 0)] pub f_seq: i32,
    #[cbor(key = 1)] pub f_off: u32,
    #[cbor(key = 2)] pub f_group: bool,
    #[cbor(key = 3)] pub f_msg: bool,
    #[cbor(key = 4)] pub f_slot: &'a str,
}

#[derive(cbor_static::Cbor)]
#[serde(deny_unknown_fields)]
#[derive(Debug)]
pub struct Msg31<'a> {
    #[cbor(key = 0)] pub f_permanent: bool,
    #[cbor(key = 1)] pub f_sha: u64,
    #[cbor(key = 2)] pub f_value: &'a str,
}

}

mod direct_types {
use cbor_static::ErrorKind;
use cbor_static::__private::direct::{Direct, Key, Reader, Writer};

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

#[derive(Debug)]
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

}

#[test]
fn msg0() {
    let values = [engine::Msg0 { f_value: true, f_buf: false, f_confirmed: &[], f_len: &[], f_rsn: -2147483648, f_name: false }, engine::Msg0 { f_value: false, f_buf: true, f_confirmed: &[151], f_len: &[], f_rsn: -256, f_name: true }, engine::Msg0 { f_value: true, f_buf: false, f_confirmed: &[], f_len: &[239, 82, 251, 173, 0, 81, 170, 249, 78, 163, 129, 18, 186, 84, 222, 250, 141, 91, 239, 222, 164, 111, 189, 62, 8, 71, 139, 149, 185, 136, 80, 9, 170, 90, 118, 91, 80, 175, 175, 197], f_rsn: 0, f_name: false }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg0, direct_types::Msg0>(bytes));
}

#[test]
fn msg1() {
    let values = [engine::Msg1 { f_count: 4294967295, f_err: -1, f_status: 256, f_value: false }, engine::Msg1 { f_count: 65535, f_err: -25, f_status: 4294967295, f_value: true }, engine::Msg1 { f_count: 4294967295, f_err: -1, f_status: 0, f_value: false }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg1, direct_types::Msg1>(bytes));
}

#[test]
fn msg2() {
    let values = [engine::Msg2 { f_data: 0, f_bootable: "k", f_msg: &[100, 103, 191, 48, 147, 224, 60, 33, 82, 237, 119, 41, 71, 129, 1, 66, 59, 17, 153, 20, 22, 103, 164, 112, 46, 149, 113, 238, 129, 17, 24, 230, 121, 16, 142, 217, 220, 102, 215, 70] }, engine::Msg2 { f_data: 18446744073709551615, f_bootable: "VRcgnoOQomvbuDjxahIHoYDZ", f_msg: &[71, 97, 102, 90, 47, 155, 220, 62, 83, 130, 113, 104, 27, 75, 90, 72, 118, 12, 215, 91, 235, 244, 116, 1, 8, 73, 177, 89, 42, 66, 32, 130, 9, 182, 87, 208, 48, 149, 110, 203] }, engine::Msg2 { f_data: 4294967295, f_bootable: "aSResgDoiWCUvAxwsOPTazWm", f_msg: &[41, 242, 171, 204, 170, 120, 142, 22, 30, 21, 19, 106, 220, 98, 207, 193, 250, 152, 4, 192, 119, 49, 153, 72] }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg2, direct_types::Msg2>(bytes));
}

#[test]
fn msg3() {
    let values = [engine::Msg3 { f_count: Some(256), f_mtu: false, f_upgrade: "u", f_bootable: None }, engine::Msg3 { f_count: None, f_mtu: true, f_upgrade: "TiYAAOnBkAdPbBlgrzwDDei", f_bootable: Some(255) }, engine::Msg3 { f_count: Some(65535), f_mtu: false, f_upgrade: "", f_bootable: None }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg3, direct_types::Msg3>(bytes));
}

#[test]
fn msg4() {
    let values = [engine::Msg4 { f_version: true, f_sha: 4294967296, f_ts: 0, f_pending: 65536 }, engine::Msg4 { f_version: false, f_sha: 18446744073709551615, f_ts: 4294967295, f_pending: 4294967295 }, engine::Msg4 { f_version: true, f_sha: 18446744073709551615, f_ts: 256, f_pending: 256 }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg4, direct_types::Msg4>(bytes));
}

#[test]
fn msg5() {
    let values = [engine::Msg5 { f_ts: "qfXOtEedXlUOLqbhgbyESvkT", f_bootable: "t", f_status: Some(255), f_flags: 65536, f_msg: &[193] }, engine::Msg5 { f_ts: "IfFhAYArKWkNbyUOqdoZxQTEzaXMrP", f_bootable: "JNLizAtAaicYIbFAcwiBQPu", f_status: None, f_flags: 0, f_msg: &[] }, engine::Msg5 { f_ts: "", f_bootable: "", f_status: Some(0), f_flags: 65536, f_msg: &[] }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg5, direct_types::Msg5>(bytes));
}

#[test]
fn msg6() {
    let values = [engine::Msg6 { f_permanent: 0, f_value: 256, f_rsn: 65535 }, engine::Msg6 { f_permanent: 65536, f_value: 24, f_rsn: 0 }, engine::Msg6 { f_permanent: 23, f_value: 23, f_rsn: 0 }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg6, direct_types::Msg6>(bytes));
}

#[test]
fn msg7() {
    let values = [engine::Msg7 { f_upgrade: &[], f_pending: None, f_group: 255, f_len: 2147483647, f_data: Some(255) }, engine::Msg7 { f_upgrade: &[109], f_pending: Some(24), f_group: 24, f_len: 100, f_data: None }, engine::Msg7 { f_upgrade: &[171], f_pending: None, f_group: 256, f_len: -25, f_data: Some(4294967295) }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg7, direct_types::Msg7>(bytes));
}

#[test]
fn msg8() {
    let values = [engine::Msg8 { f_bootable: "vzdnKXMGFZflEfHfKUYcwRO", f_pending: 65535, f_upgrade: 23, f_slot: 18446744073709551615 }, engine::Msg8 { f_bootable: "iUrfmkgscIHxGHlEBKGUPvXBWEkYQb", f_pending: 24, f_upgrade: 255, f_slot: 24 }, engine::Msg8 { f_bootable: "qtCEUlBwCoNInydvAaFNgJWU", f_pending: 256, f_upgrade: 65536, f_slot: 18446744073709551615 }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg8, direct_types::Msg8>(bytes));
}

#[test]
fn msg9() {
    let values = [engine::Msg9 { f_seq: 4294967295, f_bootable: -1, f_rsn: Some(256), f_upgrade: false, f_image: Some(256), f_id: 255 }, engine::Msg9 { f_seq: 24, f_bootable: 0, f_rsn: None, f_upgrade: true, f_image: None, f_id: 23 }, engine::Msg9 { f_seq: 256, f_bootable: -2147483648, f_rsn: Some(256), f_upgrade: false, f_image: Some(65535), f_id: 65536 }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg9, direct_types::Msg9>(bytes));
}

#[test]
fn msg10() {
    let values = [engine::Msg10 { f_confirmed: 255, f_permanent: 0, f_count: true }, engine::Msg10 { f_confirmed: 24, f_permanent: 256, f_count: false }, engine::Msg10 { f_confirmed: 255, f_permanent: 24, f_count: true }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg10, direct_types::Msg10>(bytes));
}

#[test]
fn msg11() {
    let values = [engine::Msg11 { f_err: Some(65535), f_mtu: &[210, 43, 62, 248, 17, 172, 118, 19, 92, 254, 32, 125, 49, 208, 1, 23, 226, 73, 124, 232, 130, 149, 14, 229], f_size: Some(65536), f_value: 255, f_active: 256, f_status: &[] }, engine::Msg11 { f_err: None, f_mtu: &[182, 10, 64, 71, 195, 31, 224, 161, 115, 209, 247, 49, 34, 150, 179, 63, 252, 240, 215, 146, 46, 27, 208, 72, 167, 155, 152, 168, 250, 146, 52, 47, 40, 190, 60, 198, 68, 57, 229, 118], f_size: None, f_value: 4294967295, f_active: 65535, f_status: &[] }, engine::Msg11 { f_err: Some(255), f_mtu: &[], f_size: Some(23), f_value: 4294967295, f_active: 255, f_status: &[164, 168, 130, 246, 108, 212, 91, 238, 41, 26, 119, 80, 116, 109, 171, 63, 18, 174, 44, 217, 162, 110, 35, 31] }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg11, direct_types::Msg11>(bytes));
}

#[test]
fn msg12() {
    let values = [engine::Msg12 { f_rsn: true, f_id: 0, f_name: 2147483647, f_buf: false, f_bootable: -1, f_upgrade: "t" }, engine::Msg12 { f_rsn: false, f_id: 4294967295, f_name: -25, f_buf: true, f_bootable: -24, f_upgrade: "y" }, engine::Msg12 { f_rsn: true, f_id: 255, f_name: -25, f_buf: false, f_bootable: -25, f_upgrade: "XSKODmSwEGKnmxTRlngSNyC" }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg12, direct_types::Msg12>(bytes));
}

#[test]
fn msg13() {
    let values = [engine::Msg13 { f_version: 255, f_id: "", f_size: 256, f_status: "x", f_err: 256 }, engine::Msg13 { f_version: 18446744073709551615, f_id: "EuaIsukCPugWWheobBjrFUF", f_size: 24, f_status: "McNULeHBxgVFZxLfmowGrrr", f_err: 65536 }, engine::Msg13 { f_version: 256, f_id: "dRblUZmTeyPTrCXzDJDxvgl", f_size: 65535, f_status: "B", f_err: 0 }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg13, direct_types::Msg13>(bytes));
}

#[test]
fn msg14() {
    let values = [engine::Msg14 { f_seq: "R", f_flags: None, f_value: 4294967296 }, engine::Msg14 { f_seq: "UtMgzSEUjZdPzXlgnEqyOpmXIzdAbv", f_flags: Some(255), f_value: 0 }, engine::Msg14 { f_seq: "WtyLBuBfINqHanXUEjQISzMqYZfnGi", f_flags: None, f_value: 23 }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg14, direct_types::Msg14>(bytes));
}

#[test]
fn msg15() {
    let values = [engine::Msg15 { f_off: 4294967296, f_name: 24, f_ts: 4294967295, f_len: 24 }, engine::Msg15 { f_off: 0, f_name: 4294967295, f_ts: 256, f_len: 4294967295 }, engine::Msg15 { f_off: 24, f_name: 65535, f_ts: 24, f_len: 256 }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg15, direct_types::Msg15>(bytes));
}

#[test]
fn msg16() {
    let values = [engine::Msg16 { f_permanent: 4294967295, f_version: false, f_confirmed: &[7, 254, 122, 7, 65, 15, 152, 132, 94, 16, 220, 82, 245, 106, 56, 129, 240, 151, 6, 137, 119, 44, 140, 170], f_rc: "coeLteObGjGhvrpUMjOpoSgp", f_active: "qBzrIsOZjQdKRxkTSiTTnWu" }, engine::Msg16 { f_permanent: 255, f_version: true, f_confirmed: &[75], f_rc: "I", f_active: "wQMZxsFwmUItonnPJHOuSbQwMgwKwm" }, engine::Msg16 { f_permanent: 4294967295, f_version: false, f_confirmed: &[80], f_rc: "rVDlubzTWKSmpWSPlKtOJyRvEeCkvw", f_active: "" }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg16, direct_types::Msg16>(bytes));
}

#[test]
fn msg17() {
    let values = [engine::Msg17 { f_status: "cKxKWyMyHigCsuVWhFqyXLPKZcZVsF", f_version: "o", f_bootable: Some(256), f_buf: "MpdFQoRRreKNWZDBZDwMjosrSsJMzY", f_image: -25, f_value: 23 }, engine::Msg17 { f_status: "jDMtPoNTugIWjgCcMehZDkw", f_version: "wuWQzMmHVFXstZgPZNaQPny", f_bootable: None, f_buf: "q", f_image: -2147483648, f_value: 256 }, engine::Msg17 { f_status: "", f_version: "oYmfGqfgisCALdRqzCoPtczCawssdA", f_bootable: Some(24), f_buf: "YPehjTYGRwPewTlfavwewNZ", f_image: -2147483648, f_value: 255 }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg17, direct_types::Msg17>(bytes));
}

#[test]
fn msg18() {
    let values = [engine::Msg18 { f_sha: 23, f_id: 65535, f_active: true, f_hash: "rDPNUJuqygfiUuFiljLvFvN" }, engine::Msg18 { f_sha: 24, f_id: 23, f_active: false, f_hash: "a" }, engine::Msg18 { f_sha: 65536, f_id: 0, f_active: true, f_hash: "eWDAUQHDGxlyiwyMksDyQYPIUfAEMU" }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg18, direct_types::Msg18>(bytes));
}

#[test]
fn msg19() {
    let values = [engine::Msg19 { f_status: 65535, f_buf: None, f_name: 65535 }, engine::Msg19 { f_status: 255, f_buf: Some(65536), f_name: 65535 }, engine::Msg19 { f_status: 65535, f_buf: None, f_name: 0 }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg19, direct_types::Msg19>(bytes));
}

#[test]
fn msg20() {
    let values = [engine::Msg20 { f_rsn: 4294967295, f_id: &[96, 185, 26, 253, 208, 2, 242, 125, 45, 68, 246, 7, 227, 157, 183, 55, 127, 65, 208, 3, 26, 130, 103, 55], f_group: -25, f_err: None }, engine::Msg20 { f_rsn: 0, f_id: &[], f_group: -2147483648, f_err: Some(0) }, engine::Msg20 { f_rsn: 65535, f_id: &[155], f_group: -1, f_err: None }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg20, direct_types::Msg20>(bytes));
}

#[test]
fn msg21() {
    let values = [engine::Msg21 { f_confirmed: true, f_flags: &[223], f_group: 23, f_version: &[] }, engine::Msg21 { f_confirmed: false, f_flags: &[200, 166, 57, 110, 212, 137, 30, 49, 109, 81, 89, 172, 77, 202, 245, 154, 133, 218, 253, 178, 150, 150, 77, 144, 158, 116, 31, 225, 136, 195, 254, 69, 92, 86, 107, 164, 247, 118, 225, 36], f_group: 256, f_version: &[] }, engine::Msg21 { f_confirmed: true, f_flags: &[65, 232, 86, 189, 81, 140, 44, 176, 39, 204, 51, 160, 106, 138, 252, 246, 174, 252, 190, 97, 0, 255, 199, 95, 19, 84, 55, 112, 14, 41, 140, 200, 132, 20, 117, 196, 166, 158, 199, 162], f_group: 18446744073709551615, f_version: &[219] }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg21, direct_types::Msg21>(bytes));
}

#[test]
fn msg22() {
    let values = [engine::Msg22 { f_rc: 65535, f_off: "", f_seq: 65535, f_active: "lpJCFdjErOeiWhFBAmSBEyYzPfZGTn" }, engine::Msg22 { f_rc: 18446744073709551615, f_off: "KQsQimtrCCohPKgXIJMawPCz", f_seq: 24, f_active: "lJrBLyrvEuWJYAoAkoPOnkjx" }, engine::Msg22 { f_rc: 0, f_off: "ujejBzgRQwxRbUWGgIxtYNidKrkjdA", f_seq: 256, f_active: "QxSzxFbdzpPizurBhHibwkJdCdTFKu" }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg22, direct_types::Msg22>(bytes));
}

#[test]
fn msg23() {
    let values = [engine::Msg23 { f_buf: -2147483648, f_msg: false, f_data: true, f_off: None, f_count: -2147483648 }, engine::Msg23 { f_buf: -25, f_msg: true, f_data: false, f_off: Some(65536), f_count: -2147483648 }, engine::Msg23 { f_buf: -2147483648, f_msg: false, f_data: true, f_off: None, f_count: 0 }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg23, direct_types::Msg23>(bytes));
}

#[test]
fn msg24() {
    let values = [engine::Msg24 { f_msg: 0, f_count: "", f_image: "XavDWrnqPlCfYmYZwEKboZNmhpywep", f_slot: 65536, f_err: "ztKrwmAYkcIWhRqUelWwrrH", f_size: &[140] }, engine::Msg24 { f_msg: 18446744073709551615, f_count: "AjsNwfjxQggwidUKtbYnPqgtoIdRGg", f_image: "", f_slot: 4294967295, f_err: "ubgEvhRshfTigkrrXGGwEnnZ", f_size: &[82, 47, 16, 255, 232, 44, 235, 55, 35, 246, 137, 41, 174, 224, 43, 199, 46, 60, 110, 5, 184, 56, 145, 119] }, engine::Msg24 { f_msg: 0, f_count: "zhOYtnPhEcSwnnGZmCOWlUO", f_image: "ZSmAmkKibQnSSxoMtBurugDq", f_slot: 65536, f_err: "RgjqKwPhZbZUTHdkOERMufXw", f_size: &[37] }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg24, direct_types::Msg24>(bytes));
}

#[test]
fn msg25() {
    let values = [engine::Msg25 { f_value: "HhAXjVIuUBMfncJVPFpqLZVpEjYYYJ", f_msg: false, f_buf: 23, f_off: &[169, 167, 69, 122, 54, 66, 99, 64, 178, 72, 213, 31, 234, 21, 237, 170, 77, 170, 240, 123, 244, 96, 162, 109], f_slot: &[], f_version: 2147483647 }, engine::Msg25 { f_value: "O", f_msg: true, f_buf: 256, f_off: &[22, 198, 66, 192, 187, 161, 226, 210, 241, 143, 232, 165, 112, 189, 207, 215, 68, 191, 211, 180, 37, 199, 113, 121, 81, 61, 237, 53, 128, 98, 114, 200, 244, 171, 5, 41, 251, 210, 45, 85], f_slot: &[167, 93, 167, 180, 122, 149, 90, 16, 51, 75, 25, 58, 202, 134, 253, 153, 248, 37, 150, 14, 101, 151, 153, 109, 25, 157, 222, 96, 166, 53, 18, 135, 17, 136, 246, 56, 243, 244, 23, 161], f_version: -2147483648 }, engine::Msg25 { f_value: "TGYYjxKDoIDoIiUmOQzXbXff", f_msg: false, f_buf: 24, f_off: &[78], f_slot: &[142, 6, 255, 113, 135, 225, 77, 241, 213, 178, 150, 119, 161, 49, 155, 104, 213, 102, 207, 1, 92, 28, 204, 73, 33, 37, 117, 20, 31, 95, 18, 213, 66, 202, 141, 131, 190, 189, 226, 140], f_version: -1 }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg25, direct_types::Msg25>(bytes));
}

#[test]
fn msg26() {
    let values = [engine::Msg26 { f_id: Some(24), f_slot: 0, f_confirmed: 23, f_seq: &[62, 189, 125, 88, 70, 58, 99, 76, 57, 86, 148, 2, 182, 32, 2, 239, 188, 56, 202, 251, 54, 215, 102, 157, 183, 138, 152, 99, 29, 44, 157, 145, 138, 182, 97, 8, 204, 238, 234, 225] }, engine::Msg26 { f_id: None, f_slot: 4294967295, f_confirmed: 24, f_seq: &[210, 80, 36, 52, 48, 76, 99, 222, 76, 147, 95, 245, 72, 238, 179, 102, 32, 124, 26, 250, 75, 90, 159, 40] }, engine::Msg26 { f_id: Some(0), f_slot: 65535, f_confirmed: 24, f_seq: &[68, 156, 191, 75, 140, 13, 219, 91, 100, 243, 191, 119, 67, 236, 145, 41, 183, 92, 194, 245, 67, 104, 223, 12] }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg26, direct_types::Msg26>(bytes));
}

#[test]
fn msg27() {
    let values = [engine::Msg27 { f_flags: -24, f_rsn: &[], f_version: Some(255), f_slot: 100, f_data: 2147483647, f_status: -25 }, engine::Msg27 { f_flags: 100, f_rsn: &[238, 192, 207, 248, 105, 115, 89, 187, 106, 246, 54, 206, 191, 191, 219, 219, 131, 192, 173, 184, 221, 211, 223, 136], f_version: None, f_slot: 2147483647, f_data: -256, f_status: -24 }, engine::Msg27 { f_flags: 2147483647, f_rsn: &[113], f_version: Some(255), f_slot: -25, f_data: -2147483648, f_status: -256 }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg27, direct_types::Msg27>(bytes));
}

#[test]
fn msg28() {
    let values = [engine::Msg28 { f_ts: Some(4294967295), f_upgrade: "", f_mtu: 0 }, engine::Msg28 { f_ts: None, f_upgrade: "efHTfJkcXCBqvYdcKQwLuFL", f_mtu: 18446744073709551615 }, engine::Msg28 { f_ts: Some(65536), f_upgrade: "FpGtacRQnIKDmamqKpieRLgrwfvDaA", f_mtu: 24 }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg28, direct_types::Msg28>(bytes));
}

#[test]
fn msg29() {
    let values = [engine::Msg29 { f_bootable: Some(256), f_seq: -1, f_err: 255 }, engine::Msg29 { f_bootable: None, f_seq: -25, f_err: 4294967295 }, engine::Msg29 { f_bootable: Some(65536), f_seq: -25, f_err: 0 }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg29, direct_types::Msg29>(bytes));
}

#[test]
fn msg30() {
    let values = [engine::Msg30 { f_seq: 0, f_off: 0, f_group: true, f_msg: false, f_slot: "MiXDUziofFZRgILUuLccUlvx" }, engine::Msg30 { f_seq: -2147483648, f_off: 65536, f_group: false, f_msg: true, f_slot: "" }, engine::Msg30 { f_seq: -25, f_off: 255, f_group: true, f_msg: false, f_slot: "QbxJUzYnMQrQMcInenxgoXE" }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg30, direct_types::Msg30>(bytes));
}

#[test]
fn msg31() {
    let values = [engine::Msg31 { f_permanent: true, f_sha: 65536, f_value: "" }, engine::Msg31 { f_permanent: false, f_sha: 24, f_value: "DNGUIisogDJVFFcmmImywkszpqlsAq" }, engine::Msg31 { f_permanent: true, f_sha: 24, f_value: "PobbirKFmGnGoVatqpyTKPMrKNLoPT" }];
    common::check(&values.map(|v| common::encoded(&v)), common::Form::Integer, |bytes: &[u8]| common::same::<engine::Msg31, direct_types::Msg31>(bytes));
}

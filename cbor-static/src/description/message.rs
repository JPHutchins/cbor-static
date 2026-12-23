//! Compile-time messages that name the fields or variants at fault.

const CAPACITY: usize = 512;

pub struct Message {
    text: [u8; CAPACITY],
    len: usize,
}

impl Message {
    pub const fn of(parts: &[&str]) -> Self {
        let mut message = Self {
            text: [0; CAPACITY],
            len: 0,
        };
        let mut part = 0;
        while part < parts.len() {
            let mut at = 0;
            while at < parts[part].len() && message.len < CAPACITY {
                message.text[message.len] = parts[part].as_bytes()[at];
                (at, message.len) = (at + 1, message.len + 1);
            }
            part += 1;
        }
        message
    }

    pub const fn text(&self) -> &str {
        match str::from_utf8(self.text.split_at(self.len).0) {
            Ok(text) => text,
            Err(_) => "cbor-static: a message outgrew its buffer",
        }
    }
}

/// Fails const evaluation unless `$holds`, naming what `$part`s name.
macro_rules! require {
    ($holds:expr, $($part:expr),+ $(,)?) => {
        if !$holds {
            panic!("{}", $crate::description::message::Message::of(&[$($part),+]).text());
        }
    };
}
pub(super) use require;

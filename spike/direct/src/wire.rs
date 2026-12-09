pub struct Reader<'a> {
    pub buf: &'a [u8],
    pub pos: usize,
}

pub enum Arg {
    Definite(u32),
    Indefinite,
}

impl<'a> Reader<'a> {
    pub fn byte(&mut self) -> Option<u8> {
        let b = *self.buf.get(self.pos)?;
        self.pos += 1;
        Some(b)
    }

    pub fn peek(&self) -> Option<u8> {
        self.buf.get(self.pos).copied()
    }

    pub fn take(&mut self, n: u32) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(usize::try_from(n).ok()?)?;
        let s = self.buf.get(self.pos..end)?;
        self.pos = end;
        Some(s)
    }

    pub fn head(&mut self) -> Option<(u8, Arg)> {
        let b = self.byte()?;
        let info = b & 0x1f;
        let arg = match info {
            0..=23 => Arg::Definite(u32::from(info)),
            24..=27 => Arg::Definite(self.take(1 << (info - 24))?.iter().fold(0u32, |a, &x| {
                if a > 0xff_ffff { u32::MAX } else { a << 8 | u32::from(x) }
            })),
            31 => Arg::Indefinite,
            _ => return None,
        };
        Some((b >> 5, arg))
    }

    pub fn definite(&mut self, major: u8) -> Option<u32> {
        match self.head()? {
            (m, Arg::Definite(n)) if m == major => Some(n),
            _ => None,
        }
    }

    pub fn bool(&mut self) -> Option<bool> {
        match self.byte()? {
            0xf4 => Some(false),
            0xf5 => Some(true),
            _ => None,
        }
    }

    pub fn i32(&mut self) -> Option<i32> {
        match self.head()? {
            (0, Arg::Definite(n)) => i32::try_from(n).ok(),
            (1, Arg::Definite(n)) => i32::try_from(n).ok().map(|n| -1 - n),
            _ => None,
        }
    }

    pub fn bytes(&mut self) -> Option<&'a [u8]> {
        let n = self.definite(2)?;
        self.take(n)
    }

    pub fn end(&self) -> Option<()> {
        (self.pos == self.buf.len()).then_some(())
    }

    pub fn brk(&mut self) -> Option<()> {
        (self.byte()? == 0xff).then_some(())
    }

    #[allow(dead_code)]
    pub fn skip(&mut self, depth: u8) -> Option<()> {
        let depth = depth.checked_sub(1)?;
        match self.head()? {
            (0 | 1, Arg::Definite(_)) => Some(()),
            (2 | 3, Arg::Definite(n)) => self.take(n).map(|_| ()),
            (m @ (2 | 3), Arg::Indefinite) => loop {
                if self.peek()? == 0xff {
                    self.pos += 1;
                    return Some(());
                }
                let n = self.definite(m)?;
                self.take(n)?;
            },
            (m @ (4 | 5), Arg::Definite(n)) => {
                let items = if m == 5 { n.checked_mul(2)? } else { n };
                (0..items).try_for_each(|_| self.skip(depth))
            }
            (4 | 5, Arg::Indefinite) => loop {
                if self.peek()? == 0xff {
                    self.pos += 1;
                    return Some(());
                }
                self.skip(depth)?;
            },
            (6, Arg::Definite(_)) => self.skip(depth),
            (7, Arg::Definite(n)) => (n != 31).then_some(()),
            _ => None,
        }
    }
}

pub struct Writer<'b> {
    pub buf: &'b mut [u8],
    pub pos: usize,
}

impl Writer<'_> {
    pub fn put(&mut self, src: &[u8]) -> Option<()> {
        let end = self.pos.checked_add(src.len())?;
        self.buf.get_mut(self.pos..end)?.copy_from_slice(src);
        self.pos = end;
        Some(())
    }

    pub fn head(&mut self, major: u8, arg: u32) -> Option<()> {
        let be = arg.to_be_bytes();
        let (info, width) = match arg {
            0..=23 => (arg as u8, 0),
            24..=0xff => (24, 1),
            0x100..=0xffff => (25, 2),
            _ => (26, 4),
        };
        self.put(&[major << 5 | info])?;
        self.put(be.get(4 - width..)?)
    }

    pub fn bool(&mut self, v: bool) -> Option<()> {
        self.put(&[if v { 0xf5 } else { 0xf4 }])
    }

    pub fn i32(&mut self, v: i32) -> Option<()> {
        if v < 0 {
            self.head(1, !v as u32)
        } else {
            self.head(0, v as u32)
        }
    }

    pub fn bytes(&mut self, v: &[u8]) -> Option<()> {
        self.head(2, u32::try_from(v.len()).ok()?)?;
        self.put(v)
    }
}

//! Minimal, bounds-checked Borsh reader/writer for the handful of Anchor
//! layouts we decode. We deliberately avoid pulling in `anchor-lang` just to
//! read a few fixed structs.

use solana_pubkey::Pubkey;
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DecodeError {
    #[error("unexpected end of data at offset {offset} (needed {needed} bytes, {remaining} left)")]
    UnexpectedEof { offset: usize, needed: usize, remaining: usize },
    #[error("discriminator mismatch")]
    Discriminator,
    #[error("invalid bool byte {0}")]
    InvalidBool(u8),
    #[error("invalid utf-8 string: {0}")]
    InvalidUtf8(String),
    #[error("string length {0} exceeds limit")]
    StringTooLong(usize),
    #[error("account owner/size mismatch: {0}")]
    Layout(String),
}

/// Upper bound for decoded strings; pump.fun names/symbols/uris are short.
/// Protects us from attacker-controlled huge length prefixes.
const MAX_STRING_LEN: usize = 1024;

pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }

    pub fn is_empty(&self) -> bool {
        self.remaining() == 0
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        if self.remaining() < n {
            return Err(DecodeError::UnexpectedEof {
                offset: self.pos,
                needed: n,
                remaining: self.remaining(),
            });
        }
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    pub fn expect_discriminator(&mut self, disc: &[u8; 8]) -> Result<(), DecodeError> {
        if self.take(8)? != disc {
            return Err(DecodeError::Discriminator);
        }
        Ok(())
    }

    pub fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }

    pub fn bool(&mut self) -> Result<bool, DecodeError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            b => Err(DecodeError::InvalidBool(b)),
        }
    }

    pub fn u64(&mut self) -> Result<u64, DecodeError> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes(b.try_into().expect("len 8")))
    }

    pub fn i64(&mut self) -> Result<i64, DecodeError> {
        let b = self.take(8)?;
        Ok(i64::from_le_bytes(b.try_into().expect("len 8")))
    }

    pub fn pubkey(&mut self) -> Result<Pubkey, DecodeError> {
        let b: [u8; 32] = self.take(32)?.try_into().expect("len 32");
        Ok(Pubkey::new_from_array(b))
    }

    pub fn string(&mut self) -> Result<String, DecodeError> {
        let len = u32::from_le_bytes(self.take(4)?.try_into().expect("len 4")) as usize;
        if len > MAX_STRING_LEN {
            return Err(DecodeError::StringTooLong(len));
        }
        let b = self.take(len)?;
        String::from_utf8(b.to_vec()).map_err(|e| DecodeError::InvalidUtf8(e.to_string()))
    }

    /// Read a trailing field that may be absent on data written before a
    /// protocol upgrade appended it. Returns `None` only if no bytes remain.
    pub fn optional<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, DecodeError>,
    ) -> Result<Option<T>, DecodeError> {
        if self.is_empty() { Ok(None) } else { f(self).map(Some) }
    }
}

/// Writer used for test fixtures and the offline demo source, so demo events
/// go through exactly the same decoding path as live ones.
#[derive(Default)]
pub struct Writer {
    pub buf: Vec<u8>,
}

impl Writer {
    pub fn bytes(&mut self, b: &[u8]) -> &mut Self {
        self.buf.extend_from_slice(b);
        self
    }
    pub fn u8(&mut self, v: u8) -> &mut Self {
        self.bytes(&[v])
    }
    pub fn bool(&mut self, v: bool) -> &mut Self {
        self.u8(v as u8)
    }
    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.bytes(&v.to_le_bytes())
    }
    pub fn i64(&mut self, v: i64) -> &mut Self {
        self.bytes(&v.to_le_bytes())
    }
    pub fn pubkey(&mut self, v: &Pubkey) -> &mut Self {
        self.bytes(v.as_ref())
    }
    pub fn string(&mut self, v: &str) -> &mut Self {
        self.bytes(&(v.len() as u32).to_le_bytes()).bytes(v.as_bytes())
    }
}

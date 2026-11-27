//! Walking a QX file in the order the engine wrote it.

use super::Error;

/// `QX_BINCOMPATIBLE_PTR_STAMP`: the bytes `PTRD`, written where a pointer was set.
pub(super) const PTRD: u32 = u32::from_le_bytes(*b"PTRD");
/// The low half of the third word of every file: `QX_ARCHIVE_VERSION`. The high half says how the
/// data was configured (fixed-point UVs, short normals, byte colours) and is the same in every
/// known file.
const VERSION: u32 = 40;
/// One 16.16 unit.
const FIXED_ONE: f32 = 65536.0;

pub(super) struct Reader<'a> {
    data: &'a [u8],
    pub at: usize,
}

impl<'a> Reader<'a> {
    /// Checks the 12-byte archive header — `QX\0\0`, the kind (`QXT\0`, `QXM\0`, `QXA\0`) and the
    /// version — and stands after it.
    pub fn open(data: &'a [u8], kind: &[u8; 4]) -> Result<Self, Error> {
        if data.len() < 12 || &data[..4] != b"QX\0\0" || &data[4..8] != kind {
            return Err(Error::Signature);
        }
        let mut reader = Self { data, at: 8 };
        let version = reader.u32()?;
        if version & 0xffff != VERSION {
            return Err(Error::Version(version & 0xffff));
        }
        Ok(reader)
    }

    pub fn bytes(&mut self, len: usize) -> Result<&'a [u8], Error> {
        let end = self.at.checked_add(len).ok_or(Error::Truncated { at: usize::MAX })?;
        let bytes = self.data.get(self.at..end).ok_or(Error::Truncated { at: end })?;
        self.at = end;
        Ok(bytes)
    }

    pub fn skip(&mut self, len: usize) -> Result<(), Error> {
        self.bytes(len).map(|_| ())
    }

    pub fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.bytes(1)?[0])
    }

    pub fn u16(&mut self) -> Result<u16, Error> {
        Ok(u16::from_le_bytes(self.bytes(2)?.try_into().unwrap()))
    }

    pub fn u32(&mut self) -> Result<u32, Error> {
        Ok(u32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }

    pub fn i32(&mut self) -> Result<i32, Error> {
        Ok(i32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }

    /// A count that becomes a `usize`, refused when it alone would run past the end of the file:
    /// a damaged count must not turn into a multi-gigabyte allocation.
    pub fn count(&mut self, bytes_each: usize) -> Result<usize, Error> {
        let at = self.at;
        let count = self.u32()? as usize;
        let needed = count.saturating_mul(bytes_each.max(1));
        if needed > self.data.len().saturating_sub(self.at) {
            return Err(Error::Invalid(format!("count {count} at byte {at} is larger than the file")));
        }
        Ok(count)
    }

    /// A 16.16 fixed-point number.
    pub fn fixed(&mut self) -> Result<f32, Error> {
        Ok(self.i32()? as f32 / FIXED_ONE)
    }

    pub fn fixed3(&mut self) -> Result<[f32; 3], Error> {
        Ok([self.fixed()?, self.fixed()?, self.fixed()?])
    }

    /// A pointer slot: whether the pointer was set.
    pub fn pointer(&mut self) -> Result<bool, Error> {
        let at = self.at;
        match self.u32()? {
            PTRD => Ok(true),
            0 => Ok(false),
            _ => Err(Error::Pointer { at }),
        }
    }

    /// An array of pointers, which the exporter writes as one zero word per element before the
    /// elements themselves.
    pub fn pointer_array(&mut self, count: usize) -> Result<(), Error> {
        for _ in 0..count {
            let at = self.at;
            if self.u32()? != 0 {
                return Err(Error::Pointer { at });
            }
        }
        Ok(())
    }

    /// Every block starts on a multiple of four.
    pub fn align(&mut self) -> Result<(), Error> {
        let padding = (4 - self.at % 4) % 4;
        self.skip(padding)
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }
}

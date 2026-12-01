use std::io::Read;

pub(super) struct Reader<'a> {
    input: Box<dyn Read + 'a>,
    pub length: usize,
    pub pos: usize,
    scratch: Vec<u8>,
    pub raw: Option<Vec<u8>>,
}

impl<'a> Reader<'a> {
    pub fn new(input: impl Read + 'a, length: usize) -> Self {
        Self {
            input: Box::new(input),
            length,
            pos: 0,
            scratch: Vec::new(),
            raw: None,
        }
    }

    pub fn take(&mut self, length: usize) -> Result<&[u8], String> {
        let end = self.pos.checked_add(length).ok_or("Byte length overflow")?;
        if end > self.length {
            return Err(format!(
                "Unexpected end of data at byte {} (need {})",
                self.pos, length
            ));
        }
        self.scratch.resize(length, 0);
        self.input
            .read_exact(&mut self.scratch)
            .map_err(|e| format!("Failed to read Ginkgo payload at byte {}: {}", self.pos, e))?;
        if let Some(raw) = &mut self.raw {
            raw.extend_from_slice(&self.scratch);
        }
        self.pos = end;
        Ok(&self.scratch)
    }

    pub fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    pub fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    pub fn i16(&mut self) -> Result<i16, String> {
        Ok(i16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    pub fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    pub fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    pub fn i32(&mut self) -> Result<i32, String> {
        Ok(self.u32()? as i32)
    }
    pub fn i64(&mut self) -> Result<i64, String> {
        Ok(self.u64()? as i64)
    }
    pub fn bool(&mut self) -> Result<bool, String> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            value => Err(format!("Invalid boolean: {}", value)),
        }
    }
    pub fn length(&mut self) -> Result<usize, String> {
        usize::try_from(self.u64()?).map_err(|_| "Length exceeds address space".into())
    }
    pub fn nonnegative(&mut self) -> Result<usize, String> {
        usize::try_from(self.i64()?).map_err(|_| "Negative or oversized function metadata".into())
    }
    pub fn ids(&mut self) -> Result<Vec<u32>, String> {
        let count = self.u32()?;
        (0..count).map(|_| self.u32()).collect()
    }
}

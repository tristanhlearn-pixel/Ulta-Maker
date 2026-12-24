//! Writes zip files that keep Unix permissions, so a Mac application made on Windows still starts.
use flate2::{Compression, Crc, write::DeflateEncoder};
use std::io::{self, Write};

pub struct Zip<W: Write> {
    out: W,
    at: u64,
    dir: Vec<u8>,
    count: u16,
}

impl<W: Write> Zip<W> {
    pub fn new(out: W) -> Self {
        Zip { out, at: 0, dir: Vec::new(), count: 0 }
    }
    pub fn add(&mut self, name: &str, data: &[u8], runs: bool) -> io::Result<()> {
        let mut c = Crc::new();
        c.update(data);
        let mut z = DeflateEncoder::new(Vec::new(), Compression::new(6));
        z.write_all(data)?;
        let packed = z.finish()?;
        let (Ok(a), Ok(b), Ok(at)) = (u32::try_from(packed.len()), u32::try_from(data.len()), u32::try_from(self.at)) else { return Err(io::Error::other("the game is too large for one zip (over 4 GB)")) };
        // Version, flags (UTF-8 names), method, time, date (1 January 2024), sums and sizes.
        let mut h = Vec::new();
        for v in [20u16, 0x0800, 8, 0, 0x5821] { h.extend(v.to_le_bytes()); }
        for v in [c.sum(), a, b] { h.extend(v.to_le_bytes()); }
        h.extend((name.len() as u16).to_le_bytes());
        h.extend(0u16.to_le_bytes());
        let mut l = b"PK\x03\x04".to_vec();
        l.extend(&h);
        l.extend(name.as_bytes());
        self.out.write_all(&l)?;
        self.out.write_all(&packed)?;
        self.at += l.len() as u64 + packed.len() as u64;
        self.dir.extend(b"PK\x01\x02");
        self.dir.extend((3u16 << 8 | 20).to_le_bytes());
        self.dir.extend(&h);
        self.dir.extend([0u8; 6]);
        let mode: u32 = if runs { 0o100755 } else { 0o100644 };
        self.dir.extend((mode << 16).to_le_bytes());
        self.dir.extend(at.to_le_bytes());
        self.dir.extend(name.as_bytes());
        self.count += 1;
        Ok(())
    }
    pub fn finish(mut self) -> io::Result<W> {
        let Ok(at) = u32::try_from(self.at) else { return Err(io::Error::other("the game is too large for one zip (over 4 GB)")) };
        self.out.write_all(&self.dir)?;
        self.out.write_all(b"PK\x05\x06\0\0\0\0")?;
        for v in [self.count, self.count] { self.out.write_all(&v.to_le_bytes())?; }
        self.out.write_all(&(self.dir.len() as u32).to_le_bytes())?;
        self.out.write_all(&at.to_le_bytes())?;
        self.out.write_all(&[0, 0])?;
        Ok(self.out)
    }
}

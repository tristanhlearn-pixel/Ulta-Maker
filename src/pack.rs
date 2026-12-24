//! One compressed file holding many. Used for the library built into the program and for the data of
//! exported games. Also compiled into the build script, so it depends on nothing but `flate2`.
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use std::fs;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path};

/// Ends a program or data file that carries a pack; the pack's length comes just before it.
pub const MARK: &[u8; 16] = b"ULTRA-MAKER-PACK";

pub struct Writer<W: Write> {
    out: ZlibEncoder<W>,
}

impl<W: Write> Writer<W> {
    pub fn new(out: W) -> Self {
        Writer { out: ZlibEncoder::new(out, Compression::new(6)) }
    }
    pub fn add(&mut self, name: &str, data: &[u8]) -> io::Result<()> {
        self.out.write_all(&(name.len() as u32).to_le_bytes())?;
        self.out.write_all(name.as_bytes())?;
        self.out.write_all(&(data.len() as u64).to_le_bytes())?;
        self.out.write_all(data)
    }
    /// Adds a folder's files under `prefix`, in a fixed order. `skip` sees each path relative to `dir`.
    pub fn add_dir(&mut self, dir: &Path, prefix: &str, skip: &dyn Fn(&str) -> bool) -> io::Result<()> {
        let mut list: Vec<_> = fs::read_dir(dir)?.collect::<Result<_, _>>()?;
        list.sort_by_key(|e| e.file_name());
        for e in list {
            let n = e.file_name().to_string_lossy().into_owned();
            if skip(&n) { continue; }
            let name = if prefix.is_empty() { n } else { format!("{prefix}/{n}") };
            if e.path().is_dir() { self.add_dir(&e.path(), &name, skip)? } else { self.add(&name, &fs::read(e.path())?)? }
        }
        Ok(())
    }
    pub fn finish(mut self) -> io::Result<W> {
        self.out.write_all(&0u32.to_le_bytes())?;
        self.out.finish()
    }
}

/// Calls `f` with every file in a pack.
pub fn read(data: impl Read, mut f: impl FnMut(&str, Vec<u8>) -> io::Result<()>) -> io::Result<()> {
    let bad = |m: &str| io::Error::new(io::ErrorKind::InvalidData, m.to_string());
    let mut z = ZlibDecoder::new(io::BufReader::new(data));
    loop {
        let mut n = [0u8; 4];
        z.read_exact(&mut n)?;
        let n = u32::from_le_bytes(n) as usize;
        if n == 0 { return Ok(()); }
        if n > 4096 { return Err(bad("damaged pack")); }
        let mut name = vec![0; n];
        z.read_exact(&mut name)?;
        let name = String::from_utf8(name).map_err(|_| bad("damaged pack"))?;
        let mut len = [0u8; 8];
        z.read_exact(&mut len)?;
        let len = u64::from_le_bytes(len);
        let mut data = Vec::new();
        if (&mut z).take(len).read_to_end(&mut data)? as u64 != len { return Err(bad("pack ends early")); }
        f(&name, data)?;
    }
}

/// Unpacks into a folder. Names that would leave it are refused.
#[allow(dead_code)]
pub fn unpack(data: impl Read, to: &Path) -> io::Result<()> {
    read(data, |name, data| {
        let p = Path::new(name);
        if p.components().any(|c| !matches!(c, Component::Normal(_))) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, format!("unsafe name in pack: {name}")));
        }
        let f = to.join(p);
        if let Some(d) = f.parent() { fs::create_dir_all(d)?; }
        fs::write(f, data)
    })
}

/// Opens the pack at the end of a file, if it carries one. Also gives a number that names its contents.
#[allow(dead_code)]
pub fn attached(file: &Path) -> io::Result<Option<(io::Take<fs::File>, u64)>> {
    let mut f = fs::File::open(file)?;
    let size = f.metadata()?.len();
    if size < 32 { return Ok(None); }
    f.seek(SeekFrom::End(-32))?;
    let mut end = [0u8; 32];
    f.read_exact(&mut end)?;
    if &end[16..] != MARK { return Ok(None); }
    let id = u64::from_le_bytes(end[..8].try_into().unwrap());
    let len = u64::from_le_bytes(end[8..16].try_into().unwrap());
    if len + 32 > size { return Ok(None); }
    f.seek(SeekFrom::Start(size - 32 - len))?;
    Ok(Some((f.take(len), id)))
}

/// Appends a pack to a program or an empty file.
#[allow(dead_code)]
pub fn attach(to: &mut impl Write, pack: &[u8]) -> io::Result<()> {
    use std::hash::Hasher;
    let mut h = std::hash::DefaultHasher::new();
    h.write(pack);
    to.write_all(pack)?;
    to.write_all(&h.finish().to_le_bytes())?;
    to.write_all(&(pack.len() as u64).to_le_bytes())?;
    to.write_all(MARK)
}

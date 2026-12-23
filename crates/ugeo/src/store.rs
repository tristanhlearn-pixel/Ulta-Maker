//! Compact binary form of meshes, for caches. Reading checks every length, so a damaged file gives
//! `None` instead of a broken mesh.
use crate::Geo;
use glam::*;

#[derive(Default)]
pub struct Writer(pub Vec<u8>);

impl Writer {
    pub fn num(&mut self, v: u64) { self.0.extend(v.to_le_bytes()); }
    pub fn text(&mut self, s: &str) { self.num(s.len() as u64); self.0.extend(s.as_bytes()); }
    pub fn floats(&mut self, v: impl ExactSizeIterator<Item = f32>) { self.num(v.len() as u64); v.for_each(|x| self.0.extend(x.to_le_bytes())); }
    fn many<const N: usize>(&mut self, v: impl ExactSizeIterator<Item = [f32; N]>) { self.num(v.len() as u64); v.for_each(|a| a.iter().for_each(|x| self.0.extend(x.to_le_bytes()))); }
    pub fn geo(&mut self, g: &Geo) {
        self.many(g.pos.iter().map(|v| v.to_array()));
        self.many(g.nrm.iter().map(|v| v.to_array()));
        self.many(g.uv.iter().map(|v| v.to_array()));
        self.many(g.col.iter().map(|v| v.to_array()));
        self.many(g.mask.iter().map(|v| v.to_array()));
        self.num(g.idx.len() as u64);
        g.idx.iter().for_each(|i| self.0.extend(i.to_le_bytes()));
        self.num(g.tri_mat.len() as u64);
        g.tri_mat.iter().for_each(|i| self.0.extend(i.to_le_bytes()));
        self.num(g.mats.len() as u64);
        g.mats.iter().for_each(|m| self.text(m));
        self.num(g.joints.len() as u64);
        g.joints.iter().flatten().for_each(|i| self.0.extend(i.to_le_bytes()));
        self.many(g.weights.iter().map(|v| v.to_array()));
        self.num(g.bones.len() as u64);
        g.bones.iter().for_each(|m| self.text(m));
    }
}

pub struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    pub fn num(&mut self) -> Option<u64> { Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?)) }
    /// A count of items at least `size` bytes each, so a corrupt value cannot ask for huge memory.
    pub fn count(&mut self, size: usize) -> Option<usize> { let n = self.num()? as usize; (n.checked_mul(size)? <= self.0.len()).then_some(n) }
    pub fn text(&mut self) -> Option<String> { let n = self.count(1)?; String::from_utf8(self.take(n)?.to_vec()).ok() }
    fn many<const N: usize>(&mut self) -> Option<Vec<[f32; N]>> {
        let n = self.count(N * 4)?;
        Some(self.take(n * N * 4)?.chunks_exact(N * 4).map(|c| std::array::from_fn(|i| f32::from_le_bytes(c[i * 4..i * 4 + 4].try_into().unwrap()))).collect())
    }
    pub fn floats(&mut self) -> Option<Vec<f32>> { Some(self.many::<1>()?.into_iter().map(|a| a[0]).collect()) }
    pub fn geo(&mut self) -> Option<Geo> {
        let mut g = Geo { pos: self.many::<3>()?.into_iter().map(Vec3::from).collect(), nrm: self.many::<3>()?.into_iter().map(Vec3::from).collect(), uv: self.many::<2>()?.into_iter().map(Vec2::from).collect(), col: self.many::<4>()?.into_iter().map(Vec4::from).collect(), mask: self.many::<2>()?.into_iter().map(Vec2::from).collect(), ..Default::default() };
        let n = self.count(4)?;
        g.idx = self.take(n * 4)?.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
        let n = self.count(2)?;
        g.tri_mat = self.take(n * 2)?.chunks_exact(2).map(|c| u16::from_le_bytes(c.try_into().unwrap())).collect();
        g.mats = (0..self.count(8)?).map(|_| self.text()).collect::<Option<_>>()?;
        let n = self.count(8)?;
        g.joints = self.take(n * 8)?.chunks_exact(8).map(|c| std::array::from_fn(|i| u16::from_le_bytes([c[i * 2], c[i * 2 + 1]]))).collect();
        g.weights = self.many::<4>()?.into_iter().map(Vec4::from).collect();
        g.bones = (0..self.count(8)?).map(|_| self.text()).collect::<Option<_>>()?;
        (g.is_empty() || g.validate().is_ok()).then_some(g)
    }
}

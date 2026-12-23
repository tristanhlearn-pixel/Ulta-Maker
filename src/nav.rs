//! Walkable-area grid built from real collision geometry, with paths pulled tight around corners.
//! Each column can hold several floors, so bridges, balconies and interiors work.
use avian3d::prelude::*;
use bevy::prelude::*;
use std::collections::{BinaryHeap, HashMap};

pub struct Grid {
    min: Vec3,
    cell: f32,
    n: IVec2,
    /// Floor heights per column, lowest first.
    floors: Vec<Vec<f32>>,
    /// Links to the eight neighbours: floor index + 1, or 0 for none.
    links: Vec<Vec<[u8; 8]>>,
    /// Which connected area each floor belongs to. No path leads from one area to another.
    area: Vec<Vec<u32>>,
    step: f32,
}

const DIRS: [IVec2; 8] = [IVec2::new(1, 0), IVec2::new(0, 1), IVec2::new(-1, 0), IVec2::new(0, -1), IVec2::new(1, 1), IVec2::new(-1, 1), IVec2::new(-1, -1), IVec2::new(1, -1)];

pub struct Settings {
    pub min: Vec3,
    pub max: Vec3,
    pub cell: f32,
    pub radius: f32,
    pub height: f32,
    pub step: f32,
    pub slope: f32,
}

impl Grid {
    pub fn build(q: &SpatialQuery, f: &SpatialQueryFilter, s: &Settings) -> Result<Grid, String> {
        let n = ((s.max - s.min) / s.cell).ceil().as_ivec3();
        if n.x as i64 * n.z as i64 > 4_000_000 { return Err(format!("{} x {} cells is too many; raise `cell` or shrink the area", n.x, n.z)); }
        let n = ivec2(n.x.max(1), n.z.max(1));
        let cos = s.slope.to_radians().cos();
        // The agent's body, lifted off the ground so slopes and steps do not count as walls.
        let body = Collider::capsule(s.radius * 0.9, (s.height - s.step - 2.0 * s.radius).max(0.05));
        let lift = s.step + (s.height - s.step) * 0.5;
        let mut g = Grid { min: s.min, cell: s.cell, n, floors: vec![], links: vec![], area: vec![], step: s.step };
        for z in 0..n.y {
            for x in 0..n.x {
                let (px, pz) = (s.min.x + (x as f32 + 0.5) * s.cell, s.min.z + (z as f32 + 0.5) * s.cell);
                let mut list = Vec::new();
                let mut y = s.max.y;
                let mut above = f32::INFINITY;
                while list.len() < 6 && y > s.min.y {
                    let Some(h) = q.cast_ray(vec3(px, y, pz), Dir3::NEG_Y, y - s.min.y, false, f) else { break };
                    let fy = y - h.distance;
                    // Nobody stands where another surface is closer overhead than they are tall, such
                    // as on the ground underneath a kerb.
                    let headroom = above - fy >= s.height;
                    above = fy;
                    if headroom && h.normal.y > cos && q.shape_intersections(&body, vec3(px, fy + lift, pz), Quat::IDENTITY, f).is_empty() { list.push(fy); }
                    y = fy - 0.15;
                }
                list.reverse();
                g.floors.push(list);
            }
        }
        g.link();
        g.label();
        Ok(g)
    }

    fn link(&mut self) {
        let at = |c: IVec2| (c.cmpge(IVec2::ZERO).all() && c.cmplt(self.n).all()).then(|| (c.x + c.y * self.n.x) as usize);
        let find = |c: IVec2, h: f32| at(c).and_then(|i| self.floors[i].iter().enumerate().filter(|(_, y)| (**y - h).abs() <= self.step.max(self.cell * 1.2)).min_by(|a, b| (a.1 - h).abs().total_cmp(&(b.1 - h).abs())).map(|(k, _)| k as u8 + 1)).unwrap_or(0);
        self.links = (0..self.floors.len())
            .map(|i| {
                let c = ivec2(i as i32 % self.n.x, i as i32 / self.n.x);
                self.floors[i].iter().map(|h| {
                    let mut l = [0u8; 8];
                    for d in 0..4 { l[d] = find(c + DIRS[d], *h); }
                    // Diagonals only where both sides are open, so paths do not clip corners.
                    for d in 4..8 { let (a, b) = (d - 4, (d - 3) % 4); if l[a] != 0 && l[b] != 0 { l[d] = find(c + DIRS[d], *h); } }
                    l
                }).collect()
            })
            .collect();
    }

    fn label(&mut self) {
        // Union-find over the links.
        let start: Vec<u32> = self.floors.iter().scan(0u32, |n, f| { let s = *n; *n += f.len() as u32; Some(s) }).collect();
        let mut up: Vec<u32> = (0..self.cells() as u32).collect();
        fn root(up: &mut [u32], mut i: u32) -> u32 {
            while up[i as usize] != i { up[i as usize] = up[up[i as usize] as usize]; i = up[i as usize]; }
            i
        }
        for i in 0..self.links.len() {
            for (f, l) in self.links[i].iter().enumerate() {
                for (d, k) in l.iter().enumerate().filter(|x| *x.1 != 0) {
                    let j = (i as i32 + DIRS[d].x + DIRS[d].y * self.n.x) as usize;
                    let (a, b) = (root(&mut up, start[i] + f as u32), root(&mut up, start[j] + *k as u32 - 1));
                    up[a.max(b) as usize] = a.min(b);
                }
            }
        }
        self.area = (0..self.floors.len()).map(|i| (0..self.floors[i].len() as u32).map(|f| root(&mut up, start[i] + f)).collect()).collect();
    }

    fn area_of(&self, k: (usize, u8)) -> u32 {
        self.area[k.0][k.1 as usize]
    }

    pub fn cells(&self) -> usize {
        self.floors.iter().map(|f| f.len()).sum()
    }

    fn pos(&self, k: (usize, u8)) -> Vec3 {
        let (x, z) = (k.0 as i32 % self.n.x, k.0 as i32 / self.n.x);
        vec3(self.min.x + (x as f32 + 0.5) * self.cell, self.floors[k.0][k.1 as usize], self.min.z + (z as f32 + 0.5) * self.cell)
    }

    /// Nearest walkable spot, searching outward.
    fn nearest(&self, p: Vec3, reach: f32) -> Option<(usize, u8)> {
        self.nearest_in(p, reach, None)
    }

    fn nearest_in(&self, p: Vec3, reach: f32, area: Option<u32>) -> Option<(usize, u8)> {
        let c = ((p - self.min) / self.cell).floor();
        let (cx, cz) = (c.x as i32, c.z as i32);
        for r in 0..=(reach / self.cell).ceil() as i32 {
            let mut best: Option<(f32, (usize, u8))> = None;
            for z in -r..=r { for x in -r..=r {
                if x.abs().max(z.abs()) != r { continue; }
                let q = ivec2(cx + x, cz + z);
                if q.cmplt(IVec2::ZERO).any() || q.cmpge(self.n).any() { continue; }
                let i = (q.x + q.y * self.n.x) as usize;
                for f in 0..self.floors[i].len() { if area.is_some_and(|a| a != self.area[i][f]) { continue; } let d = self.pos((i, f as u8)).distance_squared(p); if best.is_none_or(|b| d < b.0) { best = Some((d, (i, f as u8))); } }
            } }
            if let Some(b) = best { return Some(b.1); }
        }
        None
    }

    /// `from`: only spots that can be walked to from there.
    pub fn snap(&self, p: Vec3, reach: f32, from: Option<Vec3>) -> Option<Vec3> {
        let area = match from { Some(f) => Some(self.area_of(self.nearest(f, 4.0)?)), None => None };
        self.nearest_in(p, reach, area).map(|k| self.pos(k))
    }

    /// A point within `r` of `p` that can be walked to from `p`, or nothing after a fair number of tries.
    pub fn random(&self, p: Vec3, r: f32, rnd: &mut impl FnMut() -> f32) -> Option<Vec3> {
        let area = self.area_of(self.nearest(p, 4.0)?);
        for _ in 0..40 {
            let (a, d) = (rnd() * std::f32::consts::TAU, rnd().sqrt() * r);
            if let Some(k) = self.nearest_in(p + vec3(a.cos() * d, 0.0, a.sin() * d), self.cell, Some(area)) { return Some(self.pos(k)); }
        }
        None
    }

    pub fn path(&self, a: Vec3, b: Vec3) -> Option<Vec<Vec3>> {
        let (mut s, mut e) = (self.nearest(a, 4.0)?, self.nearest(b, 4.0)?);
        if self.area_of(s) != self.area_of(e) {
            // Someone pressed against a wall may be closest to a spot on the other side of it.
            if let Some(k) = self.nearest_in(b, 1.5, Some(self.area_of(s))) { e = k } else { s = self.nearest_in(a, 1.5, Some(self.area_of(e)))? }
        }
        let goal = self.pos(e);
        #[derive(PartialEq)]
        struct Open(f32, (usize, u8));
        impl Eq for Open {}
        impl PartialOrd for Open { fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> { Some(self.cmp(o)) } }
        impl Ord for Open { fn cmp(&self, o: &Self) -> std::cmp::Ordering { o.0.total_cmp(&self.0).then(o.1.cmp(&self.1)) } }
        let mut open = BinaryHeap::from([Open(0.0, s)]);
        let mut from: HashMap<(usize, u8), (f32, (usize, u8))> = HashMap::from([(s, (0.0, s))]);
        while let Some(Open(_, k)) = open.pop() {
            if k == e { break; }
            let g = from[&k].0;
            let p = self.pos(k);
            for (d, l) in self.links[k.0][k.1 as usize].iter().enumerate() {
                if *l == 0 { continue; }
                let q = ((k.0 as i32 + DIRS[d].x + DIRS[d].y * self.n.x) as usize, l - 1);
                let c = g + p.distance(self.pos(q));
                if from.get(&q).is_none_or(|x| c < x.0 - 1e-4) { from.insert(q, (c, k)); open.push(Open(c + self.pos(q).distance(goal), q)); }
            }
            if from.len() > 400_000 { return None; }
        }
        from.get(&e)?;
        let mut cells = vec![e];
        while *cells.last().unwrap() != s { cells.push(from[cells.last().unwrap()].1); }
        cells.reverse();
        // Skip every waypoint that can be walked past in a straight line.
        let mut out = vec![a];
        let mut i = 0;
        while i < cells.len() - 1 {
            let mut j = (i + 60).min(cells.len() - 1);
            while j > i + 1 && !self.clear(cells[i], cells[j]) { j -= 1; }
            out.push(self.pos(cells[j]));
            i = j;
        }
        if out.len() == 1 { out.push(goal); }
        // End exactly where asked if that spot is walkable.
        if goal.distance(b) < self.cell { *out.last_mut().unwrap() = b; }
        Some(out)
    }

    fn clear(&self, a: (usize, u8), b: (usize, u8)) -> bool {
        let (pa, pb) = (self.pos(a), self.pos(b));
        let n = ((pb - pa).with_y(0.0).length() / self.cell * 2.0).ceil() as i32;
        let mut k = a;
        for i in 1..=n {
            let p = pa.lerp(pb, i as f32 / n as f32);
            let c = ((p - self.min) / self.cell).floor();
            let i = (c.x as i32 + c.z as i32 * self.n.x) as usize;
            if i == k.0 { continue; }
            let d = ivec2(c.x as i32 - k.0 as i32 % self.n.x, c.z as i32 - k.0 as i32 / self.n.x);
            let Some(d) = DIRS.iter().position(|x| *x == d) else { return false };
            let l = self.links[k.0][k.1 as usize][d];
            if l == 0 { return false; }
            k = (i, l - 1);
        }
        k == b
    }
}

#[derive(Resource, Default)]
pub struct Navs(pub Vec<Grid>);

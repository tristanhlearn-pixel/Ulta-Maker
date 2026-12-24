//! Things that move by simulation beyond rigid bodies: vehicles on sprung wheels, ropes and cloth, and
//! water that carries what floats.
use avian3d::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::SystemState;
use bevy::math::Affine3A;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

pub fn plugin(app: &mut App) {
    app.init_resource::<Sea>().add_systems(FixedUpdate, (drive, float, strands).chain().after(crate::script::fixed)).add_systems(PostUpdate, (wheels, skins).before(bevy::transform::TransformSystems::Propagate));
}

pub fn unload(w: &mut World) {
    w.insert_resource(Sea::default());
}

/// Changes a body's motion as a push at a point would.
fn push(v: &mut LinearVelocity, s: &mut AngularVelocity, inv_mass: f32, inv_inertia: impl std::ops::Mul<Vec3, Output = Vec3>, com: Vec3, at: Vec3, impulse: Vec3) {
    v.0 += impulse * inv_mass;
    let a = inv_inertia * (at - com).cross(impulse);
    if a.is_finite() { s.0 += a; }
}

// ---------------------------------------------------------------- vehicles

#[derive(Clone, Default)]
pub struct Wheel {
    /// The hub at rest, in the body's space.
    pub at: Vec3,
    pub radius: f32,
    /// Degrees at full lock; negative steers the other way, for rear wheels.
    pub steer: f32,
    pub drive: bool,
    /// Held by the handbrake.
    pub hand: bool,
    /// What shows it, and how that sat before.
    pub show: Option<(Entity, Transform)>,
    pub grounded: bool,
    pub squeeze: f32,
    pub load: f32,
    /// How fast it slides over the ground, m/s: for smoke, tracks and sound.
    pub slip: f32,
    pub spin: f32,
    pub turn: f32,
}

#[derive(Component, Clone, Default)]
pub struct Vehicle {
    pub wheels: Vec<Wheel>,
    /// How far a wheel can move up and down.
    pub travel: f32,
    pub stiff: f32,
    pub damp: f32,
    pub grip: f32,
    /// Acceleration at full throttle, m/s².
    pub power: f32,
    pub brakes: f32,
    pub top: f32,
    pub down: f32,
    /// What the driver does.
    pub throttle: f32,
    pub steer: f32,
    pub brake: f32,
    pub hand: f32,
    pub speed: f32,
    pub steer_now: f32,
}

type Bodies<'w, 's> = Query<'w, 's, (Entity, &'static mut Vehicle, &'static Position, &'static Rotation, &'static mut LinearVelocity, &'static mut AngularVelocity, &'static ComputedMass, &'static ComputedAngularInertia, &'static ComputedCenterOfMass)>;

fn drive(world: &mut World, state: &mut SystemState<(SpatialQuery, Bodies, Query<Entity, With<Sensor>>, Res<Gravity>, Res<Time>, Commands)>) {
    let Ok((space, mut cars, sensors, g, time, mut cmd)) = state.get_mut(world) else { return };
    let dt = time.delta_secs();
    if dt <= 0.0 { return; }
    let g = g.0.length().max(1.0);
    for (e, mut car, p, q, mut v, mut s, mass, inertia, com) in &mut cars {
        let (p, q) = (p.0, q.0);
        let m = mass.value();
        if m <= 0.0 || !m.is_finite() || car.wheels.is_empty() { continue; }
        cmd.entity(e).remove::<Sleeping>();
        let inv_i = inertia.rotated(q).inverse();
        let com = p + q * com.0;
        let (up, front) = (q * Vec3::Y, q * Vec3::NEG_Z);
        let filter = SpatialQueryFilter::from_excluded_entities(sensors.iter().chain([e]));
        let n = car.wheels.len() as f32;
        car.speed = v.0.dot(front);
        // Steering slows at speed, as nobody can yank the wheel at 150.
        let calm = 1.0 / (1.0 + (car.speed / 22.0).powi(2));
        let want = car.steer.clamp(-1.0, 1.0);
        car.steer_now += (want - car.steer_now).clamp(-4.0 * dt, 4.0 * dt);
        let (travel, driven) = (car.travel, car.wheels.iter().filter(|w| w.drive).count().max(1) as f32);
        // At rest the springs hold the car a third of the way in.
        let k = m * g / n / (travel * 0.35) * car.stiff;
        let c = 2.0 * (k * m / n).sqrt() * 0.45 * car.damp;
        let (throttle, brake, hand) = (car.throttle.clamp(-1.0, 1.0), car.brake.clamp(0.0, 1.0), car.hand.clamp(0.0, 1.0));
        // Pressing the other way brakes first.
        let against = throttle * car.speed < -0.5;
        let pull = if against { 0.0 } else { throttle * car.power * m * (1.0 - (car.speed.abs() / if throttle < 0.0 { car.top * 0.35 } else { car.top }).min(1.0).powi(2)) };
        let brake = if against { throttle.abs().max(brake) } else { brake };
        let (grip, brakes, steer_now) = (car.grip, car.brakes, car.steer_now);
        for w in &mut car.wheels {
            let hub = p + q * w.at;
            let from = hub + up * travel * 0.5;
            let reach = travel + w.radius;
            let hit = Dir3::new(-up).ok().and_then(|d| space.cast_ray(from, d, reach, true, &filter));
            w.turn = steer_now * w.steer.to_radians() * (0.35 + 0.65 * calm);
            let was = w.squeeze;
            let Some(h) = hit.filter(|h| h.normal.dot(up) > 0.2) else {
                w.grounded = false;
                w.squeeze = (was - dt * 2.0).max(0.0);
                w.load = 0.0;
                w.slip = 0.0;
                if w.drive { w.spin += throttle * 30.0 * dt; }
                continue;
            };
            w.grounded = true;
            w.squeeze = reach - h.distance;
            let at = from - up * h.distance;
            let rate = ((w.squeeze - was) / dt).clamp(-6.0, 6.0);
            // A last stretch of hard rubber keeps the body off the ground.
            let stop = (w.squeeze - travel * 0.9).max(0.0) * k * 6.0;
            w.load = (k * w.squeeze + c * rate + stop).clamp(0.0, m * g * 4.0);
            push(&mut v, &mut s, 1.0 / m, inv_i, com, at, h.normal * w.load * dt);
            // Along the ground: where the wheel points, and across.
            let ahead = Quat::from_axis_angle(up, w.turn) * front;
            let ahead = (ahead - h.normal * ahead.dot(h.normal)).normalize_or_zero();
            let side = ahead.cross(h.normal);
            let vel = v.0 + s.0.cross(at - com);
            let (vl, vs) = (vel.dot(ahead), vel.dot(side));
            let share = m / n;
            let locked = w.hand && hand > 0.1;
            let mu = grip * if locked { 0.55 } else { 1.0 };
            let most = mu * w.load;
            let mut fs = -vs * share / dt * 0.7;
            // Tyres stick when the car stands, so it stays where it was parked.
            let parked = if throttle == 0.0 && v.0.length_squared() < 0.6 { share * 5.0 } else { 0.0 };
            let hold = parked + brakes * m / n * if locked { hand.max(brake) * 1.2 } else { brake } + share * 0.12;
            let mut fl = if w.drive { pull / driven } else { 0.0 };
            // Brakes stop a wheel; they never turn it backwards.
            fl -= (vl * share / dt * 0.8).clamp(-hold, hold);
            // What gravity pulls along a slope is held as well.
            if parked > 0.0 { let pull = Vec3::NEG_Y * g * share; fs -= (pull - h.normal * pull.dot(h.normal)).dot(side); fl -= (pull - h.normal * pull.dot(h.normal)).dot(ahead); }
            let total = (fs * fs + fl * fl).sqrt();
            if total > most { fs *= most / total; fl *= most / total; }
            w.slip = if total > most { (vs * vs + if locked { vl * vl } else { 0.0 }).sqrt() } else { 0.0 };
            // Pushing nearer the middle keeps turns from tipping the car over.
            let grip_at = at + up * ((com - at).dot(up) * 0.45);
            push(&mut v, &mut s, 1.0 / m, inv_i, com, grip_at, (side * fs + ahead * fl) * dt);
            w.spin += if locked { 0.0 } else { vl / w.radius * dt };
        }
        let press = car.down * car.speed * car.speed * m * 0.001;
        v.0 -= up * press / m * dt;
    }
    state.apply(world);
}

/// Shows wheels where the springs put them.
fn wheels(cars: Query<&Vehicle>, mut parts: Query<&mut Transform>) {
    for c in &cars {
        for w in &c.wheels {
            let Some((e, rest)) = w.show else { continue };
            let Ok(mut t) = parts.get_mut(e) else { continue };
            t.translation = rest.translation + Vec3::Y * (w.squeeze - c.travel * 0.5).clamp(-c.travel * 0.5, c.travel * 0.5);
            t.rotation = Quat::from_rotation_y(w.turn) * Quat::from_rotation_x(-w.spin) * rest.rotation;
        }
    }
}

// ---------------------------------------------------------------- water

/// One travelling wave. The same numbers go to the shader that draws them.
#[derive(Clone, Copy, Default, Debug)]
pub struct Wave {
    pub dir: Vec2,
    pub height: f32,
    pub length: f32,
    pub steep: f32,
}

#[derive(Clone, Debug)]
pub struct Water {
    pub level: f32,
    /// Half its width and depth around `center`; infinite for a sea.
    pub center: Vec2,
    pub half: Vec2,
    pub waves: Vec<Wave>,
    pub flow: Vec3,
    pub entity: Entity,
}

#[derive(Resource, Default)]
pub struct Sea {
    pub list: Vec<Water>,
}

impl Water {
    /// How far the waves carry a point of the surface at `p`.
    pub fn sway(&self, p: Vec2, t: f32) -> Vec3 {
        let mut o = Vec3::ZERO;
        for w in &self.waves {
            let k = std::f32::consts::TAU / w.length;
            let f = k * w.dir.dot(p) - (9.81 * k).sqrt() * t;
            let (s, c) = f.sin_cos();
            o += vec3(w.dir.x * c * w.steep * w.height, s * w.height, w.dir.y * c * w.steep * w.height);
        }
        o
    }
    /// Height of the surface above a place. Waves also move water sideways, so the point that ends up
    /// there has to be searched for.
    pub fn height(&self, p: Vec2, t: f32) -> f32 {
        let mut q = p;
        for _ in 0..3 { q = p - self.sway(q, t).xz(); }
        self.level + self.sway(q, t).y
    }
    pub fn holds(&self, p: Vec2) -> bool {
        (p - self.center).abs().cmple(self.half).all()
    }
}

impl Sea {
    /// How deep a point is under water; negative above it, nothing where there is none.
    pub fn depth(&self, p: Vec3, t: f32) -> Option<f32> {
        self.list.iter().filter(|w| w.holds(p.xz())).map(|w| w.height(p.xz(), t) - p.y).max_by(f32::total_cmp)
    }
}

/// How well something floats: 1 is as heavy as water, less floats higher. Bodies without it go by their
/// weight and volume.
#[derive(Component)]
pub struct Buoyancy(pub f32);

#[allow(clippy::type_complexity)]
fn float(sea: Res<Sea>, time: Res<Time<Virtual>>, fixed: Res<Time>, g: Res<Gravity>, mut cmd: Commands, mut q: Query<(Entity, &RigidBody, &Collider, &Position, &Rotation, &mut LinearVelocity, &mut AngularVelocity, &ComputedMass, &ComputedAngularInertia, &ComputedCenterOfMass, Option<&Buoyancy>, Has<Sleeping>, Has<Sensor>)>) {
    if sea.list.is_empty() { return; }
    let (t, dt) = (time.elapsed_secs_wrapped(), fixed.delta_secs());
    for (e, body, shape, p, r, mut v, mut s, mass, inertia, com, own, asleep, sensor) in &mut q {
        if *body != RigidBody::Dynamic || sensor { continue; }
        let b = shape.aabb(p.0, r.0, 0.0);
        let Some(w) = sea.list.iter().find(|w| w.holds(p.0.xz())) else { continue };
        let swell: f32 = w.waves.iter().map(|w| w.height).sum();
        if b.min.y > w.level + swell { continue; }
        let m = mass.value();
        if m <= 0.0 || !m.is_finite() { continue; }
        if asleep { cmd.entity(e).remove::<Sleeping>(); }
        // Eight points spread through the shape, each standing for an eighth of it.
        let local = shape.aabb(Vec3::ZERO, Quat::IDENTITY, 0.0);
        let (c, h) = ((local.min + local.max) * 0.5, (local.max - local.min) * 0.5);
        let volume = shape.mass_properties(1.0).mass.max(1e-6);
        let density = own.map_or(m / volume / 1000.0, |b| b.0).max(0.02);
        let lift = m * g.0.length() / density / 8.0;
        let inv_i = inertia.rotated(r.0).inverse();
        let middle = p.0 + r.0 * com.0;
        let mut wet = 0.0;
        for i in 0..8 {
            let o = vec3(if i & 1 == 0 { -0.55 } else { 0.55 }, if i & 2 == 0 { -0.5 } else { 0.5 }, if i & 4 == 0 { -0.55 } else { 0.55 });
            let at = p.0 + r.0 * (c + o * h);
            let size = (h.min_element() * 0.8).clamp(0.05, 1.5);
            let k = ((w.height(at.xz(), t) - at.y) / size * 0.5 + 0.5).clamp(0.0, 1.0);
            if k <= 0.0 { continue; }
            wet += k / 8.0;
            let vel = v.0 + s.0.cross(at - middle) - w.flow;
            // Water resists up and down motion more than gliding along.
            let drag = -vel * vec3(0.5, 2.2, 0.5) * m / 8.0 * k - vel * vel.length() * m * 0.012 * k;
            push(&mut v, &mut s, 1.0 / m, inv_i, middle, at, (Vec3::Y * lift * k + drag) * dt);
        }
        s.0 *= 1.0 - (wet * 0.9 * dt).min(0.5);
    }
}

// ---------------------------------------------------------------- ropes and cloth

/// Points held together by distances: a rope when `wide` is 1, else a sheet.
#[derive(Component)]
pub struct Strand {
    pub p: Vec<Vec3>,
    old: Vec<Vec3>,
    /// Points held in place, and by what: an entity's own space, or the world.
    pub pins: Vec<(usize, Option<Entity>, Vec3)>,
    /// Pairs, their distance, and how much of the error is taken away in one go.
    links: Vec<(u32, u32, f32, f32)>,
    pub wide: usize,
    pub tall: usize,
    pub radius: f32,
    pub wind: Vec3,
    pub damp: f32,
    /// Entities it passes through, such as the one it hangs from.
    pub ignore: Vec<Entity>,
    pub mesh: Handle<Mesh>,
    uv: Vec2,
}

impl Strand {
    pub fn rope(points: Vec<Vec3>, length: f32, radius: f32, mesh: Handle<Mesh>) -> Strand {
        let n = points.len();
        let d = length / (n - 1) as f32;
        let mut links: Vec<(u32, u32, f32, f32)> = (0..n as u32 - 1).map(|i| (i, i + 1, d, 1.0)).collect();
        // Every other one keeps it from folding like a chain of needles.
        links.extend((0..n as u32 - 2).map(|i| (i, i + 2, d * 2.0, 0.08)));
        Strand { old: points.clone(), p: points, pins: vec![], links, wide: 1, tall: n, radius, wind: Vec3::ZERO, damp: 0.6, ignore: vec![], mesh, uv: vec2(1.0, length) }
    }
    pub fn cloth(at: Affine3A, size: Vec2, wide: usize, tall: usize, stiff: f32, mesh: Handle<Mesh>) -> Strand {
        let step = size / vec2(wide as f32 - 1.0, tall as f32 - 1.0);
        let id = |x: usize, y: usize| (y * wide + x) as u32;
        let p: Vec<Vec3> = (0..tall).flat_map(|y| (0..wide).map(move |x| (x, y))).map(|(x, y)| at.transform_point3(vec3(x as f32 * step.x - size.x * 0.5, -(y as f32) * step.y, 0.0))).collect();
        let mut links = Vec::new();
        let slant = step.length();
        for y in 0..tall { for x in 0..wide {
            if x + 1 < wide { links.push((id(x, y), id(x + 1, y), step.x, 1.0)); }
            if y + 1 < tall { links.push((id(x, y), id(x, y + 1), step.y, 1.0)); }
            if x + 1 < wide && y + 1 < tall { links.push((id(x, y), id(x + 1, y + 1), slant, 0.4)); links.push((id(x + 1, y), id(x, y + 1), slant, 0.4)); }
            if x + 2 < wide { links.push((id(x, y), id(x + 2, y), step.x * 2.0, stiff * 0.3)); }
            if y + 2 < tall { links.push((id(x, y), id(x, y + 2), step.y * 2.0, stiff * 0.3)); }
        } }
        Strand { old: p.clone(), p, pins: vec![], links, wide, tall, radius: 0.02, wind: Vec3::ZERO, damp: 0.8, ignore: vec![], mesh, uv: size }
    }

    pub fn step(&mut self, dt: f32, g: Vec3, t: f32, place: &impl Fn(Entity) -> Option<Affine3A>, touch: &impl Fn(Vec3, f32) -> Option<(Vec3, bool)>) {
        let n = self.p.len();
        let held: Vec<(usize, Vec3)> = self.pins.iter().filter_map(|(i, e, o)| Some((*i, match e { Some(e) => place(*e)?.transform_point3(*o), None => *o }))).collect();
        let mut free = vec![1.0f32; n];
        for (i, _) in &held { free[*i] = 0.0; }
        let blow = self.wind.length();
        const SUB: usize = 3;
        let h = dt / SUB as f32;
        for sub in 0..SUB {
            // Wind pushes on what faces it, in gusts.
            let push: Vec<Vec3> = if blow > 0.0 {
                (0..n).map(|i| {
                    let gust = 0.65 + 0.35 * (t * 1.7 + self.p[i].x * 0.6 + self.p[i].z * 0.5).sin() * (t * 0.9 + self.p[i].y * 0.8).cos();
                    if self.wide < 2 { return self.wind * gust * 0.8; }
                    let (x, y) = (i % self.wide, i / self.wide);
                    let at = |x: usize, y: usize| self.p[y * self.wide + x];
                    let a = at((x + 1).min(self.wide - 1), y) - at(x.saturating_sub(1), y);
                    let b = at(x, (y + 1).min(self.tall - 1)) - at(x, y.saturating_sub(1));
                    let k = a.cross(b).normalize_or_zero();
                    let still = (self.p[i] - self.old[i]) / h.max(1e-5);
                    k * k.dot(self.wind * gust - still * 0.4) * 2.4
                }).collect()
            } else { vec![Vec3::ZERO; n] };
            let keep = (1.0 - self.damp * h).max(0.0);
            for i in 0..n {
                let v = ((self.p[i] - self.old[i]) * keep).clamp_length_max(h * 60.0);
                self.old[i] = self.p[i];
                if free[i] > 0.0 { self.p[i] += v + (g + push[i]) * h * h; }
            }
            for (i, at) in &held { self.p[*i] = *at; }
            for _ in 0..if self.wide < 2 { 12 } else { 5 } {
                for (a, b, d, k) in &self.links {
                    let (a, b) = (*a as usize, *b as usize);
                    let w = free[a] + free[b];
                    if w == 0.0 { continue; }
                    let v = self.p[b] - self.p[a];
                    let l = v.length().max(1e-6);
                    let x = v * ((l - d) / l / w * k);
                    self.p[a] += x * free[a];
                    self.p[b] -= x * free[b];
                }
            }
            if sub + 1 < SUB { continue; }
            for i in 0..n {
                if free[i] == 0.0 { continue; }
                if let Some((at, inside)) = touch(self.p[i], self.radius + 0.01) {
                    let v = self.p[i] - at;
                    let away = if inside { -v } else { v }.normalize_or(Vec3::Y);
                    self.p[i] = at + away * (self.radius + 0.01);
                    // Rubbing along the surface.
                    self.old[i] = self.old[i].lerp(self.p[i], 0.35);
                }
            }
        }
    }

    pub fn shape(&self) -> Mesh {
        let (mut pos, mut nrm, mut uv, mut idx): (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) = default();
        if self.wide < 2 {
            const SIDES: usize = 7;
            let n = self.p.len();
            let mut side = (self.p[1] - self.p[0]).any_orthogonal_vector().normalize_or(Vec3::X);
            for i in 0..n {
                let d = (self.p[(i + 1).min(n - 1)] - self.p[i.saturating_sub(1)]).normalize_or(Vec3::Y);
                // Carried along, so the skin does not twist.
                side = (side - d * side.dot(d)).normalize_or(d.any_orthonormal_vector());
                let up = d.cross(side);
                for k in 0..=SIDES {
                    let (s, c) = (k as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
                    let o = side * c + up * s;
                    pos.push((self.p[i] + o * self.radius).to_array());
                    nrm.push(o.to_array());
                    uv.push([k as f32 / SIDES as f32 * self.radius * 6.3, i as f32 / (n - 1) as f32 * self.uv.y]);
                }
            }
            let row = SIDES as u32 + 1;
            for i in 0..n as u32 - 1 { for k in 0..SIDES as u32 { let a = i * row + k; idx.extend([a, a + 1, a + row, a + 1, a + row + 1, a + row]); } }
        } else {
            let at = |x: usize, y: usize| self.p[y * self.wide + x];
            for y in 0..self.tall { for x in 0..self.wide {
                let a = at((x + 1).min(self.wide - 1), y) - at(x.saturating_sub(1), y);
                let b = at(x, (y + 1).min(self.tall - 1)) - at(x, y.saturating_sub(1));
                pos.push(at(x, y).to_array());
                nrm.push(b.cross(a).normalize_or(Vec3::Z).to_array());
                uv.push([x as f32 / (self.wide - 1) as f32 * self.uv.x, y as f32 / (self.tall - 1) as f32 * self.uv.y]);
            } }
            for y in 0..self.tall as u32 - 1 { for x in 0..self.wide as u32 - 1 { let w = self.wide as u32; let a = y * w + x; idx.extend([a, a + w, a + 1, a + 1, a + w, a + w + 1]); } }
        }
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv).with_inserted_indices(Indices::U32(idx))
    }
}

fn strands(space: SpatialQuery, mut q: Query<&mut Strand>, tf: Query<(&Transform, Option<&ChildOf>)>, sensors: Query<Entity, With<Sensor>>, g: Res<Gravity>, time: Res<Time>, clock: Res<Time<Virtual>>) {
    let dt = time.delta_secs();
    if dt <= 0.0 { return; }
    let place = |mut e: Entity| {
        let (t, mut up) = tf.get(e).ok()?;
        let mut m = t.compute_affine();
        while let Some(p) = up { e = p.parent(); let (t, u) = tf.get(e).ok()?; m = t.compute_affine() * m; up = u; }
        Some(m)
    };
    for mut s in &mut q {
        let f = SpatialQueryFilter::from_excluded_entities(sensors.iter().chain(s.ignore.iter().copied()));
        let touch = |p: Vec3, r: f32| space.project_point(p, false, &f).filter(|h| h.is_inside || h.point.distance_squared(p) < r * r).map(|h| (h.point, h.is_inside));
        // Cloth falls at the pace people expect, whatever the game's gravity does for snappy jumps.
        s.step(dt, g.0.clamp_length_max(9.81), clock.elapsed_secs_wrapped(), &place, &touch);
    }
}

fn skins(q: Query<&Strand, Changed<Strand>>, mut meshes: ResMut<Assets<Mesh>>) {
    for s in &q { let _ = meshes.insert(&s.mesh, s.shape()); }
}

/// A sheet of water fine near the middle and coarse far out, which follows the camera.
pub fn sheet(reach: f32) -> ugeo::Geo {
    let mut g = ugeo::Geo::new();
    // Rings of squares, each twice as coarse as the one inside.
    let (mut pos, mut faces): (Vec<Vec3>, Vec<Vec<u32>>) = (vec![], vec![]);
    let mut ids = std::collections::HashMap::new();
    let mut id = |x: i64, z: i64, pos: &mut Vec<Vec3>| *ids.entry((x, z)).or_insert_with(|| { pos.push(vec3(x as f32 * 0.5, 0.0, z as f32 * 0.5)); pos.len() as u32 - 1 });
    let n = 24i64;
    let mut step = 1i64;
    let mut first = true;
    while (step * n) as f32 * 0.5 < reach * 2.0 {
        for j in -n..n { for i in -n..n {
            if !first && i >= -n / 2 && i < n / 2 && j >= -n / 2 && j < n / 2 { continue; }
            let (x, z, s) = (i * step, j * step, step);
            let mut f = Vec::new();
            // Edges shared with the finer ring get its extra point, so no gaps open between them.
            let inner = |a: i64, b: i64| !first && a.abs() <= n / 2 * step && b.abs() <= n / 2 * step;
            let corners = [(x, z), (x, z + s), (x + s, z + s), (x + s, z)];
            for k in 0..4 {
                let (a, b) = (corners[k], corners[(k + 1) % 4]);
                f.push(id(a.0, a.1, &mut pos));
                if inner(a.0, a.1) && inner(b.0, b.1) && s > 1 { f.push(id((a.0 + b.0) / 2, (a.1 + b.1) / 2, &mut pos)); }
            }
            faces.push(f);
        } }
        first = false;
        step *= 2;
    }
    if let Ok(p) = ugeo::poly::Poly::from_faces(pos, faces) { g = p.to_geo(180.0); }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rope_hangs_at_its_length() {
        let mut s = Strand::rope((0..12).map(|i| vec3(i as f32 * 0.2, 5.0, 0.0)).collect(), 2.2, 0.02, default());
        s.pins = vec![(0, None, vec3(0.0, 5.0, 0.0))];
        for i in 0..600 { s.step(1.0 / 60.0, Vec3::NEG_Y * 9.81, i as f32 / 60.0, &|_| None, &|_, _| None); }
        let end = s.p[11];
        assert!((end - vec3(0.0, 2.8, 0.0)).length() < 0.15, "hangs straight down, not stretched: {end}");
    }

    #[test]
    fn cloth_rests_on_a_ball_without_falling_through() {
        let at = Affine3A::from_rotation_translation(Quat::from_rotation_x(-1.5708), vec3(0.0, 1.6, 1.0));
        let mut s = Strand::cloth(at, vec2(2.0, 2.0), 15, 15, 0.5, default());
        let ball = |p: Vec3, r: f32| { let d = p.length(); (d < 1.0 + r).then(|| (p / d.max(1e-6), d < 1.0)) };
        for i in 0..240 { s.step(1.0 / 60.0, Vec3::NEG_Y * 9.81, i as f32 / 60.0, &|_| None, &ball); }
        assert!(s.p.iter().all(|p| p.length() > 0.97), "nothing is inside the ball");
        assert!(s.p[7 * 15 + 7].y > 0.9, "the middle lies on top: {}", s.p[7 * 15 + 7]);
    }

    #[test]
    fn waves_are_found_where_they_are_drawn() {
        let w = Water { level: 2.0, center: Vec2::ZERO, half: Vec2::INFINITY, waves: vec![Wave { dir: Vec2::X, height: 0.8, length: 14.0, steep: 0.8 }, Wave { dir: vec2(0.6, 0.8), height: 0.3, length: 6.0, steep: 0.8 }], flow: Vec3::ZERO, entity: Entity::PLACEHOLDER };
        for i in 0..50 {
            let q = vec2(i as f32 * 1.7, i as f32 * -0.9);
            let s = w.sway(q, 3.3);
            let there = q + s.xz();
            assert!((w.height(there, 3.3) - (2.0 + s.y)).abs() < 0.12, "{i}");
        }
    }
}

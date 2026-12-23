//! Modelling kernel. Everything here is plain CPU geometry with no engine dependency, so it can be
//! tested on its own and used from worker threads.
//!
//! Conventions: right-handed, Y up, -Z forward, metres, counter-clockwise front faces. Primitive UVs
//! are in metres, so one material tiles consistently over every shape.

pub mod bvh;
pub mod csg;
pub mod fracture;
pub mod geo;
pub mod lod;
pub mod modify;
pub mod noise;
pub mod poly;
pub mod prims;
pub mod sdf;
pub mod skin;
pub mod store;
pub mod uv;

pub use bvh::Bvh;
pub use geo::Geo;
pub use glam;
pub use poly::Poly;
pub use sdf::Sdf;

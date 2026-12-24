//! Synchronous compute for asset baking and terrain. Shares the renderer's device.
use bevy::prelude::*;
use bevy::render::renderer::{RenderDevice, RenderQueue};
use std::collections::HashMap;
use std::hash::{BuildHasher, Hash};
use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};

#[derive(Resource, Default)]
pub struct Kernels(HashMap<u64, wgpu::ComputePipeline>);

pub enum Bind<'a> {
    Uniform(&'a [u8]),
    Storage(&'a [u8]),
    /// Read-write storage of this many bytes, returned to the caller.
    Out(u64),
    Texture(&'a wgpu::TextureView),
    Sampler(&'a wgpu::Sampler),
}

pub fn hash(v: impl Hash) -> u64 {
    bevy::platform::hash::FixedHasher.hash_one(v)
}

/// Surrounds a game's own shader code, so that mistakes are reported by its own line numbers.
pub fn own(name: &str, code: &str) -> String {
    format!("\n//@@ {name}\n{code}\n//@@\n")
}

/// Checks WGSL. Problems come back as one short message about the author's own line.
pub fn validate(src: &str) -> Result<(), String> {
    use wgpu::naga;
    let module = naga::front::wgsl::parse_str(src).map_err(|e| {
        // The first label often says more than the headline: "expected `f32`, got `i32`".
        let more = e.labels().next().map(|l| l.1.trim().to_string()).unwrap_or_default();
        // An assignment to a constant is marked at the constant first.
        let at = if e.message().contains("left-hand side") { e.labels().last().map(|l| l.0.location(src)) } else { e.location(src) };
        explain(src, at.into_iter().collect(), e.message(), &more, || e.emit_to_string(src))
    })?;
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&module).map_err(|e| {
        // The innermost cause is the one worth reading.
        let mut m = e.as_inner().to_string();
        let mut c: Option<&dyn std::error::Error> = std::error::Error::source(e.as_inner());
        while let Some(x) = c { m = x.to_string(); c = x.source(); }
        // The innermost place, too.
        let at = e.spans().collect::<Vec<_>>().into_iter().rev().map(|s| s.0.location(src)).collect();
        explain(src, at, &m, "", || e.emit_to_string(src))
    })?;
    Ok(())
}

fn explain(src: &str, at: Vec<wgpu::naga::SourceLocation>, msg: &str, more: &str, full: impl Fn() -> String) -> String {
    let lines: Vec<&str> = src.lines().collect();
    // The deepest place inside the author's code; what the engine wrote around it is of no use.
    let place = at.into_iter().find_map(|l| {
        let n = l.line_number as usize - 1;
        let start = (0..=n.min(lines.len().saturating_sub(1))).rev().find(|i| lines[*i].starts_with("//@@"))?;
        let name = lines[start].strip_prefix("//@@ ")?;
        Some((name, n - start, lines.get(n)?.trim_end(), l.line_position as usize, l.length as usize))
    });
    let msg = plain(msg);
    let more = if msg.contains("cannot be changed") { "" } else { more };
    let Some((name, line, text, col, len)) = place else { return full().lines().filter(|l| !l.trim().is_empty()).take(24).collect::<Vec<_>>().join("\n") };
    let indent = text.len() - text.trim_start().len();
    let shown = text.trim_start();
    let mark = " ".repeat(col.saturating_sub(1).saturating_sub(indent)) + &"^".repeat(len.clamp(1, shown.len().max(1)));
    let more = if more.is_empty() || msg.contains(more) || more == "unknown identifier" { String::new() } else { format!(" ({more})") };
    format!("{name} line {line}: {msg}{more}{}\n    {shown}\n    {mark}", hint(src, &msg, text))
}

/// The compiler speaks of its own numbered expressions; say what it means instead.
fn plain(msg: &str) -> String {
    let m = msg.trim_end_matches('.');
    if m.contains("doesn't match the type stored in") { return "the two sides of `=` have different types".into(); }
    if m.contains("left-hand side") { return "this value cannot be changed".into(); }
    if m.contains("Abstract types may only appear") || m.contains("Operation Multiply can't work") || m.contains("Operation Add can't work") || m.contains("Operation Subtract can't work") || m.contains("Operation Divide can't work") { return "the two sides of this operation have different types".into(); }
    if let Some((_, r)) = m.split_once("Requires ") && r.contains("arguments, but") { return format!("this function takes {}", r.replace("arguments, but", "arguments, not").replace(" are provided", "")); }
    // [12]-style references mean nothing to a reader.
    let mut out = String::new();
    let mut skip = false;
    for c in m.chars() { match c { '[' => skip = true, ']' if skip => skip = false, c if !skip => out.push(c), _ => {} } }
    out.replace("  ", " ")
}

/// Functions every shader has.
const BUILTIN: [&str; 48] = ["abs", "acos", "all", "any", "asin", "atan", "atan2", "ceil", "clamp", "cos", "cosh", "cross", "degrees", "determinant", "distance", "dot", "dpdx", "dpdy", "exp", "exp2", "faceForward", "floor", "fract", "fwidth", "inverseSqrt", "length", "log", "log2", "max", "min", "mix", "modf", "normalize", "pow", "radians", "reflect", "refract", "round", "saturate", "select", "sign", "sin", "sinh", "smoothstep", "sqrt", "step", "tan", "transpose"];

/// What usually fixes a message.
fn hint(src: &str, msg: &str, line: &str) -> String {
    if let Some(name) = msg.split_once("no definition in scope for identifier").and_then(|(_, r)| r.split('`').nth(1)) {
        // Everything with a name in the whole shader is something the author may have meant.
        let mut known: Vec<&str> = BUILTIN.to_vec();
        for key in ["fn ", "let ", "var ", "const "] { for (i, _) in src.match_indices(key) { known.push(src[i + key.len()..].split(|c: char| !c.is_ascii_alphanumeric() && c != '_').next().unwrap_or("")); } }
        known.retain(|k| k.len() > 1 && !k.starts_with("fx_"));
        let text = crate::script::opts::unknown("", name, known.into_iter());
        return text.split_once("Did you mean ").and_then(|(_, r)| r.split_once('?')).map(|(w, _)| format!(". Did you mean {w}?")).unwrap_or_else(|| ". Uniforms and `let`s must be declared before they are used".into());
    }
    let lower = msg.to_lowercase();
    if lower.contains("sides of this operation") { return ". WGSL does not mix whole numbers with floats, or vectors of different sizes: write 2.0 instead of 2, and f32(i) for a counter".into(); }
    if lower.contains("sides of `=`") { return ". A vector needs vec3<f32>(x), and `.x` or `.rgb` picks parts of one".into(); }
    if lower.contains("automatic conversion") || lower.contains("i32") && lower.contains("f32") || lower.contains("abstractint") { return ". WGSL does not mix whole numbers and floats: write 2.0, or f32(n)".into(); }
    if lower.contains("cannot be changed") && line.contains('=') { return ". Declare it with `var` instead of `let`".into(); }
    if lower.contains("expected `;`") { return ". The line before may lack its semicolon".into(); }
    String::new()
}

/// Compiles (cached) and runs `main`, waiting for the results.
pub fn run(world: &mut World, src: &str, binds: &[Bind], groups: [u32; 3]) -> Result<Vec<Vec<u8>>, String> {
    start(world, src, "main", binds, groups)?.wait()
}

/// Work on the GPU whose results arrive a frame or two later.
pub struct Job {
    device: RenderDevice,
    reads: Vec<wgpu::Buffer>,
    left: Arc<AtomicUsize>,
}

impl Job {
    /// Results, if they are ready. Never blocks.
    pub fn poll(&self) -> Option<Vec<Vec<u8>>> {
        let _ = self.device.wgpu_device().poll(wgpu::PollType::Poll);
        (self.left.load(Ordering::Acquire) == 0).then(|| self.read())
    }
    pub fn wait(self) -> Result<Vec<Vec<u8>>, String> {
        self.device.wgpu_device().poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).map_err(|e| format!("GPU wait failed: {e}"))?;
        Ok(self.read())
    }
    fn read(&self) -> Vec<Vec<u8>> {
        self.reads.iter().map(|r| r.slice(..).get_mapped_range().map(|m| m.to_vec()).unwrap_or_default()).collect()
    }
}

pub fn start(world: &mut World, src: &str, entry: &str, binds: &[Bind], groups: [u32; 3]) -> Result<Job, String> {
    let Some(device) = world.get_resource::<RenderDevice>().cloned() else { return Err("no GPU device is available".into()) };
    let queue = world.resource::<RenderQueue>().clone();
    let dev = device.wgpu_device();
    let mut cache = world.get_resource_or_init::<Kernels>();
    let key = hash((src, entry));
    if !cache.0.contains_key(&key) {
        validate(src)?;
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("ultra kernel"), source: wgpu::ShaderSource::Wgsl(src.into()) });
        // Written out rather than inferred, so code that happens not to use an input still fits.
        let entries: Vec<wgpu::BindGroupLayoutEntry> = binds
            .iter()
            .enumerate()
            .map(|(i, b)| wgpu::BindGroupLayoutEntry {
                binding: i as u32,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: match b {
                    Bind::Uniform(_) => wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    Bind::Storage(_) => wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
                    Bind::Out(_) => wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: false }, has_dynamic_offset: false, min_binding_size: None },
                    Bind::Texture(_) => wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    Bind::Sampler(_) => wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                },
                count: None,
            })
            .collect();
        let bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &entries });
        let layout = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], immediate_size: 0 });
        let p = dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("ultra kernel"), layout: Some(&layout), module: &module, entry_point: Some(entry), compilation_options: Default::default(), cache: None });
        cache.0.insert(key, p);
    }
    let pipeline = &cache.0[&key];
    let mut buffers = Vec::new();
    for b in binds {
        buffers.push(match b {
            Bind::Uniform(d) | Bind::Storage(d) => {
                let usage = if matches!(b, Bind::Uniform(_)) { wgpu::BufferUsages::UNIFORM } else { wgpu::BufferUsages::STORAGE };
                let buf = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: d.len().next_multiple_of(16).max(16) as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
                queue.write_buffer(&buf, 0, d);
                Some(buf)
            }
            Bind::Out(n) => Some(dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: *n, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false })),
            _ => None,
        });
    }
    let entries: Vec<wgpu::BindGroupEntry> = binds
        .iter()
        .enumerate()
        .map(|(i, b)| wgpu::BindGroupEntry {
            binding: i as u32,
            resource: match b {
                Bind::Texture(v) => wgpu::BindingResource::TextureView(v),
                Bind::Sampler(s) => wgpu::BindingResource::Sampler(s),
                _ => buffers[i].as_ref().unwrap().as_entire_binding(),
            },
        })
        .collect();
    let group = dev.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &pipeline.get_bind_group_layout(0), entries: &entries });
    let mut enc = dev.create_command_encoder(&Default::default());
    {
        let mut pass = enc.begin_compute_pass(&Default::default());
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(groups[0], groups[1], groups[2]);
    }
    let mut reads = Vec::new();
    for (i, b) in binds.iter().enumerate() {
        if let Bind::Out(n) = b {
            let r = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: *n, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            enc.copy_buffer_to_buffer(buffers[i].as_ref().unwrap(), 0, &r, 0, *n);
            reads.push(r);
        }
    }
    queue.submit([enc.finish()]);
    let left = Arc::new(AtomicUsize::new(reads.len()));
    for r in &reads {
        let l = left.clone();
        r.slice(..).map_async(wgpu::MapMode::Read, move |_| { l.fetch_sub(1, Ordering::Release); });
    }
    Ok(Job { device, reads, left })
}

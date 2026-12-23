//! Synchronous compute for asset baking and terrain. Shares the renderer's device.
use bevy::prelude::*;
use bevy::render::renderer::{RenderDevice, RenderQueue};
use std::collections::HashMap;
use std::hash::{BuildHasher, Hash};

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

/// Checks WGSL and formats problems with the offending source lines.
pub fn validate(src: &str) -> Result<(), String> {
    let module = wgpu::naga::front::wgsl::parse_str(src).map_err(|e| e.emit_to_string(src))?;
    wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(), wgpu::naga::valid::Capabilities::all()).validate(&module).map_err(|e| e.emit_to_string(src))?;
    Ok(())
}

/// Compiles (cached) and runs `main`, waiting for the results.
pub fn run(world: &mut World, src: &str, binds: &[Bind], groups: [u32; 3]) -> Result<Vec<Vec<u8>>, String> {
    let Some(device) = world.get_resource::<RenderDevice>().cloned() else { return Err("no GPU device is available".into()) };
    let queue = world.resource::<RenderQueue>().clone();
    let dev = device.wgpu_device();
    let mut cache = world.get_resource_or_init::<Kernels>();
    let key = hash(src);
    if !cache.0.contains_key(&key) {
        validate(src)?;
        let module = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("ultra kernel"), source: wgpu::ShaderSource::Wgsl(src.into()) });
        let p = dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some("ultra kernel"), layout: None, module: &module, entry_point: Some("main"), compilation_options: Default::default(), cache: None });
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
    for r in &reads {
        r.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    }
    dev.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).map_err(|e| format!("GPU wait failed: {e}"))?;
    Ok(reads
        .iter()
        .map(|r| {
            let v = r.slice(..).get_mapped_range().map(|m| m.to_vec()).unwrap_or_default();
            r.unmap();
            v
        })
        .collect())
}

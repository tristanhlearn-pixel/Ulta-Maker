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

/// Checks WGSL and formats problems with the offending source lines.
pub fn validate(src: &str) -> Result<(), String> {
    let module = wgpu::naga::front::wgsl::parse_str(src).map_err(|e| e.emit_to_string(src))?;
    wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(), wgpu::naga::valid::Capabilities::all()).validate(&module).map_err(|e| e.emit_to_string(src))?;
    Ok(())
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

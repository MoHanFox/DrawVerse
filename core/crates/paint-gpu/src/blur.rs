use super::*;
use paint_ops::BlurBlock;
use wgpu::BufferUsages as Usage;

#[derive(Debug)]
pub(super) struct Cache {
    pipeline: wgpu::ComputePipeline,
    effects: Option<wgpu::ComputePipeline>,
    buffers: Vec<wgpu::Buffer>,
}
impl Gpu {
    pub(super) fn run_blur(&self, src: &[Rgba], b: &BlurBlock<'_>) -> Result<Vec<Rgba>, String> {
        let mut cache = self.blur_cache.lock().map_err(|_| "blur cache")?;
        if self.failed.load(Ordering::Acquire)
            || b.radius > 1000
            || !(1..=1024).contains(&b.side)
            || !matches!(b.passes, 0 | 1 | 3)
            || (b.passes == 0) == (b.segments.is_empty() && b.effect.is_none())
            || b.effect.is_some_and(|(kind, p)| {
                !b.segments.is_empty()
                    || !p.iter().all(|x| x.is_finite())
                    || match kind {
                        3 => b.radius == 0 || p[0] != b.radius as f32,
                        7 | 10 => b.radius != 1,
                        8 => b.radius != 0,
                        9 => !(1..=256).contains(&b.radius) || p[0] != b.radius as f32,
                        _ => true,
                    }
            })
            || b.segments.len() > 131072
        {
            return Err("invalid or unsupported blur".into());
        }
        let n = b.side + 2 * b.radius;
        let size = (n * n * 16) as u64;
        let output = (b.side * b.side * 16) as u64;
        let device = &self.device;
        if n * n != src.len() || size > u64::from(device.limits().max_storage_buffer_binding_size) {
            return Err("blur storage budget".into());
        }
        if cache.is_none() {
            device.push_error_scope(wgpu::ErrorFilter::Validation);
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Blur"),
                source: wgpu::ShaderSource::Wgsl(include_str!("blur.wgsl").into()),
            });
            let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Blur"),
                layout: None,
                module: &shader,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                cache: None,
            });
            if let Some(error) = pollster::block_on(device.pop_error_scope()) {
                return Err(error.to_string());
            }
            *cache = Some(Cache {
                pipeline,
                effects: None,
                buffers: Vec::new(),
            });
        }
        let cache = cache.as_mut().unwrap();
        if b.effect.is_some() && cache.effects.is_none() {
            device.push_error_scope(wgpu::ErrorFilter::Validation);
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Layer effects"),
                source: wgpu::ShaderSource::Wgsl(include_str!("effects.wgsl").into()),
            });
            let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Layer effects"),
                layout: None,
                module: &shader,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                cache: None,
            });
            if let Some(error) = pollster::block_on(device.pop_error_scope()) {
                return Err(error.to_string());
            }
            cache.effects = Some(pipeline);
        }
        let pipeline = if b.effect.is_some() {
            cache.effects.as_ref().unwrap()
        } else {
            &cache.pipeline
        };
        let io = Usage::STORAGE | Usage::COPY_SRC | Usage::COPY_DST;
        let mut requests = vec![
            (size, io),
            (size, io),
            (output, Usage::MAP_READ | Usage::COPY_DST),
        ];
        let mut params = Vec::new();
        for i in 0..b.passes.max(1) {
            let r = if b.passes == 0 {
                b.radius
            } else {
                (b.radius + i) / b.passes
            };
            if r == 0 && b.passes > 0 {
                continue;
            }
            let mut data = vec![[n as f32, r as f32, b.side as f32, b.segments.len() as f32]];
            if let Some((kind, parameters)) = b.effect {
                data[0][3] = kind as f32;
                data.push([
                    b.origin[0] as f32,
                    b.origin[1] as f32,
                    b.dims[0] as f32,
                    b.dims[1] as f32,
                ]);
                data.push(parameters);
            } else if b.passes == 0 {
                let scale = r as f32;
                data.push([b.origin[0] as f32, b.origin[1] as f32, scale, 0.]);
                for &(a, end, strength) in b.segments {
                    data.push([a[0], a[1], end[0], end[1]]);
                    data.push([strength, 0., 0., 0.]);
                }
            }
            requests.push(((data.len() * 16) as u64, Usage::STORAGE | Usage::COPY_DST));
            params.push(data);
        }
        for (i, (bytes, usage)) in requests.into_iter().enumerate() {
            if cache.buffers.get(i).is_some_and(|v| v.size() >= bytes) {
                continue;
            }
            device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
            let buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Blur block"),
                size: bytes,
                usage,
                mapped_at_creation: false,
            });
            if let Some(err) = pollster::block_on(device.pop_error_scope()) {
                return Err(err.to_string());
            }
            if i == cache.buffers.len() {
                cache.buffers.push(buf);
            } else {
                cache.buffers[i] = buf;
            }
        }
        let buffers = &cache.buffers;
        let mut encoder = device.create_command_encoder(&Default::default());
        self.queue
            .write_buffer(&buffers[0], 0, bytemuck::cast_slice(src));
        let mut current = 0;
        for (i, data) in params.iter().enumerate() {
            self.queue
                .write_buffer(&buffers[3 + i], 0, bytemuck::cast_slice(data));
            for _ in 0..if b.passes == 0 { 1 } else { 2 } {
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &pipeline.get_bind_group_layout(0),
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: buffers[current].as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: buffers[1 - current].as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: buffers[3 + i].as_entire_binding(),
                        },
                    ],
                });
                let mut pass = encoder.begin_compute_pass(&Default::default());
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &group, &[]);
                if matches!(b.effect, Some((9, _))) {
                    let cells = (b.side.div_ceil(b.radius) + 1) as u32;
                    pass.dispatch_workgroups(
                        if b.radius < 8 {
                            cells.div_ceil(64)
                        } else {
                            cells
                        },
                        cells,
                        1,
                    );
                } else if b.passes == 0 {
                    pass.dispatch_workgroups((b.side as u32).div_ceil(64), b.side as u32, 1);
                } else {
                    pass.dispatch_workgroups((n as u32).div_ceil(64), (n as u32).div_ceil(128), 1);
                }
                current = 1 - current;
            }
        }
        if b.effect.is_some() {
            encoder.copy_buffer_to_buffer(&buffers[current], 0, &buffers[2], 0, output);
        } else {
            for y in 0..b.side {
                encoder.copy_buffer_to_buffer(
                    &buffers[current],
                    (((y + b.radius) * n + b.radius) * 16) as u64,
                    &buffers[2],
                    (y * b.side * 16) as u64,
                    (b.side * 16) as u64,
                );
            }
        }
        self.queue.submit([encoder.finish()]);
        self.submissions.fetch_add(1, Ordering::Relaxed);
        self.read_result(&buffers[2], output)
    }
}

#[cfg(test)]
include!("tests/blur_cases.rs");

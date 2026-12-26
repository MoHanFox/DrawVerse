use super::*;
use paint_ops::TipGrid;
use wgpu::BufferUsages as U;

#[derive(Debug, Default)]
pub(super) struct Cache {
    pipeline: Option<wgpu::ComputePipeline>,
    buffers: Option<Buffers>,
    params: Option<wgpu::Buffer>,
    source: Vec<u8>,
    last: Option<(TipGrid, Arc<Vec<f32>>)>,
    invalid: bool,
}
impl Gpu {
    pub(super) fn run_tip(&self, g: TipGrid, bytes: &[u8]) -> Option<Arc<Vec<f32>>> {
        let mut c = self.tip_cache.lock().ok()?;
        if self.failed.load(Ordering::Acquire) || c.invalid {
            return None;
        }
        let [w, h] = g.size;
        let n = u64::from(w) * u64::from(h);
        if w == 0
            || h == 0
            || w > 16384
            || h > 16384
            || n > 64 * 1024 * 1024
            || u64::from(g.image[0]) * u64::from(g.image[1]) != bytes.len() as u64
            || (g.image[0] == 0) != (g.image[1] == 0)
            || bytes.len() > 16 * 1024 * 1024
            || !(g.aspect > 0.)
            || !g
                .profile
                .iter()
                .chain(&g.origin)
                .chain(&g.rotation)
                .all(|v| v.is_finite())
        {
            return None;
        }
        let same = c.source == bytes;
        if let Some((key, mask)) = &c.last {
            if same && *key == g {
                return Some(mask.clone());
            }
        }
        let d = &self.device;
        if c.pipeline.is_none() {
            d.push_error_scope(wgpu::ErrorFilter::Validation);
            let shader = d.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Brush tip raster"),
                source: wgpu::ShaderSource::Wgsl(include_str!("tip.wgsl").into()),
            });
            let pipeline = d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Brush tip raster"),
                layout: None,
                module: &shader,
                entry_point: Some("main"),
                compilation_options: Default::default(),
                cache: None,
            });
            if let Some(err) = pollster::block_on(d.pop_error_scope()) {
                eprintln!("Brush compute unavailable: {err}");
                c.invalid = true;
                return None;
            }
            c.pipeline = Some(pipeline);
        }
        c.last = None;
        let rows = (4 * 1024 * 1024 / w).min(h);
        let capacity = (u64::from(rows) * u64::from(w) * 4).next_multiple_of(16);
        let input_size = (bytes.len() as u64).max(4).next_multiple_of(4);
        let allocate = c
            .buffers
            .as_ref()
            .is_none_or(|b| b.input.size() < input_size || b.output.size() < capacity);
        if allocate {
            let make = |size, usage| {
                d.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Brush raster"),
                    size,
                    usage,
                    mapped_at_creation: false,
                })
            };
            let params = make(64, U::UNIFORM | U::COPY_DST);
            let input = make(input_size, U::STORAGE | U::COPY_DST);
            let output = make(capacity, U::STORAGE | U::COPY_SRC);
            let readback = make(capacity, U::MAP_READ | U::COPY_DST);
            let group = d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Brush raster"),
                layout: &c.pipeline.as_ref()?.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: params.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: input.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: output.as_entire_binding(),
                    },
                ],
            });
            c.params = Some(params);
            c.buffers = Some(Buffers {
                input,
                output,
                readback,
                group,
            });
        }
        if !same || allocate {
            c.source.clear();
            c.source.extend_from_slice(bytes);
            if !bytes.is_empty() {
                c.source.resize(input_size as usize, 0);
                self.queue
                    .write_buffer(&c.buffers.as_ref()?.input, 0, &c.source);
                c.source.truncate(bytes.len());
            }
        }
        let b = c.buffers.as_ref()?;
        let mut values = Vec::new();
        values.try_reserve_exact(n as usize).ok()?;
        for row in (0..h).step_by(rows as usize) {
            let count = rows.min(h - row);
            let size = (u64::from(w) * u64::from(count) * 4).next_multiple_of(16);
            let params = [
                w,
                count,
                row,
                0,
                g.origin[0].to_bits(),
                g.origin[1].to_bits(),
                g.rotation[0].to_bits(),
                g.rotation[1].to_bits(),
                g.profile[0].to_bits(),
                g.profile[1].to_bits(),
                g.aspect.to_bits(),
                0,
                g.image[0],
                g.image[1],
                0,
                0,
            ];
            self.queue
                .write_buffer(c.params.as_ref()?, 0, bytemuck::cast_slice(&params));
            let mut encoder = d.create_command_encoder(&Default::default());
            {
                let mut pass = encoder.begin_compute_pass(&Default::default());
                pass.set_pipeline(c.pipeline.as_ref()?);
                pass.set_bind_group(0, &b.group, &[]);
                pass.dispatch_workgroups(w.div_ceil(16), count.div_ceil(16), 1);
            }
            encoder.copy_buffer_to_buffer(&b.output, 0, &b.readback, 0, size);
            self.queue.submit([encoder.finish()]);
            self.submissions.fetch_add(1, Ordering::Relaxed);
            self.read_mapped(&b.readback, size, |data| {
                let raster =
                    bytemuck::try_cast_slice::<u8, f32>(data).map_err(|e| e.to_string())?;
                values.extend_from_slice(&raster[..(w * count) as usize]);
                Ok(())
            })
            .ok()?;
        }
        let values = Arc::new(values);
        c.last = Some((g, values.clone()));
        Some(values)
    }
}

// A document actor never waits for a stamp. The bounded worker owns no
// document pointers. An obsolete pressure sample cannot build a queue.
type Job = (TipGrid, Vec<u8>);
#[derive(Default, Debug)]
pub(super) struct Worker {
    sender: OnceLock<Option<std::sync::mpsc::SyncSender<Job>>>,
    busy: Arc<AtomicBool>,
    pub(super) hits: AtomicU64,
}

impl Worker {
    pub(super) fn get(&self, gpu: &Arc<Gpu>, g: TipGrid, bytes: &[u8]) -> Option<Arc<Vec<f32>>> {
        if gpu.failed.load(Ordering::Acquire) || bytes.len() > 16 * 1024 * 1024 {
            return None;
        }
        {
            let c = gpu.tip_cache.try_lock().ok()?;
            if c.invalid {
                return None;
            }
            if let Some((key, mask)) = &c.last {
                if *key == g && c.source == bytes {
                    self.hits.fetch_add(1, Ordering::Relaxed);
                    return Some(mask.clone());
                }
            }
        }
        let sender = self
            .sender
            .get_or_init(|| {
                let (tx, rx) = std::sync::mpsc::sync_channel::<Job>(1);
                let gpu = gpu.clone();
                let busy = self.busy.clone();
                std::thread::Builder::new()
                    .name("brush-raster".into())
                    .spawn(move || {
                        while let Ok((grid, image)) = rx.recv() {
                            let _ = gpu.run_tip(grid, &image);
                            busy.store(false, Ordering::Release);
                        }
                    })
                    .ok()?;
                Some(tx)
            })
            .as_ref()?;
        if !self.busy.swap(true, Ordering::AcqRel) && sender.try_send((g, bytes.to_vec())).is_err()
        {
            self.busy.store(false, Ordering::Release);
        }
        None
    }
}

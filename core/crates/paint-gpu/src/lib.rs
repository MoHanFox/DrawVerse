//! Device ownership is outside paint-core. CPU data remains authoritative.
mod blur;
mod tip;
mod stamp;
use paint_ops::{Cpu, Executor, Operator, Rgba};
use std::collections::BTreeMap;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex, OnceLock, Weak,
};

#[derive(Clone, Debug)]
pub struct Hardware {
    pub id: String,
    pub name: String,
    pub backend: String,
}
struct Adapter {
    hardware: Hardware,
    adapter: wgpu::Adapter,
}
static ADAPTERS: OnceLock<Vec<Adapter>> = OnceLock::new();
fn adapters() -> &'static [Adapter] {
    ADAPTERS.get_or_init(|| {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..Default::default()
        });
        let mut devices = instance.enumerate_adapters(wgpu::Backends::PRIMARY);
        devices.sort_by_key(|a| match a.get_info().device_type {
            wgpu::DeviceType::DiscreteGpu => 0,
            wgpu::DeviceType::IntegratedGpu => 1,
            _ => 2,
        });
        devices
            .into_iter()
            .filter(|a| a.get_info().device_type != wgpu::DeviceType::Cpu)
            .map(|adapter| {
                let info = adapter.get_info();
                Adapter {
                    hardware: Hardware {
                        id: format!(
                            "{:?}:{:08x}:{:08x}:{}",
                            info.backend, info.vendor, info.device, info.name
                        ),
                        name: info.name,
                        backend: format!("{:?}", info.backend),
                    },
                    adapter,
                }
            })
            .collect()
    })
}
pub fn hardware() -> Vec<Hardware> {
    adapters().iter().map(|a| a.hardware.clone()).collect()
}

#[derive(Debug)]
pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    label: String,
    failed: Arc<AtomicBool>,
    serial: Mutex<Option<Buffers>>,
    blur_cache: Mutex<Option<blur::Cache>>,
    tip_cache: Mutex<tip::Cache>,
    stamps: Mutex<stamp::Cache>,
    wet_pipelines: std::sync::OnceLock<Option<stamp::WetPipelines>>,
    commits: OnceLock<std::sync::mpsc::SyncSender<CommitJob>>,
    sources: Mutex<SourceCache>,
    wide_pages: bool,
    discrete: bool,
    submissions: AtomicU64,
    sync_reads: AtomicU64,
    mapped_bytes: AtomicU64,
    map_wait_ns: AtomicU64,
}
#[derive(Debug)]
struct Buffers {
    input: wgpu::Buffer,
    output: wgpu::Buffer,
    readback: wgpu::Buffer,
    group: wgpu::BindGroup,
}
#[derive(Debug, Default)]
struct SourceCache {
    buffer: Option<wgpu::Buffer>,
    slots: BTreeMap<usize, u32>,
    // Weak identities prevent address reuse without pinning a completed session's RAM.
    identities: Vec<Weak<paint_ops::SourcePixels>>,
}
impl SourceCache {
    fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        tiles: &[paint_ops::SourceTile],
    ) -> Result<(Vec<u32>, bool), String> {
        if tiles.iter().any(|tile| !tile.is_valid()) {
            return Err("invalid source tile".into());
        }
        let limit = paint_ops::MAX_SOURCE_TILES
            .min(device.limits().max_storage_buffer_binding_size as usize / 65536);
        if tiles.len() > limit {
            return Err("GPU source cache budget".into());
        }
        let needed = tiles
            .iter()
            .filter(|t| !self.slots.contains_key(&(Arc::as_ptr(&t.pixels) as usize)))
            .count();
        if self.slots.len() + needed > limit {
            self.slots.clear();
            self.identities.clear();
        }
        let required = (self.slots.len() + tiles.len())
            .min(limit)
            .max(1)
            .next_power_of_two()
            .min(limit) as u64
            * 65536;
        let mut recreated = false;
        if self.buffer.as_ref().is_none_or(|b| b.size() < required) {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Immutable liquify sources"),
                size: required,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            if let Some(old) = &self.buffer {
                let mut encoder = device.create_command_encoder(&Default::default());
                encoder.copy_buffer_to_buffer(old, 0, &buffer, 0, old.size());
                queue.submit([encoder.finish()]);
            }
            self.buffer = Some(buffer);
            recreated = true;
        }
        let mut result = Vec::with_capacity(tiles.len());
        for tile in tiles {
            let key = Arc::as_ptr(&tile.pixels) as usize;
            let slot = if let Some(slot) = self.slots.get(&key) {
                *slot
            } else {
                let slot = self.slots.len() as u32;
                queue.write_buffer(
                    self.buffer.as_ref().expect("source buffer"),
                    u64::from(slot) * 65536,
                    bytemuck::cast_slice(&tile.pixels[..]),
                );
                self.slots.insert(key, slot);
                self.identities.push(Arc::downgrade(&tile.pixels));
                slot
            };
            result.push(slot);
        }
        Ok((result, recreated))
    }
}
impl Gpu {
    pub fn open(id: &str) -> Result<Self, String> {
        let adapter = adapters()
            .iter()
            .find(|a| id == "auto" || a.hardware.id == id)
            .ok_or("没有可用的 GPU 计算硬件")?;
        let (device, queue) =
            pollster::block_on(adapter.adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("DrawVerse compute"),
                required_limits: wgpu::Limits {
                    max_storage_buffer_binding_size: adapter.adapter.limits().max_storage_buffer_binding_size.min(200 * 1024 * 1024),
                    ..Default::default()
                },
                ..Default::default()
            }))
            .map_err(|e| e.to_string())?;
        let failed = Arc::new(AtomicBool::new(false));
        let signal = failed.clone();
        device.on_uncaptured_error(Box::new(move |_| {
            signal.store(true, Ordering::Release);
        }));
        let signal = failed.clone();
        device.set_device_lost_callback(move |_, _| {
            signal.store(true, Ordering::Release);
        });
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Shared numeric operators"),
            source: wgpu::ShaderSource::Wgsl(include_str!("operators.wgsl").into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Elastic / remap"),
            layout: None,
            module: &shader,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        if let Some(error) = pollster::block_on(device.pop_error_scope()) {
            return Err(error.to_string());
        }
        Ok(Self {
            device,
            queue,
            pipeline,
            label: format!("{} ({})", adapter.hardware.name, adapter.hardware.backend),
            failed,
            serial: Mutex::new(None),
            blur_cache: Mutex::new(None),
            tip_cache: Mutex::new(tip::Cache::default()),
            stamps: Default::default(),
            wet_pipelines: Default::default(),
            commits: Default::default(),
            sources: Mutex::new(SourceCache::default()),
            discrete: adapter.adapter.get_info().device_type == wgpu::DeviceType::DiscreteGpu,
            wide_pages: std::env::var_os("DV_LEGACY_STAMP_PAGES").is_none(),
            submissions: AtomicU64::new(0),
            sync_reads: AtomicU64::new(0),
            mapped_bytes: AtomicU64::new(0),
            map_wait_ns: AtomicU64::new(0),
        })
    }
    pub fn submissions(&self) -> u64 {
        self.submissions.load(Ordering::Relaxed)
    }
}
impl Executor for Gpu {
    fn scalar_stamp_capacity(&self)->usize { if self.wide_pages { stamp::SCALAR_PAGE } else { 512 } }
    fn stamp_supported(&self)->bool { !self.failed.load(Ordering::Acquire) }
    fn stamp(&self,s:&paint_ops::Stamp<'_>,t:&[paint_ops::StampTile],fetch:&dyn Fn(usize,usize)->Option<Vec<Rgba>>)->Option<Vec<paint_ops::StampResult>>{
        self.run_stamp(s,t,fetch,None)
    }
    fn raster_tip(&self, grid: paint_ops::TipGrid, texels: &[u8]) -> Option<Arc<Vec<f32>>> {
        self.run_tip(grid, texels)
    }
    fn prepare_sources(&self, tiles: &[paint_ops::SourceTile]) -> Result<(), String> {
        let mut buffers = self.serial.lock().map_err(|_| "GPU queue poisoned")?;
        let mut sources = self.sources.lock().map_err(|_| "GPU sources poisoned")?;
        let (_, recreated) = sources.prepare(&self.device, &self.queue, tiles)?;
        if recreated {
            *buffers = None;
        }
        self.queue.submit([]);
        Ok(())
    }
    fn name(&self) -> String {
        self.label.clone()
    }
    fn execute(&self, op: &Operator) -> Result<Vec<Rgba>, String> {
        let mut buffers = self.serial.lock().map_err(|_| "GPU queue poisoned")?;
        if self.failed.load(Ordering::Acquire) {
            return Err("GPU device unavailable".into());
        }
        op.validate()?;
        let tiles = match op {
            Operator::Adjustment(_) | Operator::Elastic(_) => &[][..],
            Operator::Remap(v) | Operator::RemapBlocks(v) => &v.source,
        };
        let mut sources = self.sources.lock().map_err(|_| "GPU sources poisoned")?;
        let (slots, recreated) = sources.prepare(&self.device, &self.queue, tiles)?;
        if recreated {
            *buffers = None;
        }
        let packed = paint_ops::pack_with_sources(op, &slots)?;
        let bytes = bytemuck::cast_slice::<Rgba, u8>(&packed);
        let output_size = (op.count() * 16) as u64;
        let limits = self.device.limits();
        if bytes.len() as u64 > u64::from(limits.max_storage_buffer_binding_size)
            || output_size > u64::from(limits.max_storage_buffer_binding_size)
        {
            return Err("GPU storage binding budget".into());
        }
        if buffers
            .as_ref()
            .is_none_or(|b| b.input.size() < bytes.len() as u64 || b.output.size() < output_size)
        {
            let input = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Operator input"),
                size: (bytes.len() as u64)
                    .next_power_of_two()
                    .min(u64::from(limits.max_storage_buffer_binding_size))
                    .max(buffers.as_ref().map_or(0, |b| b.input.size())),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let capacity = output_size
                .next_power_of_two()
                .min(u64::from(limits.max_storage_buffer_binding_size))
                .max(buffers.as_ref().map_or(0, |b| b.output.size()));
            let output = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Operator output"),
                size: capacity,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Bounded readback"),
                size: capacity,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: input.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: output.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: sources
                            .buffer
                            .as_ref()
                            .expect("source buffer")
                            .as_entire_binding(),
                    },
                ],
            });
            *buffers = Some(Buffers {
                input,
                output,
                readback,
                group,
            });
        }
        let Buffers {
            input,
            output,
            readback,
            group,
        } = buffers.as_ref().expect("buffers");
        self.queue.write_buffer(input, 0, bytes);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, group, &[]);
            let count = match op {
                Operator::Remap(v) => op.count() / (v.stride * v.stride) as usize,
                _ => op.count(),
            };
            let groups = (count as u32).div_ceil(64);
            pass.dispatch_workgroups(groups.min(65535), groups.div_ceil(65535), 1);
        }
        encoder.copy_buffer_to_buffer(output, 0, readback, 0, output_size);
        self.queue.submit([encoder.finish()]);
        self.submissions.fetch_add(1, Ordering::Relaxed);
        self.read_result(readback,output_size)
    }

    fn blur(&self,src:&[Rgba],block:&paint_ops::BlurBlock<'_>)->Option<Vec<Rgba>> {
        self.run_blur(src,block).ok()
    }
}

impl Gpu {
    fn read_result(&self, readback:&wgpu::Buffer,output_size:u64)->Result<Vec<Rgba>,String>{
        let result = self.read_mapped(readback, output_size, |mapped| {
            bytemuck::try_cast_slice::<u8, Rgba>(mapped)
                .map_err(|e| e.to_string()).map(|x| x.to_vec())
        })?;
        if result.iter().flatten().any(|v| !v.is_finite()) {
            return Err("non-finite GPU result".into());
        }
        Ok(result)
    }
    fn read_mapped<T>(&self, readback:&wgpu::Buffer,output_size:u64,
        consume: impl FnOnce(&[u8])->Result<T,String>)->Result<T,String>{
        self.read_mapped_overlap(readback, output_size, || (), |data, ()| consume(data))
    }

    fn read_mapped_overlap<T, P>(&self, readback: &wgpu::Buffer, output_size: u64,
        prepare: impl FnOnce() -> P,
        consume: impl FnOnce(&[u8], P) -> Result<T, String>) -> Result<T, String> {
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        readback
            .slice(..output_size)
            .map_async(wgpu::MapMode::Read, move |r| {
                let _ = send.send(r);
            });
        let prepared = prepare();
        let started = std::time::Instant::now();
        // Poll with a finite timeout; device loss cannot hold a document actor forever.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            self.device
                .poll(wgpu::PollType::Poll)
                .map_err(|e| e.to_string())?;
            match receive.try_recv() {
                Ok(result) => {
                    result.map_err(|e| e.to_string())?;
                    break;
                }
                Err(std::sync::mpsc::TryRecvError::Empty)
                    if std::time::Instant::now() < deadline =>
                {
                    std::thread::yield_now()
                }
                _ => {
                    self.failed.store(true, Ordering::Release);
                    return Err("GPU readback timeout/device loss".into());
                }
            }
        }
        self.map_wait_ns.fetch_add(started.elapsed().as_nanos() as u64, Ordering::Relaxed);
        self.sync_reads.fetch_add(1, Ordering::Relaxed);
        self.mapped_bytes.fetch_add(output_size, Ordering::Relaxed);
        let mapped = readback.slice(..output_size).get_mapped_range();
        let result = consume(&mapped, prepared);
        drop(mapped);
        readback.unmap();
        if self.failed.load(Ordering::Acquire) {
            return Err("GPU device failed during execution".into());
        }
        result
    }
}

/// Retains a visible fallback reason. A failed backend is disabled for this executor.
#[derive(Debug)]
pub struct Accelerated {
    gpu: Option<Arc<Gpu>>,
    raster: tip::Worker,
    reason: Mutex<String>,
    disabled: AtomicBool,
}
type CommitJob = (Arc<Gpu>, u64, Option<paint_ops::WetHandle>, std::sync::mpsc::Sender<Result<(), String>>, Box<dyn Send>, Option<paint_ops::CommitWake>);
impl Accelerated {
    pub fn new(id: &str) -> Self {
        match Gpu::open(id) {
            Ok(gpu) => {
                let gpu = Arc::new(gpu);
                gpu.prepare_brushes();
                Self {
                    gpu: Some(gpu),
                    raster: Default::default(),
                    reason: Mutex::new(String::new()),
                    disabled: AtomicBool::new(false),
                }
            }
            Err(reason) => Self {
                gpu: None,
                raster: Default::default(),
                reason: Mutex::new(reason),
                disabled: AtomicBool::new(true),
            },
        }
    }
    pub fn material_uploads(&self) -> u64 {
        self.gpu.as_ref().map_or(0, |gpu| gpu.material_uploads())
    }
    /// Completed blocking maps, bytes including flags, CPU nanoseconds waiting.
    pub fn readback_stats(&self) -> (u64,u64,u64) {
        self.gpu.as_ref().map_or((0,0,0), |g| (
            g.sync_reads.load(Ordering::Relaxed),
            g.mapped_bytes.load(Ordering::Relaxed),
            g.map_wait_ns.load(Ordering::Relaxed),
        ))
    }
    pub fn brush_stats(&self)->(u64,u64) {
        self.gpu.as_ref().map_or((0,0),|gpu|gpu.brush_stats())
    }
    pub fn raster_hits(&self) -> u64 {
        self.raster.hits.load(Ordering::Relaxed)
    }
    pub fn status(&self) -> String {
        let reason = self.reason.lock().unwrap_or_else(|e| e.into_inner());
        if self.disabled.load(Ordering::Acquire) {
            format!("CPU：{reason}")
        } else {
            format!("GPU：{}", self.gpu.as_ref().expect("enabled GPU").name())
        }
    }
}
impl Executor for Accelerated {
    fn wet_stamp(&self, stamp:&paint_ops::Stamp<'_>, grid:&paint_ops::WetGrid<'_>,
        tiles:&[paint_ops::StampTile], fetch:&dyn Fn(usize,usize)->Option<Vec<Rgba>>)
        ->Option<Vec<(paint_ops::PendingCoverage,Option<paint_ops::PendingCoverage>)>> {
        if !self.stamp_supported() { return None; }
        self.gpu.as_ref()?.run_wet(stamp, grid, tiles, fetch)
    }
    fn wet_mix(&self, input:paint_ops::WetMixInput<'_>, fetch:&dyn Fn(usize)->Option<Rgba>) -> Option<paint_ops::WetHandle> {
        if !self.stamp_supported() { return None; }
        self.gpu.as_ref()?.mix_wet(input, fetch)
    }

    fn queue_coverage(&self, id: u64, ink: Option<paint_ops::WetHandle>, temporary: Box<dyn Send>, wake: Option<paint_ops::CommitWake>) -> Option<paint_ops::CoverageCompletion> {
        let gpu = self.gpu.as_ref()?;
        if !gpu.stamps.lock().ok()?.has_snapshots(id) { return None; }
        let queue = gpu.commits.get_or_init(|| {
            let (tx, rx) = std::sync::mpsc::sync_channel::<CommitJob>(4);
            let _ = std::thread::Builder::new().name("gpu-stroke-commit".into()).spawn(move || {
                for (gpu, id, ink, done, temporary, wake) in rx {
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        // Discard the transient pressure planes before enumerating
                        // the final versions, without stalling the input actor.
                        drop(temporary);
                        gpu.finish_snapshots(id, ink.as_ref())
                    })).unwrap_or_else(|_| Err("GPU stroke commit failed".into()));
                    let _ = done.send(result);
                    if let Some(wake) = wake { wake(); }
                }
            });
            tx
        });
        let (done, result) = std::sync::mpsc::channel();
        queue.try_send((gpu.clone(), id, ink, done, temporary, wake)).ok()?;
        Some(result)
    }
    fn finish_coverage(&self, stroke_id:u64, ink:Option<&paint_ops::WetHandle>) -> Result<(),String> {
        self.gpu.as_ref().map_or(Ok(()), |gpu| gpu.finish_snapshots(stroke_id, ink))
    }
    fn prepare_material(&self, primary: Option<&Arc<[u8]>>, secondary: Option<&Arc<[u8]>>, paper: Option<&Arc<Vec<f32>>>) {
        if let Some(gpu) = self.gpu.as_ref().filter(|_| self.stamp_supported()) {
            gpu.prime_material(primary, secondary, paper);
        }
    }
    fn scalar_stamp_capacity(&self)->usize { self.gpu.as_ref().map_or(512, |g| g.scalar_stamp_capacity()) }
    fn stamp_supported(&self)->bool { !self.disabled.load(Ordering::Acquire) && self.gpu.as_ref().is_some_and(|g|g.stamp_supported()) }
    fn stamp(&self,s:&paint_ops::Stamp<'_>,t:&[paint_ops::StampTile],fetch:&dyn Fn(usize,usize)->Option<Vec<Rgba>>)->Option<Vec<paint_ops::StampResult>>{
        if !self.stamp_supported(){return None;}
        self.gpu.as_ref()?.run_stamp(s,t,fetch,self.gpu.as_ref())
    }
    fn raster_tip(&self, grid: paint_ops::TipGrid, texels: &[u8]) -> Option<Arc<Vec<f32>>> {
        if self.disabled.load(Ordering::Acquire) { return None; }
        self.raster.get(self.gpu.as_ref()?,grid,texels)
    }
    fn blur(&self,src:&[Rgba],block:&paint_ops::BlurBlock<'_>)->Option<Vec<Rgba>> {
        if self.disabled.load(Ordering::Acquire){return None;}
        self.gpu.as_ref()?.blur(src,block)
    }
    fn prepare_sources(&self, tiles: &[paint_ops::SourceTile]) -> Result<(), String> {
        if !self.disabled.load(Ordering::Acquire) {
            if let Some(gpu) = &self.gpu {
                if let Err(reason) = gpu.prepare_sources(tiles) {
                    *self.reason.lock().unwrap_or_else(|e| e.into_inner()) = reason;
                    self.disabled.store(true, Ordering::Release);
                }
            }
        }
        Ok(())
    }
    fn name(&self) -> String {
        self.status()
    }
    fn execute(&self, op: &Operator) -> Result<Vec<Rgba>, String> {
        if !self.disabled.load(Ordering::Acquire) {
            if let Some(gpu) = &self.gpu {
                match gpu.execute(op) {
                    Ok(result) => return Ok(result),
                    Err(reason) => {
                        // An invalid request is not a device fault. Successful requests
                        // are validated once by pack, without rescanning source pixels.
                        op.validate()?;
                        *self.reason.lock().unwrap_or_else(|e| e.into_inner()) = reason;
                        self.disabled.store(true, Ordering::Release);
                    }
                }
            }
        }
        Cpu.execute(op)
    }
}

#[cfg(test)]
#[path = "tests/lib_tests.rs"]
mod tests;

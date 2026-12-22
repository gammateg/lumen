use super::*;
use std::ffi::{CStr, c_void};
use std::ptr::null_mut;
type P = *mut c_void;
#[link(name = "nvcuda", kind = "raw-dylib")]
unsafe extern "system" {

    fn cuInit(flags: u32) -> i32;
    fn cuDeviceGetName(name: *mut u8, len: i32, dev: i32) -> i32;
    fn cuDevicePrimaryCtxRetain(ctx: *mut P, dev: i32) -> i32;
    fn cuDevicePrimaryCtxRelease_v2(dev: i32) -> i32;
    fn cuCtxSetCurrent(ctx: P) -> i32;
    fn cuModuleLoadData(module: *mut P, image: *const u8) -> i32;
    fn cuModuleUnload(module: P) -> i32;
    fn cuModuleGetFunction(f: *mut P, module: P, name: *const i8) -> i32;
    fn cuMemAlloc_v2(ptr: *mut u64, n: usize) -> i32;
    fn cuMemFree_v2(ptr: u64) -> i32;
    fn cuMemcpyHtoD_v2(dst: u64, src: *const c_void, n: usize) -> i32;
    fn cuMemcpyDtoH_v2(dst: P, src: u64, n: usize) -> i32;
    fn cuLaunchKernel(
        f: P,
        gx: u32,
        gy: u32,
        gz: u32,
        bx: u32,
        by: u32,
        bz: u32,
        shared: u32,
        stream: P,
        args: *mut P,
        extra: *mut P,
    ) -> i32;
    fn cuGetErrorString(e: i32, msg: *mut *const i8) -> i32;
}
#[track_caller]
fn ok(e: i32) -> R<()> {
    if e == 0 {
        return Ok(());
    }
    let mut msg = std::ptr::null();
    let detail = unsafe {
        if cuGetErrorString(e, &mut msg) == 0 && !msg.is_null() {
            CStr::from_ptr(msg).to_string_lossy().into_owned()
        } else {
            String::new()
        }
    };
    Err(format!(
        "CUDA {e}: {detail} at {}",
        std::panic::Location::caller()
    ))
}
struct Handle(u64);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            cuMemFree_v2(self.0);
        }
    }
}
struct Gpu {
    module: P,
}
impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            if !self.module.is_null() {
                cuModuleUnload(self.module);
            }
            cuDevicePrimaryCtxRelease_v2(0);
        }
    }
}
impl Gpu {
    fn new() -> R<Self> {
        unsafe {
            ok(cuInit(0))?;
            let mut name = [0u8; 256];
            ok(cuDeviceGetName(name.as_mut_ptr(), 256, 0))?;
            eprintln!(
                "CUDA | {}",
                String::from_utf8_lossy(&name).trim_end_matches('\0')
            );
            let mut ctx = null_mut();
            ok(cuDevicePrimaryCtxRetain(&mut ctx, 0))?;
            let mut gpu = Self { module: null_mut() };
            ok(cuCtxSetCurrent(ctx))?;
            let src = include_bytes!("trace.cubin");
            ok(cuModuleLoadData(&mut gpu.module, src.as_ptr()))?;
            Ok(gpu)
        }
    }
    fn buf(&self, n: usize, data: Option<&[[f32; 4]]>) -> R<Handle> {
        let mut ptr = 0;
        unsafe {
            ok(cuMemAlloc_v2(&mut ptr, n))?;
        }
        let b = Handle(ptr);
        if let Some(x) = data {
            assert_eq!(size_of_val(x), n);
            unsafe {
                ok(cuMemcpyHtoD_v2(ptr, x.as_ptr().cast(), n))?;
            }
        }
        Ok(b)
    }
    fn launch(&self, name: &CStr, args: &[&Handle], values: &[usize], grid: &[usize]) -> R<()> {
        let mut k = null_mut();
        let mut params: Vec<u64> = args
            .iter()
            .map(|b| b.0)
            .chain(values.iter().map(|&x| x as u64))
            .collect();
        let mut pointers: Vec<P> = params.iter_mut().map(|p| (p as *mut u64).cast()).collect();
        let (bx, by) = if grid.len() == 1 { (128, 1) } else { (16, 4) };
        let gx = grid[0].div_ceil(bx);
        let gy = grid.get(1).copied().unwrap_or(1).div_ceil(by);
        unsafe {
            ok(cuModuleGetFunction(&mut k, self.module, name.as_ptr()))?;
            ok(cuLaunchKernel(
                k,
                gx as u32,
                gy as u32,
                1,
                bx as u32,
                by as u32,
                1,
                0,
                null_mut(),
                pointers.as_mut_ptr(),
                null_mut(),
            ))
        }
    }

    fn pack(s: &Scene, h: usize) -> Vec<[f32; 4]> {
        let f = (s.target - s.eye).unit();
        let right = f
            .cross(if f.1.abs() > 0.999 {
                V(0., 0., -1.)
            } else {
                V(0., 1., 0.)
            })
            .unit();
        let up = right.cross(f);
        let scale = 2. * (s.fov.to_radians() * 0.5).tan() / h as f32;
        let v = |p: V, t: f32| [p.0, p.1, p.2, t];
        let floor = s.floor.unwrap_or(Mat {
            tex: 0,
            surface: 0,
            c: O,
            metal: 0.,
            rough: 0.,
            glow: 0.,
        });
        let cell = 0.;
        let mut data = vec![
            v(s.eye, scale),
            v(f, cell),
            v(right, s.target.0),
            v(up, s.target.1),
            v(s.sky, s.target.2),
            v(s.horizon, 0.),
            v(s.sun, 0.),
            v(s.light, 0.),
            v(s.rim, 0.),
            v(floor.c, floor.metal),
            [
                floor.rough,
                floor.glow,
                s.floor.is_some() as u8 as f32,
                floor.surface as f32,
            ],
        ];
        for a in &s.items {
            data.extend([
                v(a.pos, a.bound + a.k),
                v(a.axes[0], a.kind as f32),
                v(a.axes[1], a.op as f32),
                v(a.axes[2], a.k),
                v(a.size, a.rad),
                v(a.m.c, a.m.metal),
                [a.m.rough, a.m.glow, a.m.surface as f32, 0.],
            ])
        }
        forest::append(&mut data, s);
        assets::pack(&mut data, s, floor);
        data
    }
    fn draw(&self, s: &Scene, w: usize, h: usize, aa: usize, data: Vec<[f32; 4]>) -> R<Vec<u8>> {
        let scene = self.buf(data.len() * 16, Some(&data))?;

        let mut pixels = self.buf(w * h * 16, None)?;
        let mut glow = self.buf(w * h * 16, None)?;
        let mut temp = self.buf(w * h * 16, None)?;
        let rgb = self.buf(w * h * 3, None)?;
        // Bound temporary sample storage while keeping adjacent rays in the same warp.
        // Bound dispatch times for the more expensive ordered CSG path.
        let budget = if data[5][3] == 0. && s.items.len() > 255 {
            393216
        } else {
            2000000
        };
        let tile = (budget / (aa * aa * w) / 8).max(1) * 8;
        let samples = self.buf(32 * w * tile.min(h) * aa * aa, None)?;
        for y in (0..h).step_by(tile) {
            let rows = tile.min(h - y);
            self.launch(
                c"trace",
                &[&scene, &samples],
                &[w, h, aa, s.items.len(), y, rows],
                &[w * aa, rows * aa],
            )?;
            self.launch(
                c"resolve",
                &[&samples, &pixels, &glow],
                &[w, rows, aa, y],
                &[w, rows],
            )?;
        }
        if s.scatter > 0. {
            for y in (0..h).step_by(96) {
                let rows = (h - y).min(96);
                self.launch(
                    c"mist",
                    &[&scene, &pixels, &glow],
                    &[s.items.len(), w, h, y, rows],
                    &[w, rows],
                )?;
            }
        }
        let mut radiance = self.buf(w * h * 16, None)?;
        self.launch(
            c"clean",
            &[&pixels, &glow, &radiance, &temp],
            &[w, h, s.denoise as usize],
            &[w, h],
        )?;
        std::mem::swap(&mut pixels, &mut radiance);
        std::mem::swap(&mut glow, &mut temp);
        for radius in [h / 90 + 1, h / 40 + 1, h / 24 + 1] {
            for (count, len, step, stride) in [(h, w, 1, w), (w, h, w, 1)] {
                self.launch(
                    c"blur",
                    &[&glow, &temp],
                    &[len, step, stride, radius, count],
                    &[count * len.div_ceil(64)],
                )?;
                std::mem::swap(&mut glow, &mut temp)
            }
        }
        self.launch(c"finish_rgb", &[&pixels, &glow, &rgb], &[w, h], &[w, h])?;
        let mut bytes = vec![0u8; w * h * 3];
        unsafe {
            ok(cuMemcpyDtoH_v2(
                bytes.as_mut_ptr().cast(),
                rgb.0,
                bytes.len(),
            ))?
        }
        Ok(bytes)
    }
}
thread_local! {static GPU: std::cell::OnceCell<Gpu>=const{std::cell::OnceCell::new()};}
pub fn save(s: &Scene, path: &str, w: usize, h: usize, aa: usize, watch: bool) -> R<()> {
    let start = Instant::now();
    let (gpu, data) = if watch {
        (None, Gpu::pack(s, h))
    } else {
        std::thread::scope(|scope| -> R<_> {
            let pack = scope.spawn(|| Gpu::pack(s, h));
            let g = Gpu::new()?;
            Ok((
                Some(g),
                pack.join().map_err(|_| "scene worker failed".to_owned())?,
            ))
        })?
    };
    let bytes = if let Some(g) = gpu.as_ref() {
        g.draw(s, w, h, aa, data)?
    } else {
        GPU.with(|slot| {
            if slot.get().is_none() {
                let _ = slot.set(Gpu::new()?);
            }
            slot.get().unwrap().draw(s, w, h, aa, data)
        })?
    };
    eprintln!(
        "GPU + init + readback {:.3}s",
        start.elapsed().as_secs_f32()
    );
    // The blocking readback has finished. The encoder now owns only host memory.
    if let Some(g) = gpu {
        std::thread::scope(|scope| {
            let writer = scope.spawn(|| encode(&bytes, path, w, h));
            drop(g);
            writer.join().map_err(|_| "PNG worker failed".to_owned())?
        })
    } else {
        let temp = format!("{}.{}.tmp", path, std::process::id());
        let res = encode(&bytes, &temp, w, h)
            .and_then(|_| fs::rename(&temp, path).map_err(|e| e.to_string()));
        if res.is_err() {
            let _ = fs::remove_file(&temp);
        }
        res
    }
}
fn encode(bytes: &[u8], path: &str, w: usize, h: usize) -> R<()> {
    let mut enc = png::Encoder::new(
        BufWriter::new(File::create(path).map_err(|e| e.to_string())?),
        w as u32,
        h as u32,
    );
    enc.set_color(png::ColorType::Rgb);
    enc.set_compression(png::Compression::Fast);
    let mut out = enc.write_header().map_err(|e| e.to_string())?;
    out.write_image_data(bytes).map_err(|e| e.to_string())?;
    out.finish().map_err(|e| e.to_string())
}

#[cfg(test)]
mod gpu_checks {
    use super::*;
    #[test]
    #[ignore = "requires NVIDIA sm_120"]
    fn module_symbols() {
        let gpu = Gpu::new().unwrap();
        for name in [
            c"trace",
            c"resolve",
            c"clean",
            c"mist",
            c"blur",
            c"finish_rgb",
        ] {
            let mut k = null_mut();
            unsafe {
                ok(cuModuleGetFunction(&mut k, gpu.module, name.as_ptr())).unwrap();
            }
            assert!(!k.is_null());
        }
    }
}

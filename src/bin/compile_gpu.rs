// Offline PTX generation for CUDA. All launch offsets are supplied explicitly.
use std::time::Instant;
type R<T> = Result<T, String>;
use std::ptr::{null, null_mut};
type P = *mut std::ffi::c_void;
type C = *const std::ffi::c_void;
#[link(name = "OpenCL", kind = "raw-dylib")]
unsafe extern "system" {
    fn clGetPlatformIDs(n: u32, p: *mut P, c: *mut u32) -> i32;
    fn clGetDeviceIDs(p: P, t: u64, n: u32, d: *mut P, c: *mut u32) -> i32;
    fn clGetDeviceInfo(d: P, q: u32, n: usize, v: P, c: *mut usize) -> i32;
    fn clCreateContext(a: C, n: u32, d: *const P, f: C, u: C, e: *mut i32) -> P;

    fn clCreateProgramWithSource(
        c: P,
        n: u32,
        s: *const *const u8,
        l: *const usize,
        e: *mut i32,
    ) -> P;
    fn clBuildProgram(p: P, n: u32, d: *const P, opt: *const i8, f: C, u: C) -> i32;
    fn clGetProgramInfo(p: P, q: u32, n: usize, v: P, c: *mut usize) -> i32;
    fn clGetProgramBuildInfo(p: P, d: P, q: u32, n: usize, v: P, c: *mut usize) -> i32;
    fn clReleaseProgram(p: P) -> i32;

    fn clReleaseContext(c: P) -> i32;
}
struct Handle(P, unsafe extern "system" fn(P) -> i32);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            (self.1)(self.0);
        }
    }
}
#[track_caller]
fn ok(e: i32) -> R<()> {
    if e == 0 {
        Ok(())
    } else {
        Err(format!(
            "OpenCL GPU error {e} at {}",
            std::panic::Location::caller()
        ))
    }
}
struct Gpu {
    _ctx: Handle,
    _program: Handle,
}
impl Gpu {
    fn new() -> R<Self> {
        unsafe {
            let timer = Instant::now();
            let mut platforms = [null_mut(); 16];
            let mut n = 0;
            ok(clGetPlatformIDs(16, platforms.as_mut_ptr(), &mut n))?;
            let mut devices = vec![];
            for p in platforms.into_iter().take(n as usize) {
                let mut ids = [null_mut(); 16];
                let mut count = 0;
                if clGetDeviceIDs(p, 4, 16, ids.as_mut_ptr(), &mut count) != 0 {
                    continue;
                }
                for d in ids.into_iter().take(count as usize) {
                    let mut name = [0u8; 512];
                    ok(clGetDeviceInfo(
                        d,
                        0x102B,
                        name.len(),
                        name.as_mut_ptr().cast(),
                        null_mut(),
                    ))?;
                    let name = String::from_utf8_lossy(&name)
                        .trim_end_matches('\0')
                        .to_string();
                    devices.push((d, name));
                }
            }
            let (d, name) = devices
                .into_iter()
                .max_by_key(|(_, name)| name.contains("NVIDIA"))
                .ok_or("No OpenCL GPU found")?;
            eprintln!("GPU | {name} {:?}", timer.elapsed());
            let mut e = 0;
            let c = clCreateContext(null(), 1, &d, null(), null(), &mut e);
            ok(e)?;
            let ctx = Handle(c, clReleaseContext);

            eprintln!("context {:?}", timer.elapsed());
            let src = include_bytes!("../trace.cl");
            let p = clCreateProgramWithSource(c, 1, &src.as_ptr(), &src.len(), &mut e);
            ok(e)?;
            let program = Handle(p, clReleaseProgram);
            let status = clBuildProgram(p, 1, &d, c"-cl-std=CL1.2".as_ptr(), null(), null());
            if status != 0 {
                let mut log = vec![0u8; 65536];
                clGetProgramBuildInfo(p, d, 0x1183, log.len(), log.as_mut_ptr().cast(), null_mut());
                return Err(format!(
                    "OpenCL build {status}: {}",
                    String::from_utf8_lossy(&log).trim_end_matches('\0')
                ));
            }
            eprintln!("built {:?}", timer.elapsed());
            let mut len = 0usize;
            ok(clGetProgramInfo(
                p,
                0x1165,
                8,
                (&mut len as *mut usize).cast(),
                null_mut(),
            ))?;
            let mut bin = vec![0u8; len];
            ok(clGetProgramInfo(
                p,
                0x1166,
                8,
                (&mut bin.as_mut_ptr() as *mut *mut u8).cast(),
                null_mut(),
            ))?;
            let ptx = String::from_utf8(bin).map_err(|e| e.to_string())?;
            // CUDA launches have zero OpenCL work offsets. Export kernel entry points for the driver.
            let ptx = ptx
                .trim_end_matches(char::from(0))
                .replace("%envreg3", "0")
                .replace("%envreg4", "0")
                .replace(".entry ", ".visible .entry ");
            if !ptx.contains(".visible .entry trace(") || ptx.contains("%envreg") {
                return Err("unexpected PTX format".into());
            }
            std::fs::write("src/trace.ptx", ptx).map_err(|e| e.to_string())?;
            Ok(Self {
                _ctx: ctx,
                _program: program,
            })
        }
    }
}
fn main() -> R<()> {
    Gpu::new()?;
    Ok(())
}

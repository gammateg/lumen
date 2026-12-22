// Build the device-specific binary once so a short CLI call pays no PTX JIT cost.
use std::{ffi::c_void, ptr::null_mut};
type P = *mut c_void;
#[link(name = "nvcuda", kind = "raw-dylib")]
unsafe extern "system" {
    fn cuInit(flags: u32) -> i32;
    fn cuDevicePrimaryCtxRetain(ctx: *mut P, device: i32) -> i32;
    fn cuCtxSetCurrent(ctx: P) -> i32;
    fn cuLinkCreate_v2(n: u32, opts: P, values: P, state: *mut P) -> i32;
    fn cuLinkAddData_v2(
        state: P,
        kind: u32,
        data: P,
        size: usize,
        name: *const i8,
        n: u32,
        opts: P,
        values: P,
    ) -> i32;
    fn cuLinkComplete(state: P, output: *mut P, size: *mut usize) -> i32;
    fn cuLinkDestroy(state: P) -> i32;
}
fn main() {
    unsafe {
        let mut c = null_mut();
        let mut state = null_mut();
        let mut ptr = null_mut();
        let mut n = 0;
        assert_eq!(cuInit(0), 0);
        assert_eq!(cuDevicePrimaryCtxRetain(&mut c, 0), 0);
        assert_eq!(cuCtxSetCurrent(c), 0);
        // CU_JIT_MAX_REGISTERS keeps more warps resident during divergent traversal.
        let mut opt = 0i32;
        let mut limit = 40usize;
        assert_eq!(
            cuLinkCreate_v2(
                1,
                (&mut opt as *mut i32).cast(),
                (&mut limit as *mut usize).cast(),
                &mut state
            ),
            0
        );
        let mut src = std::fs::read("src/trace.ptx").unwrap();
        src.push(0);
        assert_eq!(
            cuLinkAddData_v2(
                state,
                1,
                src.as_mut_ptr().cast(),
                src.len(),
                c"trace.ptx".as_ptr(),
                0,
                null_mut(),
                null_mut()
            ),
            0
        );
        assert_eq!(cuLinkComplete(state, &mut ptr, &mut n), 0);
        std::fs::write(
            "src/trace.cubin",
            std::slice::from_raw_parts(ptr.cast::<u8>(), n),
        )
        .unwrap();
        assert_eq!(cuLinkDestroy(state), 0);
    }
}

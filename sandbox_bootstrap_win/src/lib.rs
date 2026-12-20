#[cfg(windows)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn RunWinMain(
    instance: *mut std::ffi::c_void,
    _command_line: *const u8,
    _command_show: i32,
    sandbox_info: *mut u8,
) -> i32 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
        turnstone::launch::run_bootstrap(instance, sandbox_info)
    }))
    .unwrap_or_else(|_| {
        eprintln!("turnstone: panic escaped the sandboxed browser entry point");
        199
    })
}

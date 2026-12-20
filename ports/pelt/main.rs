#![windows_subsystem = "windows"]

#[cfg(target_os = "windows")]
use windows_sys::Win32::System::Console;

fn main() {
    #[cfg(target_os = "windows")]
    unsafe {
        let _result = Console::AttachConsole(Console::ATTACH_PARENT_PROCESS);
    }

    pelt::main()
}

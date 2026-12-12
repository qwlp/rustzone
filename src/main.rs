#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

fn main() -> anyhow::Result<()> {
    #[cfg(all(target_os = "windows", not(debug_assertions)))]
    if std::env::args_os().nth(1).is_some() {
        unsafe {
            // Re-attach to the parent console when launched from cmd/PowerShell so CLI flags print normally.
            windows_sys::Win32::System::Console::AttachConsole(
                windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS,
            );
        }
    }

    rustzone::main_desktop()
}

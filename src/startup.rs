use std::path::PathBuf;
use windows::core::{Interface, PCWSTR};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink, KNOWN_FOLDER_FLAG};
use windows::Win32::System::Com::IPersistFile;
use windows::Win32::UI::Shell::SHGetKnownFolderPath;
use windows::Win32::UI::Shell::FOLDERID_Startup;
use windows::Win32::System::Com::CoTaskMemFree;
use std::os::windows::ffi::OsStrExt;

pub fn register_startup() -> Result<(), String> {
    unsafe {
        // Initialize COM
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);

        // Get startup folder path
        let path_pwstr = SHGetKnownFolderPath(&FOLDERID_Startup, KNOWN_FOLDER_FLAG(0), None)
            .map_err(|e| format!("Failed to get Startup folder path: {}", e))?;

        let path_ptr = path_pwstr.0;
        let len = (0..).take_while(|&i| *path_ptr.add(i) != 0).count();
        let slice = std::slice::from_raw_parts(path_ptr, len);
        let startup_dir = String::from_utf16_lossy(slice);
        CoTaskMemFree(Some(path_ptr as *const _));

        let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;
        
        let shortcut_path = PathBuf::from(startup_dir).join("WiFi Monitor.lnk");
        
        // If it already exists, assume it's fine.
        if shortcut_path.exists() {
            return Ok(());
        }

        // Create IShellLinkW
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| format!("Failed to create IShellLinkW: {}", e))?;

        let exe_w: Vec<u16> = current_exe.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        link.SetPath(PCWSTR(exe_w.as_ptr())).map_err(|e| e.to_string())?;
        
        let persist_file: IPersistFile = link.cast().map_err(|e| e.to_string())?;
        let shortcut_w: Vec<u16> = shortcut_path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        
        persist_file.Save(PCWSTR(shortcut_w.as_ptr()), true).map_err(|e| e.to_string())?;

        Ok(())
    }
}

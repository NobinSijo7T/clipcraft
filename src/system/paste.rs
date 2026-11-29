use std::ffi::CString;
use std::os::raw::{c_char, c_int, c_ulong};
use std::process::{Command, Stdio};

#[repr(C)]
struct Xdo {
    _private: [u8; 0],
}

#[link(name = "xdo")]
extern "C" {
    fn xdo_new(display: *const c_char) -> *mut Xdo;
    fn xdo_free(xdo: *mut Xdo);
    fn xdo_send_keysequence_window(
        xdo: *const Xdo,
        window: c_ulong,
        keysequence: *const c_char,
        delay: u32,
    ) -> c_int;
}

/// Simulates a `Ctrl+V` paste keystroke into the currently focused application window.
/// Tries Wayland input tools (`wtype`, `ydotool`), then `xdotool`, and finally `libxdo` FFI.
pub fn simulate_ctrl_v() -> Result<(), String> {
    let has_wayland = std::env::var("WAYLAND_DISPLAY")
        .map(|v| !v.is_empty())
        .unwrap_or(false);

    if has_wayland {
        if let Ok(status) = Command::new("wtype")
            .args(["-M", "ctrl", "v", "-m", "ctrl"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
        {
            if status.success() {
                return Ok(());
            }
        }

        if let Ok(status) = Command::new("ydotool")
            .args(["key", "29:1", "47:1", "47:0", "29:0"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
        {
            if status.success() {
                return Ok(());
            }
        }
    }

    if let Ok(status) = Command::new("xdotool")
        .args(["key", "--clearmodifiers", "ctrl+v"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        if status.success() {
            return Ok(());
        }
    }

    let keyseq = CString::new("ctrl+v").map_err(|e| e.to_string())?;
    unsafe {
        let xdo = xdo_new(std::ptr::null());
        if xdo.is_null() {
            return Err("Unable to initialize libxdo display context".to_string());
        }
        let rc = xdo_send_keysequence_window(xdo, 0, keyseq.as_ptr(), 12_000);
        xdo_free(xdo);
        if rc == 0 {
            Ok(())
        } else {
            Err("libxdo keysequence injection failed".to_string())
        }
    }
}

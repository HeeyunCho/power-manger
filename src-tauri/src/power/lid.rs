#[cfg(not(target_os = "macos"))]
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

#[derive(Clone)]
pub struct LidMonitor {
    #[cfg(not(target_os = "macos"))]
    lid_closed: Arc<AtomicBool>,
}

impl LidMonitor {
    pub fn start() -> Self {
        #[cfg(not(target_os = "macos"))]
        let lid_closed = Arc::new(AtomicBool::new(false));
        #[cfg(windows)]
        {
            let flag = Arc::clone(&lid_closed);
            std::thread::Builder::new()
                .name("lid-monitor".into())
                .spawn(move || {
                    win_lid::run_message_loop(flag);
                })
                .ok();
        }
        Self {
            #[cfg(not(target_os = "macos"))]
            lid_closed,
        }
    }

    pub fn is_lid_closed(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            super::macos::is_lid_closed()
        }
        #[cfg(not(target_os = "macos"))]
        {
            self.lid_closed.load(Ordering::Relaxed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lid_monitor_starts_and_queries_without_panicking() {
        let monitor = LidMonitor::start();
        let _ = monitor.is_lid_closed();
    }
}

#[cfg(windows)]
mod win_lid {
    use std::ffi::c_void;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc, OnceLock,
    };

    use windows_sys::core::GUID;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Power::{
        RegisterPowerSettingNotification, UnregisterPowerSettingNotification,
        POWERBROADCAST_SETTING,
    };

    // GUID_LIDSWITCH_STATE_CHANGE: {BA3E0F4D-B817-4094-A2D1-D56379E6A0F3}
    const GUID_LIDSWITCH_STATE_CHANGE: GUID = GUID {
        data1: 0xBA3E0F4D,
        data2: 0xB817,
        data3: 0x4094,
        data4: [0xA2, 0xD1, 0xD5, 0x63, 0x79, 0xE6, 0xA0, 0xF3],
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
        TranslateMessage, DEVICE_NOTIFY_WINDOW_HANDLE, HWND_MESSAGE, MSG, PBT_POWERSETTINGCHANGE,
        WM_POWERBROADCAST, WNDCLASSW,
    };

    static LID_FLAG: OnceLock<Arc<AtomicBool>> = OnceLock::new();

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_POWERBROADCAST && wparam as u32 == PBT_POWERSETTINGCHANGE && lparam != 0 {
            let setting = &*(lparam as *const POWERBROADCAST_SETTING);
            if guids_equal(&setting.PowerSetting, &GUID_LIDSWITCH_STATE_CHANGE)
                && setting.DataLength >= 4
            {
                let data_ptr = setting.Data.as_ptr() as *const u32;
                let state = *data_ptr;
                // 0 = closed, 1 = open
                if let Some(flag) = LID_FLAG.get() {
                    flag.store(state == 0, Ordering::Relaxed);
                }
            }
            return 1;
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    fn guids_equal(a: &GUID, b: &GUID) -> bool {
        a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
    }

    pub fn run_message_loop(flag: Arc<AtomicBool>) {
        let _ = LID_FLAG.set(flag);

        unsafe {
            let hinstance = GetModuleHandleW(std::ptr::null());
            let class_name: Vec<u16> = "PowerMangerLidWatcher\0".encode_utf16().collect();

            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinstance,
                hIcon: std::ptr::null_mut(),
                hCursor: std::ptr::null_mut(),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: class_name.as_ptr(),
            };

            RegisterClassW(&wc);

            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                std::ptr::null_mut(),
                hinstance,
                std::ptr::null(),
            );

            if hwnd.is_null() {
                return;
            }

            let handle = RegisterPowerSettingNotification(
                hwnd as *mut c_void,
                &GUID_LIDSWITCH_STATE_CHANGE,
                DEVICE_NOTIFY_WINDOW_HANDLE,
            );

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, hwnd, 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            if handle != 0 {
                UnregisterPowerSettingNotification(handle);
            }
        }
    }
}

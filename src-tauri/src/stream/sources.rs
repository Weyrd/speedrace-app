use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum CaptureSource {
    Monitor { index: u32 },
    Window { hwnd: u64, title: String },
}

impl Default for CaptureSource {
    fn default() -> Self {
        Self::Monitor { index: 0 }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct MonitorInfo {
    pub index: u32,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
    #[serde(skip)]
    pub device_name: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct WindowInfo {
    pub hwnd: u64,
    pub title: String,
    pub process_name: String,
    pub iconic: bool,
}

#[cfg(windows)]
pub fn list_monitors() -> Result<Vec<MonitorInfo>, String> {
    use windows::Win32::Graphics::Dxgi::{
        CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory1, IDXGIOutput, DXGI_ERROR_NOT_FOUND,
    };

    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().map_err(|e| e.to_string())?;

        let mut monitors = Vec::new();
        let mut adapter_idx = 0u32;
        loop {
            let adapter: IDXGIAdapter1 = match factory.EnumAdapters1(adapter_idx) {
                Ok(a) => a,
                Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
                Err(e) => return Err(e.to_string()),
            };

            let mut out_idx = 0u32;
            loop {
                let output: IDXGIOutput = match adapter.EnumOutputs(out_idx) {
                    Ok(o) => o,
                    Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
                    Err(e) => return Err(e.to_string()),
                };
                let desc = output.GetDesc().map_err(|e| e.to_string())?;

                let r = desc.DesktopCoordinates;
                let width = (r.right - r.left).max(0) as u32;
                let height = (r.bottom - r.top).max(0) as u32;
                let device_name = String::from_utf16_lossy(&desc.DeviceName)
                    .trim_end_matches('\0')
                    .to_string();

                monitors.push(MonitorInfo {
                    index: out_idx,
                    width,
                    height,
                    primary: r.left == 0 && r.top == 0,
                    device_name,
                });
                out_idx += 1;
            }

            if !monitors.is_empty() {
                break;
            }
            adapter_idx += 1;
        }

        Ok(monitors)
    }
}

#[cfg(not(windows))]
pub fn list_monitors() -> Result<Vec<MonitorInfo>, String> {
    Err("monitor capture is only supported on Windows".into())
}

#[cfg(windows)]
pub fn list_windows() -> Result<Vec<WindowInfo>, String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
    use windows::Win32::UI::WindowsAndMessaging::IsIconic;
    use windows_capture::window::Window;

    let wins = Window::enumerate().map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for w in wins {
        let Ok(title) = w.title() else { continue };
        if title.trim().is_empty() {
            continue;
        }
        let hwnd = w.as_raw_hwnd();
        let iconic = unsafe { IsIconic(HWND(hwnd)).as_bool() };
        let (width, height) = (w.width().unwrap_or(0), w.height().unwrap_or(0));
        if !iconic && (width < 200 || height < 150) {
            continue;
        }
        let mut cloaked: u32 = 0;
        unsafe {
            let _ = DwmGetWindowAttribute(
                HWND(hwnd),
                DWMWA_CLOAKED,
                (&mut cloaked as *mut u32).cast(),
                std::mem::size_of::<u32>() as u32,
            );
        }
        if cloaked != 0 {
            continue;
        }
        if iconic {
            crate::logging::info!("[windows] a minimized one is listed");
        }
        out.push(WindowInfo {
            hwnd: hwnd as u64,
            title,
            process_name: w.process_name().unwrap_or_default(),
            iconic,
        });
    }
    crate::logging::info!("[windows] listed {} window(s)", out.len());
    Ok(out)
}

#[cfg(not(windows))]
pub fn list_windows() -> Result<Vec<WindowInfo>, String> {
    Err("window capture is only supported on Windows".into())
}

#[cfg(windows)]
pub fn window_of(pid: u32) -> Option<(u64, String)> {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
    };

    struct FindCtx {
        pid: u32,
        best: HWND,
        best_area: i64,
    }

    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut FindCtx);
        let mut wpid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut wpid as *mut u32));
        if wpid == ctx.pid && IsWindowVisible(hwnd).as_bool() {
            let mut r = RECT::default();
            if GetWindowRect(hwnd, &mut r).is_ok() {
                let area = (r.right - r.left) as i64 * (r.bottom - r.top) as i64;
                if area > ctx.best_area {
                    ctx.best_area = area;
                    ctx.best = hwnd;
                }
            }
        }
        BOOL(1)
    }

    let mut ctx = FindCtx {
        pid,
        best: HWND::default(),
        best_area: 0,
    };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut _ as isize));
        if ctx.best.0.is_null() {
            return None;
        }
        let mut buf = [0u16; 256];
        let n = GetWindowTextW(ctx.best, &mut buf);
        let title = String::from_utf16_lossy(&buf[..n as usize]);
        Some((ctx.best.0 as u64, title))
    }
}

#[cfg(not(windows))]
pub fn window_of(_: u32) -> Option<(u64, String)> {
    None
}

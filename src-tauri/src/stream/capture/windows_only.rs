use std::ffi::c_void;
use std::fmt::Write;
use std::time::Duration;

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsIconic};

use super::Backend;
use crate::logging::{info, warn};
use crate::stream::capture_pipe::Image;
use crate::stream::gamecapture::{self, GameSession};
use crate::stream::sources::{list_monitors, CaptureSource};
use crate::stream::wgc::{can_hide_border, Target, WgcSession};

const FIRST_IMAGE_LIMIT: Duration = Duration::from_millis(1500);
const FROZEN_AFTER: Duration = Duration::from_secs(2);
const EDGE_TOLERANCE: i32 = 2;

pub async fn open(source: &CaptureSource, fps: u32) -> Result<Backend, String> {
    match source {
        CaptureSource::Monitor { index } => open_monitor(*index, fps).await,
        CaptureSource::Window { hwnd, .. } if is_fullscreen(*hwnd) => {
            open_fullscreen(*hwnd, fps).await
        }
        CaptureSource::Window { hwnd, .. } => {
            let target = Target::Window { hwnd: *hwnd };
            let session = WgcSession::open(target, size_of(target)?, fps).await?;
            info!("[capture] windowed WGC");
            Ok(Backend::Wgc(session))
        }
    }
}

async fn open_monitor(index: u32, fps: u32) -> Result<Backend, String> {
    let opened = match hmonitor(index) {
        _ if !can_hide_border() => Err("Windows would draw a border on the screen".into()),
        Some(hmonitor) => {
            let target = Target::Monitor { hmonitor };
            match size_of(target) {
                Ok(size) => WgcSession::open(target, size, fps).await,
                Err(e) => Err(e),
            }
        }
        None => Err("monitor not found".into()),
    };
    match opened {
        Ok(session) => {
            info!("[capture] monitor {index} via WGC");
            Ok(Backend::Wgc(session))
        }
        Err(e) => {
            warn!("[capture] monitor {index} falls back to ddagrab: {e}");
            Ok(Backend::Ddagrab {
                monitor_index: index,
            })
        }
    }
}

async fn open_fullscreen(hwnd: u64, fps: u32) -> Result<Backend, String> {
    let target = Target::Window { hwnd };
    if let Ok(size) = size_of(target) {
        if let Ok(session) = WgcSession::open(target, size, fps).await {
            if session.image.has_come(FIRST_IMAGE_LIMIT).await {
                info!("[capture] fullscreen window via WGC");
                return Ok(Backend::Wgc(session));
            }
            info!("[capture] WGC stays black, game-capture is injected");
            session.close().await;
        }
    }
    let size = monitor_of(hwnd).map_or((1920, 1080), |rect| even(size(rect)));
    let session = GameSession::open(hwnd, size, fps).await;
    session
        .map(Backend::Game)
        .map_err(|e| format!("couldn't capture the game window: {e}"))
}

pub fn is_current(source: &CaptureSource, image: &Image, is_injected: bool) -> bool {
    let target = match source {
        CaptureSource::Window { hwnd, .. } => Target::Window { hwnd: *hwnd },
        CaptureSource::Monitor { index } => match hmonitor(*index) {
            Some(hmonitor) => Target::Monitor { hmonitor },
            None => return false,
        },
    };
    let size = match target {
        Target::Window { hwnd } if is_injected => {
            if !is_fullscreen(hwnd) || image.lock().came_at.is_none() {
                return false;
            }
            monitor_of(hwnd).map(|rect| even(size(rect)))
        }
        Target::Window { hwnd } if is_fullscreen(hwnd) && image.is_older_than(FROZEN_AFTER) => {
            return false
        }
        target => size_of(target).ok(),
    };
    size == Some((image.width, image.height))
}

fn even((width, height): (i32, i32)) -> (u32, u32) {
    let even = |v: i32| (v.max(2) as u32) & !1;
    (even(width), even(height))
}

fn size(rect: RECT) -> (i32, i32) {
    (rect.right - rect.left, rect.bottom - rect.top)
}

fn hmonitor(index: u32) -> Option<isize> {
    let monitors = list_monitors().ok()?;
    let name = monitors.into_iter().find(|m| m.index == index)?.device_name;
    let known = windows_capture::monitor::Monitor::enumerate().ok()?;
    let found = known
        .into_iter()
        .find(|m| m.device_name().is_ok_and(|n| n == name))?;
    Some(found.as_raw_hmonitor() as isize)
}

fn rect_of(hmonitor: HMONITOR) -> Option<RECT> {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let is_known = unsafe { GetMonitorInfoW(hmonitor, &mut info) }.as_bool();
    is_known.then_some(info.rcMonitor)
}

fn monitor_of(hwnd: u64) -> Option<RECT> {
    let window = HWND(hwnd as *mut c_void);
    rect_of(unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) })
}

fn is_minimized(hwnd: u64) -> bool {
    unsafe { IsIconic(HWND(hwnd as *mut c_void)) }.as_bool()
}

fn is_fullscreen(hwnd: u64) -> bool {
    if is_minimized(hwnd) {
        return true;
    }
    let mut window = RECT::default();
    if unsafe { GetWindowRect(HWND(hwnd as *mut c_void), &mut window) }.is_err() {
        return false;
    }
    let is_near = |a: i32, b: i32| (a - b).abs() <= EDGE_TOLERANCE;
    monitor_of(hwnd).is_some_and(|monitor| {
        is_near(window.left, monitor.left)
            && is_near(window.top, monitor.top)
            && is_near(window.right, monitor.right)
            && is_near(window.bottom, monitor.bottom)
    })
}

fn size_of(target: Target) -> Result<(u32, u32), String> {
    let rect = match target {
        Target::Monitor { hmonitor } => rect_of(HMONITOR(hmonitor as *mut c_void)),
        Target::Window { hwnd } if is_minimized(hwnd) => monitor_of(hwnd),
        Target::Window { .. } => None,
    };
    if let Some(rect) = rect {
        return Ok(even(size(rect)));
    }
    let Target::Window { hwnd } = target else {
        return Err("monitor size unavailable".into());
    };
    let window = windows_capture::window::Window::from_raw_hwnd(hwnd as *mut c_void);
    let width = window.width().map_err(|e| e.to_string())?;
    let height = window.height().map_err(|e| e.to_string())?;
    Ok(even((width, height)))
}

pub fn diagnostics(source: &CaptureSource) -> String {
    let mut text = String::new();
    for name in ["graphics-hook64.dll", "graphics-hook32.dll"] {
        let _ = match gamecapture::resolve_binary(name) {
            Ok(path) => writeln!(text, "game-capture binary {name}: {}", path.display()),
            Err(e) => writeln!(text, "game-capture binary {name}: MISSING ({e})"),
        };
    }
    let _ = match source {
        CaptureSource::Window { hwnd, .. } => {
            let size = size_of(Target::Window { hwnd: *hwnd });
            let process = gamecapture::describe(*hwnd);
            writeln!(text, "source: window {hwnd:#x}, {process}, size {size:?}")
        }
        CaptureSource::Monitor { index } => {
            let is_known = hmonitor(*index).is_some();
            writeln!(text, "source: monitor {index}, known to WGC: {is_known}")
        }
    };
    let _ = writeln!(text, "monitors: {:?}", list_monitors());
    text
}

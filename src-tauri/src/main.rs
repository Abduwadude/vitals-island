// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Mutex;

use nvml_wrapper::{enum_wrappers::device::TemperatureSensor, Nvml};
use serde::Serialize;
use sysinfo::{Components, Disk, Disks, System};
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    LogicalPosition, LogicalSize, Manager, State, WebviewWindow,
};

const COMPACT: (f64, f64) = (300.0, 38.0);
const EXPANDED: (f64, f64) = (480.0, 196.0);
const TOP_MARGIN: f64 = 8.0;

struct Probe {
    sys: System,
    disks: Option<Disks>,     // None if the OS refuses the probe
    comps: Option<Components>,
    nvml: Option<Nvml>, // None when no NVIDIA driver is installed
}

#[derive(Serialize)]
struct Gpu {
    util: u32,
    vram_used: u64,
    vram_total: u64,
    temp: Option<u32>,
}

#[derive(Serialize)]
struct Stats {
    disk_used: u64,
    disk_total: u64,
    ram_used: u64,
    ram_total: u64,
    cpu_temp: Option<f32>,
    gpu: Option<Gpu>,
}

/// The system disk: "/" on Linux/macOS, the SystemDrive on Windows, else the largest.
fn main_disk(disks: &Disks) -> Option<&Disk> {
    let sys_drive = std::env::var("SystemDrive").unwrap_or_default(); // e.g. "C:"
    disks
        .iter()
        .find(|d| {
            let m = d.mount_point().to_string_lossy();
            m == "/" || (!sys_drive.is_empty() && m.starts_with(&sys_drive))
        })
        .or_else(|| disks.iter().max_by_key(|d| d.total_space()))
}

/// Hottest CPU sensor; falls back to the hottest sensor of any kind.
fn cpu_temp(comps: &Components) -> Option<f32> {
    let hottest = |cpu_only: bool| {
        comps
            .iter()
            .filter(|c| {
                let l = c.label().to_lowercase();
                !cpu_only || ["cpu", "package", "tctl", "tdie", "core"].iter().any(|k| l.contains(k))
            })
            .filter_map(|c| c.temperature())
            .filter(|t| t.is_finite() && *t > 0.0)
            .reduce(f32::max)
    };
    hottest(true).or_else(|| hottest(false))
}

fn nvidia_gpu(nvml: &Nvml) -> Option<Gpu> {
    let dev = nvml.device_by_index(0).ok()?;
    let mem = dev.memory_info().ok()?;
    Some(Gpu {
        util: dev.utilization_rates().ok()?.gpu,
        vram_used: mem.used,
        vram_total: mem.total,
        temp: dev.temperature(TemperatureSensor::Gpu).ok(),
    })
}

// shortcut: AMD only on Linux (amdgpu sysfs); Intel iGPUs, AMD on Windows and Apple GPUs show "n/a" until a per-platform source is added.
#[cfg(target_os = "linux")]
fn amd_gpu() -> Option<Gpu> {
    let read = |p: &std::path::Path| std::fs::read_to_string(p).ok()?.trim().parse::<u64>().ok();
    for entry in std::fs::read_dir("/sys/class/drm").ok()?.flatten() {
        let dev = entry.path().join("device");
        if let Some(util) = read(&dev.join("gpu_busy_percent")) {
            let temp = std::fs::read_dir(dev.join("hwmon"))
                .ok()
                .and_then(|mut it| it.next())
                .and_then(|h| read(&h.ok()?.path().join("temp1_input")))
                .map(|milli| (milli / 1000) as u32);
            return Some(Gpu {
                util: util as u32,
                vram_used: read(&dev.join("mem_info_vram_used")).unwrap_or(0),
                vram_total: read(&dev.join("mem_info_vram_total")).unwrap_or(0),
                temp,
            });
        }
    }
    None
}

#[cfg(not(target_os = "linux"))]
fn amd_gpu() -> Option<Gpu> {
    None
}

#[tauri::command]
fn stats(probe: State<Mutex<Probe>>) -> Stats {
    let mut p = probe.lock().unwrap_or_else(|e| e.into_inner());
    p.sys.refresh_memory();
    if let Some(d) = p.disks.as_mut() {
        d.refresh(true);
    }
    if let Some(c) = p.comps.as_mut() {
        c.refresh(true);
    }

    let (disk_used, disk_total) = p.disks.as_ref().and_then(main_disk)
        .map(|d| (d.total_space() - d.available_space(), d.total_space()))
        .unwrap_or((0, 0));

    Stats {
        disk_used,
        disk_total,
        ram_used: p.sys.used_memory(),
        ram_total: p.sys.total_memory(),
        cpu_temp: p.comps.as_ref().and_then(cpu_temp),
        gpu: p.nvml.as_ref().and_then(nvidia_gpu).or_else(amd_gpu),
    }
}

/// Size the window to the pill and pin it to the top centre of its monitor.
fn place(win: &WebviewWindow, (w, h): (f64, f64)) -> tauri::Result<()> {
    win.set_size(LogicalSize::new(w, h))?;
    if let Some(m) = win.current_monitor()?.or(win.primary_monitor()?) {
        let s = m.scale_factor();
        let (mx, my) = (m.position().x as f64 / s, m.position().y as f64 / s);
        let mw = m.size().width as f64 / s;
        win.set_position(LogicalPosition::new(mx + (mw - w) / 2.0, my + TOP_MARGIN))?;
    }
    Ok(())
}

#[tauri::command]
fn set_expanded(window: WebviewWindow, expanded: bool) -> Result<(), String> {
    place(&window, if expanded { EXPANDED } else { COMPACT }).map_err(|e| e.to_string())
}

fn main() {
    // Wayland forbids apps from positioning their own windows or keeping them on top; XWayland allows both.
    // shortcut: forced X11 on Linux; switch to gtk-layer-shell if XWayland is ever unavailable.
    #[cfg(target_os = "linux")]
    if std::env::var_os("GDK_BACKEND").is_none() {
        // SAFETY: runs first in main, before any other thread exists.
        unsafe { std::env::set_var("GDK_BACKEND", "x11") };
    }

    tauri::Builder::default()
        .manage(Mutex::new(Probe {
            sys: System::new().expect("cannot read system memory on this OS"),
            disks: Disks::new_with_refreshed_list().ok(),
            comps: Components::new_with_refreshed_list().ok(),
            nvml: Nvml::init().ok(),
        }))
        .invoke_handler(tauri::generate_handler![stats, set_expanded])
        .setup(|app| {
            // No title bar or taskbar entry, so the tray icon is the way to quit.
            let quit = MenuItem::with_id(app, "quit", "Quit Vitals Island", true, None::<&str>)?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().cloned().expect("bundle icon"))
                .tooltip("Vitals Island")
                .menu(&Menu::with_items(app, &[&quit])?)
                .on_menu_event(|app, e| {
                    if e.id() == "quit" {
                        app.exit(0)
                    }
                })
                .build(app)?;

            let win = app.get_webview_window("main").expect("main window");
            place(&win, COMPACT)?;
            win.show()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Vitals Island");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probes_return_sane_values() {
        let disks = Disks::new_with_refreshed_list().unwrap();
        if let Some(d) = main_disk(&disks) {
            assert!(d.available_space() <= d.total_space());
        }
        let mut sys = System::new().unwrap();
        sys.refresh_memory();
        assert!(sys.used_memory() <= sys.total_memory() && sys.total_memory() > 0);
        if let Some(t) = cpu_temp(&Components::new_with_refreshed_list().unwrap()) {
            assert!((1.0..150.0).contains(&t), "cpu temp {t}");
        }
    }
}

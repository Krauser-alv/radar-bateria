pub fn reduces_transparency() -> bool {
    use windows::UI::ViewManagement::UISettings;
    use windows_sys::Win32::UI::{
        Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        WindowsAndMessaging::{SystemParametersInfoW, SPI_GETHIGHCONTRAST},
    };
    let mut contrast = HIGHCONTRASTW {
        cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    let high_contrast = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            (&mut contrast as *mut HIGHCONTRASTW).cast(),
            0,
        )
    } != 0
        && contrast.dwFlags & HCF_HIGHCONTRASTON != 0;
    high_contrast
        || UISettings::new()
            .and_then(|settings| settings.AdvancedEffectsEnabled())
            .is_ok_and(|enabled| !enabled)
}

use crate::geometry::{Rect, Screen};
use std::{
    ffi::OsString,
    mem::size_of,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use tauri::{AppHandle, Manager, WebviewWindow};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, LRESULT, POINT,
        WAIT_OBJECT_0, WPARAM,
    },
    Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND},
    Graphics::Gdi::{
        EnumDisplayDevicesW, GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, DISPLAY_DEVICEW,
        MONITORINFO, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
    },
    Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH},
    System::{
        Registry::{
            RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegSetValueExW, HKEY_CURRENT_USER,
            KEY_SET_VALUE, REG_SZ,
        },
        Threading::{
            CreateEventW, CreateMutexW, GetCurrentProcessId, SetEvent, WaitForSingleObject,
            INFINITE,
        },
    },
    UI::{
        Controls::Dialogs::{
            CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER,
            OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST,
            OPENFILENAMEW,
        },
        Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass, ShellExecuteW},
        WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GetDesktopWindow, GetForegroundWindow, GetShellWindow,
            GetWindowRect, GetWindowThreadProcessId, WM_DISPLAYCHANGE, WM_HOTKEY, WM_NCDESTROY,
            WM_POWERBROADCAST, WM_SETTINGCHANGE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        },
    },
};

const HOTKEY: i32 = 1;
const ESCAPE: i32 = 2;
const HOST_TITLE: &str = "dev.krauser.volt · Bandeja";

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn from_wide(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|n| *n == 0).unwrap_or(s.len())])
}
pub fn hwnd(w: &WebviewWindow) -> Option<HWND> {
    w.hwnd().ok().map(|h| h.0.cast())
}

fn choose_file(
    window: &WebviewWindow,
    title: &str,
    filter: &str,
    extension: &str,
    filename: &str,
    restore: bool,
) -> Result<Option<PathBuf>, String> {
    let title = wide(title);
    let filter = wide(filter);
    let extension = wide(extension);
    let filename = wide(filename);
    let mut buffer = vec![0u16; 32768];
    buffer[..filename.len()].copy_from_slice(&filename);
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd(window).unwrap_or(null_mut()),
        lpstrFilter: filter.as_ptr(),
        nFilterIndex: 1,
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: buffer.len() as u32,
        lpstrTitle: title.as_ptr(),
        lpstrDefExt: extension.as_ptr(),
        Flags: OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | if restore {
                OFN_FILEMUSTEXIST
            } else {
                OFN_OVERWRITEPROMPT
            },
        ..Default::default()
    };
    let selected = unsafe {
        if restore {
            GetOpenFileNameW(&mut dialog)
        } else {
            GetSaveFileNameW(&mut dialog)
        }
    };
    if selected == 0 {
        let error = unsafe { CommDlgExtendedError() };
        return if error == 0 {
            Ok(None)
        } else {
            Err(format!(
                "{} ({error}).",
                crate::i18n::text(
                    "No se pudo abrir el diálogo de archivos",
                    "Could not open the file dialog"
                )
            ))
        };
    }
    let length = buffer
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(buffer.len());
    Ok(Some(PathBuf::from(OsString::from_wide(&buffer[..length]))))
}

pub fn choose_history_backup(
    window: &WebviewWindow,
    restore: bool,
) -> Result<Option<PathBuf>, String> {
    choose_file(
        window,
        crate::i18n::tr(if restore {
            "history.restore"
        } else {
            "history.backup"
        }),
        "SQLite (*.sqlite3)\0*.sqlite3\0",
        "sqlite3",
        if restore { "" } else { "Radar-history.sqlite3" },
        restore,
    )
}

pub fn choose_history_csv(window: &WebviewWindow) -> Result<Option<PathBuf>, String> {
    choose_file(
        window,
        crate::i18n::tr("native.export_history"),
        "CSV (*.csv)\0*.csv\0",
        "csv",
        "Radar-de-Bateria-historial.csv",
        false,
    )
}

pub fn round_panel_corners(window: &WebviewWindow) {
    let Some(window) = hwnd(window) else {
        return;
    };
    let preference = DWMWCP_ROUND;
    unsafe {
        DwmSetWindowAttribute(
            window,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&preference as *const i32).cast(),
            size_of::<i32>() as u32,
        );
    }
}

pub struct Instance {
    guard: HANDLE,
    pub signal: isize,
}
impl Drop for Instance {
    fn drop(&mut self) {
        if !self.guard.is_null() {
            unsafe { CloseHandle(self.guard) };
        }
    }
}

pub fn instance(redesign_review: bool) -> Option<Instance> {
    unsafe {
        let namespace = if redesign_review {
            "Local\\dev.krauser.volt.redesign"
        } else if tauri::is_dev() {
            "Local\\dev.krauser.volt.test"
        } else {
            "Local\\dev.krauser.volt"
        };
        let guard = CreateMutexW(null(), 0, wide(&format!("{namespace}.primary")).as_ptr());
        let exists = !guard.is_null() && GetLastError() == ERROR_ALREADY_EXISTS;
        let signal = CreateEventW(
            null(),
            0,
            0,
            wide(&format!("{namespace}.activate")).as_ptr(),
        );
        if exists {
            if !signal.is_null() {
                SetEvent(signal);
                CloseHandle(signal);
            }
            CloseHandle(guard);
            None
        } else {
            Some(Instance {
                guard,
                signal: signal as isize,
            })
        }
    }
}

pub fn watch_activation(signal: isize, app: AppHandle) {
    if signal == 0 {
        return;
    }
    std::thread::spawn(move || {
        // The process owns the event until exit.
        while unsafe { WaitForSingleObject(signal as HANDLE, INFINITE) } == WAIT_OBJECT_0 {
            let handle = app.clone();
            if app
                .run_on_main_thread(move || crate::show_panel(&handle))
                .is_err()
            {
                break;
            }
        }
    });
}

pub struct Host(isize);

impl Host {
    pub fn new(app: AppHandle) -> Result<Self, std::io::Error> {
        let h = unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                wide("Static").as_ptr(),
                wide(HOST_TITLE).as_ptr(),
                0,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            )
        };
        if h.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        if !hook(h, app) {
            let error = std::io::Error::last_os_error();
            unsafe {
                DestroyWindow(h);
            }
            return Err(error);
        }
        Ok(Self(h as isize))
    }

    fn handle(&self) -> HWND {
        self.0 as HWND
    }

    pub fn close(&self) {
        unsafe {
            DestroyWindow(self.handle());
        }
    }
}

fn hook(h: HWND, app: AppHandle) -> bool {
    let context = Box::into_raw(Box::new(app));
    if unsafe { SetWindowSubclass(h, Some(events), 1, context as usize) } == 0 {
        unsafe {
            drop(Box::from_raw(context));
        }
        return false;
    }
    true
}
unsafe extern "system" fn events(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    data: usize,
) -> LRESULT {
    let app = &*(data as *const AppHandle);
    if msg == WM_NCDESTROY {
        UnregisterHotKey(h, HOTKEY);
        UnregisterHotKey(h, ESCAPE);
        RemoveWindowSubclass(h, Some(events), 1);
        drop(Box::from_raw(data as *mut AppHandle));
    } else if msg == WM_HOTKEY {
        if w == HOTKEY as usize {
            crate::toggle(app);
        }
        if w == ESCAPE as usize {
            crate::stop_edit(app);
        }
        return 0;
    } else if msg == WM_POWERBROADCAST && matches!(w, 7 | 18) {
        crate::resume(app);
    } else if msg == WM_POWERBROADCAST && w == 10 {
        crate::refresh_internal_power(app);
    } else if matches!(msg, WM_DISPLAYCHANGE | WM_SETTINGCHANGE) {
        crate::screen_change(app);
    }
    DefSubclassProc(h, msg, w, l)
}
pub fn hotkey(host: &Host, old: &str, new: &str) -> Result<(), String> {
    let h = host.handle();
    unsafe {
        UnregisterHotKey(h, HOTKEY);
    }
    if new.is_empty() {
        return Ok(());
    }
    if let Some((mods, key)) = crate::domain::shortcut(new) {
        if unsafe { RegisterHotKey(h, HOTKEY, mods, key) } != 0 {
            return Ok(());
        }
    }
    if let Some((mods, key)) = crate::domain::shortcut(old) {
        unsafe { RegisterHotKey(h, HOTKEY, mods, key) };
    }
    Err(crate::i18n::tr("native.hotkey_conflict").into())
}
pub fn escape(host: &Host, enabled: bool) {
    let h = host.handle();
    unsafe {
        UnregisterHotKey(h, ESCAPE);
        if enabled {
            RegisterHotKey(h, ESCAPE, 0x4000, 0x1b);
        }
    }
}

pub fn screens(app: &AppHandle) -> Vec<Screen> {
    let primary = app.primary_monitor().ok().flatten().map(|m| *m.position());
    app.available_monitors()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|m| {
            let p = *m.position();
            let area = m.work_area();
            if area.size.width == 0 || area.size.height == 0 {
                return None;
            }
            let (id, name) = monitor_identity(p.x, p.y).unwrap_or_else(|| {
                let name = m.name().cloned().unwrap_or_else(|| "Pantalla".into());
                (format!("{name}:{}:{}", p.x, p.y), name)
            });
            Some(Screen {
                id,
                name,
                work: Rect {
                    x: area.position.x,
                    y: area.position.y,
                    w: area.size.width,
                    h: area.size.height,
                },
                bounds: Rect {
                    x: p.x,
                    y: p.y,
                    w: m.size().width,
                    h: m.size().height,
                },
                scale: m.scale_factor(),
                primary: primary == Some(p),
            })
        })
        .collect()
}
fn monitor_identity(x: i32, y: i32) -> Option<(String, String)> {
    unsafe {
        let mut info = MONITORINFOEXW {
            monitorInfo: MONITORINFO {
                cbSize: size_of::<MONITORINFOEXW>() as u32,
                ..Default::default()
            },
            ..Default::default()
        };
        let monitor = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        if monitor.is_null() || GetMonitorInfoW(monitor, &mut info.monitorInfo) == 0 {
            return None;
        }
        let mut device = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        let name = from_wide(&info.szDevice);
        if EnumDisplayDevicesW(info.szDevice.as_ptr(), 0, &mut device, 1) == 0 {
            return Some((name.clone(), name));
        }
        let id = from_wide(&device.DeviceID);
        let description = from_wide(&device.DeviceString);
        Some((
            if id.is_empty() { name.clone() } else { id },
            format!("{} · {}", description, name.replace("\\\\.\\", "")),
        ))
    }
}

pub fn open_bluetooth(window: &WebviewWindow) -> Result<(), String> {
    let result = unsafe {
        ShellExecuteW(
            hwnd(window).unwrap_or(null_mut()),
            wide("open").as_ptr(),
            wide("ms-settings:bluetooth").as_ptr(),
            null(),
            null(),
            windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        )
    };
    if result as isize > 32 {
        Ok(())
    } else {
        Err(crate::i18n::tr("native.bluetooth_windows").into())
    }
}

pub fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if unsafe {
        MoveFileExW(
            wide(&from.to_string_lossy()).as_ptr(),
            wide(&to.to_string_lossy()).as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    } != 0
    {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}
pub fn fullscreen() -> bool {
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null() || window == GetShellWindow() || window == GetDesktopWindow() {
            return false;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(window, &mut pid);
        if pid == GetCurrentProcessId() {
            return false;
        }
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut rect = windows_sys::Win32::Foundation::RECT::default();
        if monitor.is_null()
            || GetMonitorInfoW(monitor, &mut info) == 0
            || GetWindowRect(window, &mut rect) == 0
        {
            return false;
        }
        let screen = info.rcMonitor;
        [
            (rect.left, screen.left),
            (rect.top, screen.top),
            (rect.right, screen.right),
            (rect.bottom, screen.bottom),
        ]
        .iter()
        .all(|(edge, expected)| edge.abs_diff(*expected) <= 2)
    }
}

pub fn startup(enabled: bool, minimized: bool) -> Result<(), String> {
    let portable = if std::env::args().any(|argument| argument == "--portable") {
        " --portable"
    } else {
        ""
    };
    let command = format!(
        "\"{}\"{}{portable}",
        std::env::current_exe()
            .map_err(|e| e.to_string())?
            .display(),
        if minimized { " --tray" } else { "" },
    );
    let value = wide(&command);
    let name = wide("Volt");
    let mut key = null_mut();
    let path = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let code = unsafe {
        let code = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            0,
            null(),
            0,
            KEY_SET_VALUE,
            null(),
            &mut key,
            null_mut(),
        );
        if code != 0 {
            code
        } else {
            let result = if enabled {
                RegSetValueExW(
                    key,
                    name.as_ptr(),
                    0,
                    REG_SZ,
                    value.as_ptr().cast(),
                    (value.len() * 2) as u32,
                )
            } else {
                let code = RegDeleteValueW(key, name.as_ptr());
                if code == 2 {
                    0
                } else {
                    code
                }
            };
            RegCloseKey(key);
            result
        }
    };
    if code == 0 {
        Ok(())
    } else {
        Err(format!(
            "Windows rechazó el cambio de inicio automático ({code})."
        ))
    }
}

pub fn mouse_down() -> bool {
    unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(1) < 0 }
}
pub fn confirm_restore_retention(window: &WebviewWindow, text: &str) -> Result<bool, String> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MessageBoxW, IDOK, MB_DEFBUTTON2, MB_ICONWARNING, MB_OKCANCEL,
    };
    let parent = hwnd(window).ok_or(crate::i18n::tr("native.panel_config"))?;
    let result = unsafe {
        MessageBoxW(
            parent,
            wide(text).as_ptr(),
            wide(crate::i18n::tr("data.restore_retention_title")).as_ptr(),
            MB_OKCANCEL | MB_ICONWARNING | MB_DEFBUTTON2,
        )
    };
    Ok(result == IDOK)
}

pub fn startup_error(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(text).as_ptr(),
            wide(crate::APP_NAME).as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

pub fn open_releases_from_app(app: &AppHandle) -> Result<(), String> {
    let window = app.get_webview_window("main");
    let url = app.state::<crate::updates::Updates>().link();
    open_link(window.as_ref(), &url)
}
pub fn open_releases(window: &WebviewWindow) -> Result<(), String> {
    open_releases_from_app(window.app_handle())
}
pub fn open_link(window: Option<&WebviewWindow>, url: &str) -> Result<(), String> {
    let owner = window.and_then(hwnd).unwrap_or(null_mut());
    let result = unsafe {
        ShellExecuteW(
            owner,
            wide("open").as_ptr(),
            wide(url).as_ptr(),
            null(),
            null(),
            1,
        )
    };
    if result as usize <= 32 {
        Err(crate::i18n::tr("updates.open_failed").into())
    } else {
        Ok(())
    }
}

pub fn open_data_folder(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    let target: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            target.as_ptr(),
            null(),
            null(),
            1,
        )
    };
    if result as usize <= 32 {
        Err(crate::i18n::tr("data.folder_error").into())
    } else {
        Ok(())
    }
}

pub fn notify_update(version: &str) -> bool {
    use windows::{
        core::HSTRING,
        Data::Xml::Dom::XmlDocument,
        UI::Notifications::{ToastNotification, ToastNotificationManager},
    };
    let xml = XmlDocument::new().and_then(|doc|{
        let markup=format!("<toast><visual><binding template=\"ToastGeneric\"><text>Radar de Batería</text><text>{}</text></binding></visual></toast>",
            crate::i18n::tr("updates.available").replace("{version}",version));
        doc.LoadXml(&HSTRING::from(markup))?;
        Ok(doc)
    });
    xml.and_then(|doc| {
        let toast = ToastNotification::CreateToastNotification(&doc)?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from("dev.krauser.volt"))?
            .Show(&toast)
    })
    .is_ok()
}

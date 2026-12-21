use crate::{show_panel, Shared};
use serde::Deserialize;
use std::{sync::Mutex, time::Duration};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow, Window, WindowEvent};

#[derive(Clone, Copy)]
pub enum Departure {
    Close,
    Quit,
}

#[derive(Default)]
struct PanelState {
    listening: bool,
    pending: Option<Departure>,
}

#[derive(Default)]
pub struct Lifecycle(Mutex<PanelState>);

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Listening,
    Saved,
    Rejected,
}

pub fn window_event(window: &Window, event: &WindowEvent) {
    if window.label() != "main" {
        return;
    }
    match event {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            request(window.app_handle(), Departure::Close);
        }
        WindowEvent::Destroyed => {
            *window.state::<Lifecycle>().0.lock().unwrap() = PanelState::default();
        }
        _ => {}
    }
}

pub fn request(app: &AppHandle, departure: Departure) {
    let lifecycle = app.state::<Lifecycle>();
    {
        let mut state = lifecycle.0.lock().unwrap();
        if state.listening && app.get_webview_window("main").is_some() {
            if state.pending.is_some() {
                if matches!(departure, Departure::Quit) {
                    state.pending = Some(departure);
                }
                return;
            }
            state.pending = Some(departure);
            drop(state);
            if app.emit_to("main", "volt-exit-request", ()).is_err() {
                lifecycle.0.lock().unwrap().pending = None;
                show_panel(app);
            }
            return;
        }
    }
    finish(app, departure);
}

#[tauri::command]
pub fn panel_lifecycle(window: WebviewWindow, event: Event) -> Result<(), String> {
    let app = window.app_handle();
    let lifecycle = app.state::<Lifecycle>();
    let mut state = lifecycle.0.lock().unwrap();
    if matches!(event, Event::Listening) {
        state.listening = true;
        return Ok(());
    }
    let departure = state
        .pending
        .take()
        .ok_or(crate::i18n::tr("native.close_pending"))?;
    drop(state);
    let handle = app.clone();
    app.run_on_main_thread(move || match event {
        Event::Saved => finish(&handle, departure),
        Event::Rejected => show_panel(&handle),
        Event::Listening => {}
    })
    .map_err(|error| error.to_string())
}

fn finish(app: &AppHandle, departure: Departure) {
    let tray_close = app
        .state::<Shared>()
        .model
        .lock()
        .unwrap()
        .settings
        .tray_close;
    if matches!(departure, Departure::Quit) || !tray_close {
        app.exit(0);
    } else if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            let _ = app.run_on_main_thread(move || {
                let close_pending = window
                    .state::<Lifecycle>()
                    .0
                    .lock()
                    .unwrap()
                    .pending
                    .is_some();
                if !close_pending && matches!(window.is_visible(), Ok(false)) {
                    let _ = window.destroy();
                }
            });
        });
    }
}

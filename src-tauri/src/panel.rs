use crate::{show_panel, Shared};
use serde::Deserialize;
use std::{sync::Mutex, time::Duration};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow, Window, WindowEvent};

const TRAY_DESTROY_DELAY: Duration = Duration::from_millis(300);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Departure {
    Close,
    Quit,
}

#[derive(Default, Debug, PartialEq, Eq)]
struct PanelState {
    listening: bool,
    pending: Option<Departure>,
    #[cfg(windows)]
    view_hidden: bool,
}

#[derive(Default)]
pub struct Lifecycle(Mutex<PanelState>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Listening,
    Saved,
    Rejected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RequestAction {
    Emit,
    Wait,
    Finish(Departure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EmitFailure {
    Retry(Departure),
    ShowPanel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LifecycleAction {
    Listening,
    Finish(Departure),
    ShowPanel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FinishAction {
    Exit,
    HideToTray,
}

impl PanelState {
    fn request(&mut self, window_exists: bool, departure: Departure) -> RequestAction {
        if self.listening && window_exists {
            if self.pending.is_some() {
                if matches!(departure, Departure::Quit) {
                    self.pending = Some(departure);
                }
                return RequestAction::Wait;
            }
            self.pending = Some(departure);
            return RequestAction::Emit;
        }
        RequestAction::Finish(departure)
    }

    fn emit_failed(&mut self, attempted: Departure) -> EmitFailure {
        if attempted == Departure::Close && matches!(self.pending, Some(Departure::Quit)) {
            return EmitFailure::Retry(Departure::Quit);
        }
        self.pending = None;
        EmitFailure::ShowPanel
    }

    fn lifecycle(&mut self, event: Event) -> Result<LifecycleAction, ()> {
        if matches!(event, Event::Listening) {
            self.listening = true;
            return Ok(LifecycleAction::Listening);
        }
        let departure = self.pending.take().ok_or(())?;
        match event {
            Event::Saved => Ok(LifecycleAction::Finish(departure)),
            Event::Rejected => Ok(LifecycleAction::ShowPanel),
            Event::Listening => unreachable!(),
        }
    }

    fn destroyed(&mut self) {
        *self = Self::default();
    }
}

fn finish_action(departure: Departure, tray_close: bool) -> FinishAction {
    if matches!(departure, Departure::Quit) || !tray_close {
        FinishAction::Exit
    } else {
        FinishAction::HideToTray
    }
}

fn destroy_after_tray_timeout(pending: Option<Departure>, visible: Option<bool>) -> bool {
    pending.is_none() && visible == Some(false)
}

pub fn window_event(window: &Window, event: &WindowEvent) {
    if window.label() != "main" {
        return;
    }
    match event {
        #[cfg(windows)]
        WindowEvent::Resized(_) | WindowEvent::Focused(_) => {
            // Tauri may report the last WebView size even though Windows minimized the HWND.
            let Ok(minimized) = window.is_minimized() else {
                return;
            };
            let lifecycle = window.state::<Lifecycle>();
            let mut state = lifecycle.0.lock().unwrap();
            if state.view_hidden == minimized {
                return;
            }
            state.view_hidden = minimized;
            drop(state);
            // Keep the taskbar window and the Vue session, hide only its WebView2 controller.
            for view in window.webviews() {
                let result = if minimized { view.hide() } else { view.show() };
                if result.is_err() {
                    lifecycle.0.lock().unwrap().view_hidden = !minimized;
                }
            }
        }
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            request(window.app_handle(), Departure::Close);
        }
        WindowEvent::Destroyed => {
            window.state::<Lifecycle>().0.lock().unwrap().destroyed();
        }
        _ => {}
    }
}

pub fn request(app: &AppHandle, departure: Departure) {
    let lifecycle = app.state::<Lifecycle>();
    let action = {
        let mut state = lifecycle.0.lock().unwrap();
        state.request(app.get_webview_window("main").is_some(), departure)
    };
    match action {
        RequestAction::Finish(departure) => finish(app, departure),
        RequestAction::Wait => {}
        RequestAction::Emit => {
            let mut attempt = departure;
            loop {
                if app.emit_to("main", "volt-exit-request", ()).is_ok() {
                    return;
                }
                let failure = lifecycle.0.lock().unwrap().emit_failed(attempt);
                match failure {
                    EmitFailure::Retry(next) => attempt = next,
                    EmitFailure::ShowPanel => {
                        show_panel(app);
                        return;
                    }
                }
            }
        }
    }
}

#[tauri::command]
pub fn panel_lifecycle(window: WebviewWindow, event: Event) -> Result<(), String> {
    let app = window.app_handle();
    let lifecycle = app.state::<Lifecycle>();
    let action = {
        let mut state = lifecycle.0.lock().unwrap();
        state
            .lifecycle(event)
            .map_err(|()| crate::i18n::tr("native.close_pending").to_owned())?
    };
    let handle = app.clone();
    match action {
        LifecycleAction::Listening => Ok(()),
        LifecycleAction::Finish(departure) => app
            .run_on_main_thread(move || finish(&handle, departure))
            .map_err(|error| error.to_string()),
        LifecycleAction::ShowPanel => app
            .run_on_main_thread(move || show_panel(&handle))
            .map_err(|error| error.to_string()),
    }
}

fn finish(app: &AppHandle, departure: Departure) {
    let tray_close = app
        .state::<Shared>()
        .model
        .lock()
        .unwrap()
        .settings
        .tray_close;
    match finish_action(departure, tray_close) {
        FinishAction::Exit => app.exit(0),
        FinishAction::HideToTray => {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.hide();
                let app = app.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(TRAY_DESTROY_DELAY);
                    let _ = app.run_on_main_thread(move || {
                        let pending = window.state::<Lifecycle>().0.lock().unwrap().pending;
                        if destroy_after_tray_timeout(pending, window.is_visible().ok()) {
                            let _ = window.destroy();
                        }
                    });
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn active_state() -> PanelState {
        let mut state = PanelState::default();
        assert_eq!(
            state.lifecycle(Event::Listening),
            Ok(LifecycleAction::Listening)
        );
        assert!(state.listening);
        state
    }

    #[test]
    fn request_lifecycle_saved_closes_once_and_ignores_double_close() {
        let mut state = active_state();
        assert_eq!(state.request(true, Departure::Close), RequestAction::Emit);
        assert_eq!(state.pending, Some(Departure::Close));

        assert_eq!(state.request(true, Departure::Close), RequestAction::Wait);
        assert_eq!(state.pending, Some(Departure::Close));

        assert_eq!(
            state.lifecycle(Event::Saved),
            Ok(LifecycleAction::Finish(Departure::Close))
        );
        assert_eq!(state.pending, None);
        assert_eq!(
            finish_action(Departure::Close, true),
            FinishAction::HideToTray
        );
        assert_eq!(finish_action(Departure::Close, false), FinishAction::Exit);
    }

    #[test]
    fn quit_keeps_priority_when_requested_before_or_during_pending_close() {
        let mut state = active_state();
        assert_eq!(state.request(true, Departure::Close), RequestAction::Emit);
        assert_eq!(state.request(true, Departure::Quit), RequestAction::Wait);
        assert_eq!(state.pending, Some(Departure::Quit));
        assert_eq!(
            state.lifecycle(Event::Saved),
            Ok(LifecycleAction::Finish(Departure::Quit))
        );
        assert_eq!(state.pending, None);
        assert_eq!(finish_action(Departure::Quit, true), FinishAction::Exit);

        let mut state = active_state();
        assert_eq!(state.request(true, Departure::Quit), RequestAction::Emit);
        assert_eq!(state.request(true, Departure::Close), RequestAction::Wait);
        assert_eq!(state.pending, Some(Departure::Quit));
        assert_eq!(
            state.lifecycle(Event::Saved),
            Ok(LifecycleAction::Finish(Departure::Quit))
        );
        assert_eq!(finish_action(Departure::Quit, false), FinishAction::Exit);
    }

    #[test]
    fn rejected_save_returns_to_panel_and_allows_a_new_attempt() {
        let mut state = active_state();
        assert_eq!(state.request(true, Departure::Close), RequestAction::Emit);
        assert_eq!(
            state.lifecycle(Event::Rejected),
            Ok(LifecycleAction::ShowPanel)
        );
        assert_eq!(state.pending, None);

        assert_eq!(state.lifecycle(Event::Saved), Err(()));
        assert_eq!(state.lifecycle(Event::Rejected), Err(()));

        assert_eq!(state.request(true, Departure::Quit), RequestAction::Emit);
        assert_eq!(state.pending, Some(Departure::Quit));
        assert_eq!(state.request(true, Departure::Close), RequestAction::Wait);
        assert_eq!(state.pending, Some(Departure::Quit));
        assert_eq!(
            state.lifecycle(Event::Rejected),
            Ok(LifecycleAction::ShowPanel)
        );
        assert_eq!(state.pending, None);

        assert_eq!(state.request(true, Departure::Close), RequestAction::Emit);
        assert_eq!(state.pending, Some(Departure::Close));
        assert_eq!(
            state.lifecycle(Event::Saved),
            Ok(LifecycleAction::Finish(Departure::Close))
        );
    }

    #[test]
    fn emit_failure_clears_pending_but_retries_a_concurrent_quit_upgrade() {
        let mut state = active_state();
        assert_eq!(state.request(true, Departure::Close), RequestAction::Emit);
        assert_eq!(state.emit_failed(Departure::Close), EmitFailure::ShowPanel);
        assert_eq!(state.pending, None);
        assert_eq!(state.lifecycle(Event::Saved), Err(()));
        assert_eq!(state.request(true, Departure::Close), RequestAction::Emit);

        let mut state = active_state();
        assert_eq!(state.request(true, Departure::Close), RequestAction::Emit);
        assert_eq!(state.request(true, Departure::Quit), RequestAction::Wait);
        assert_eq!(
            state.emit_failed(Departure::Close),
            EmitFailure::Retry(Departure::Quit)
        );
        assert_eq!(state.pending, Some(Departure::Quit));
        assert_eq!(
            state.lifecycle(Event::Saved),
            Ok(LifecycleAction::Finish(Departure::Quit))
        );

        let mut state = active_state();
        assert_eq!(state.request(true, Departure::Close), RequestAction::Emit);
        assert_eq!(state.request(true, Departure::Quit), RequestAction::Wait);
        assert_eq!(
            state.emit_failed(Departure::Close),
            EmitFailure::Retry(Departure::Quit)
        );
        assert_eq!(state.emit_failed(Departure::Quit), EmitFailure::ShowPanel);
        assert_eq!(state.pending, None);
    }

    #[test]
    fn destroyed_resets_memory_and_tray_quit_without_panel_exits_directly() {
        let mut state = active_state();
        assert_eq!(state.request(true, Departure::Close), RequestAction::Emit);
        assert!(state.pending.is_some());

        state.destroyed();
        assert_eq!(state, PanelState::default());
        assert_eq!(state.lifecycle(Event::Saved), Err(()));
        assert_eq!(
            state.request(true, Departure::Close),
            RequestAction::Finish(Departure::Close)
        );
        assert_eq!(state.pending, None);

        let mut state = PanelState::default();
        assert_eq!(
            state.request(false, Departure::Quit),
            RequestAction::Finish(Departure::Quit)
        );
        assert_eq!(finish_action(Departure::Quit, true), FinishAction::Exit);

        assert_eq!(
            state.lifecycle(Event::Listening),
            Ok(LifecycleAction::Listening)
        );
        assert_eq!(state.request(true, Departure::Close), RequestAction::Emit);
        assert_eq!(state.pending, Some(Departure::Close));
    }

    #[test]
    fn tray_destroy_timer_keeps_reopened_or_pending_windows() {
        assert_eq!(TRAY_DESTROY_DELAY, Duration::from_millis(300));
        assert!(destroy_after_tray_timeout(None, Some(false)));
        assert!(!destroy_after_tray_timeout(None, Some(true)));
        assert!(!destroy_after_tray_timeout(
            Some(Departure::Close),
            Some(false)
        ));
        assert!(!destroy_after_tray_timeout(
            Some(Departure::Quit),
            Some(false)
        ));
        assert!(!destroy_after_tray_timeout(None, None));

        let mut state = active_state();
        assert_eq!(state.request(true, Departure::Close), RequestAction::Emit);
        assert!(!destroy_after_tray_timeout(state.pending, Some(false)));
        assert_eq!(
            state.lifecycle(Event::Saved),
            Ok(LifecycleAction::Finish(Departure::Close))
        );
        assert_eq!(state.pending, None);
        assert!(destroy_after_tray_timeout(state.pending, Some(false)));
        assert!(!destroy_after_tray_timeout(state.pending, Some(true)));
    }
}

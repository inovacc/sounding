use std::sync::Mutex;
use std::time::Duration;

use tauri::{Manager, State};

#[derive(Default)]
pub(crate) struct SplashGate {
    state: Mutex<GateState>,
}

#[derive(Default)]
struct GateState {
    splash_ready: bool,
    main_ready: bool,
    revealed: bool,
    installing: bool,
}

#[tauri::command]
pub(crate) fn splash_ready(app: tauri::AppHandle, gate: State<'_, SplashGate>) {
    if let Ok(mut state) = gate.state.lock() {
        state.splash_ready = true;
    }
    reveal_when_ready(&app, &gate);
}

#[tauri::command]
pub(crate) fn main_ready(app: tauri::AppHandle, gate: State<'_, SplashGate>) {
    if let Ok(mut state) = gate.state.lock() {
        state.main_ready = true;
    }
    reveal_when_ready(&app, &gate);
}

#[tauri::command]
pub(crate) fn splash_installing(gate: State<'_, SplashGate>) {
    if let Ok(mut state) = gate.state.lock() {
        state.installing = true;
    }
}

/// What the start-up handshake has seen so far: (splash ready, main ready, revealed).
pub(crate) fn seen(app: &tauri::AppHandle) -> Option<(bool, bool, bool)> {
    let gate = app.try_state::<SplashGate>()?;
    let state = gate.state.lock().ok()?;
    Some((state.splash_ready, state.main_ready, state.revealed))
}

fn reveal_when_ready(app: &tauri::AppHandle, gate: &SplashGate) {
    let reveal = gate.state.lock().is_ok_and(|mut state| {
        if state.splash_ready && state.main_ready && !state.revealed {
            state.revealed = true;
            true
        } else {
            false
        }
    });
    if reveal {
        reveal_windows(app);
    }
}

fn reveal_windows(app: &tauri::AppHandle) {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.show();
        let _ = main.set_focus();
    }
    if let Some(splash) = app.get_webview_window("splashscreen") {
        let _ = splash.close();
    }
}

pub(crate) fn start_safety_timer(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(18)).await;
        if let Some(gate) = app.try_state::<SplashGate>() {
            let reveal = gate.state.lock().is_ok_and(|mut state| {
                if !state.revealed && !state.installing {
                    state.revealed = true;
                    true
                } else {
                    false
                }
            });
            if reveal {
                reveal_windows(&app);
            }
        }
    });
}

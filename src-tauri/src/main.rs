#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::{AppHandle, Manager};

mod desktop;
mod lan_chat;
#[cfg(target_os = "macos")]
mod dock_menu;
#[cfg(windows)]
mod game_mode;
#[cfg(any(windows, target_os = "macos"))]
mod pet_input;

// 看门狗：主线程在处理 run_event 时若陷入同步 IPC 等待（WebView2 辅助功能/输入法桥接、
// COM 死锁），消息泵会停转，窗口 IsHungAppWindow=True、用户看到"未响应"。
// 看门狗在独立线程周期性探测主窗口；一旦确认挂起（连续多次 SendMessageTimeout 超时），
// 先拉起新进程（避免桌宠消失的时间窗），再强制退出当前挂起进程。
#[cfg(windows)]
fn spawn_watchdog(app: &AppHandle) {
    let handle = app.clone();
    std::thread::spawn(move || {
        use std::{process::Command, time::Duration};

        // 等 setup 完全结束（窗口 show + 首批 run_event）后再开始探测
        std::thread::sleep(Duration::from_secs(5));

        // 主窗口句柄：从 app 拿（挂起状态下 handle 仍可读）
        let Some(window) = handle.get_webview_window("main") else {
            return;
        };
        let Ok(hwnd) = window.hwnd() else {
            return;
        };
        let hwnd = hwnd.0 as isize;

        let mut strikes = 0u32;
        const STRIKES_TO_RESTART: u32 = 3;
        loop {
            std::thread::sleep(Duration::from_secs(4));

            // 每次探测前重取窗口（用户可能手动关了又没触发 exit）
            let Some(window) = handle.get_webview_window("main") else {
                return;
            };
            let Ok(hwnd) = window.hwnd() else {
                return;
            };
            let hwnd = hwnd.0 as isize;

            // IsHungAppWindow: 系统判定窗口消息泵未在 5s 内取消息
            let hung = unsafe { desktop::is_window_hung(hwnd) };
            if hung {
                strikes += 1;
                desktop::debug_log(&format!(
                    "watchdog: 挂起探测 {strikes}/{STRIKES_TO_RESTART}"
                ));
                if strikes >= STRIKES_TO_RESTART {
                    desktop::debug_log("watchdog: 确认主线程挂起，重启进程");
                    // 先拉起新进程（避免桌宠消失时间窗），再退出当前
                    if let Ok(exe) = std::env::current_exe() {
                        let _ = Command::new(exe).spawn();
                    }
                    handle.exit(0);
                    return;
                }
            } else {
                strikes = 0;
            }
        }
    });
}

fn main() {
    // WebView2 默认背景是白色，会盖住透明窗口。
    // 唯一可靠的方式：在创建 CoreWebView2 之前（即 Builder::build 之前）设置
    // 环境变量 WEBVIEW2_DEFAULT_BACKGROUND_COLOR = "00FFFFFF"（全透明）。
    // 实测 builder.background_color / set_background_color 都无效——
    // 因为时机太晚或 Windows 忽略 alpha=0，webview 仍用白色。
    #[cfg(windows)]
    std::env::set_var("WEBVIEW2_DEFAULT_BACKGROUND_COLOR", "00FFFFFF");

    #[cfg(windows)]
    if let Err(error) = game_mode::prepare_startup() {
        eprintln!("failed to start Windows game mode: {error}");
        std::process::exit(1);
    }

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            desktop::focus_existing(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ));
    #[cfg(windows)]
    let builder = builder.device_event_filter(tauri::DeviceEventFilter::Always);

    let app = builder
        .setup(desktop::setup)
        .invoke_handler(tauri::generate_handler![
            desktop::get_pet_settings,
            desktop::set_pet_preference,
            desktop::set_extras,
            desktop::open_pet_chat,
            lan_chat::chat_snapshot,
            lan_chat::chat_send,
            desktop::open_pet_settings,
            desktop::open_pet_menu,
            #[cfg(windows)]
            game_mode::restart_in_game_mode,
            #[cfg(any(windows, target_os = "macos"))]
            desktop::pet_menu_paused,
            #[cfg(any(windows, target_os = "macos"))]
            desktop::close_pet_menu,
            #[cfg(target_os = "macos")]
            desktop::set_macos_input,
        ])
        .on_window_event(|window, event| {
            if window.label() == "pet-menu" {
                match event {
                    tauri::WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                    tauri::WindowEvent::Focused(false) => {
                        let _ = window.hide();
                    }
                    _ => {}
                }
            }
            if window.label() == "main" {
                match event {
                    tauri::WindowEvent::Moved(position) => {
                        desktop::remember_position(window.app_handle(), *position);
                    }
                    tauri::WindowEvent::CloseRequested { .. } => window.app_handle().exit(0),
                    _ => {}
                }
            }
            #[cfg(any(windows, target_os = "macos"))]
            if window.label() == "settings" {
                match event {
                    tauri::WindowEvent::Focused(focused) => {
                        desktop::set_settings_focus(window.app_handle(), *focused);
                    }
                    tauri::WindowEvent::Destroyed => {
                        desktop::set_settings_focus(window.app_handle(), false);
                    }
                    _ => {}
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("failed to build YIERBUBU");
    #[cfg(target_os = "macos")]
    let app = desktop::with_launch_policy(app);
    app.run(|app, event| {
        #[cfg(windows)]
        desktop::debug_log(&format!("run_event: {event:?}"));
        #[cfg(windows)]
        if let tauri::RunEvent::Ready = event {
            spawn_watchdog(app);
        }
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen {
            has_visible_windows,
            ..
        } = &event
        {
            if !has_visible_windows || desktop::pet_needs_recovery(app) {
                desktop::focus_existing(app);
            }
        }
        if matches!(event, tauri::RunEvent::Exit) {
            #[cfg(windows)]
            if let Some(input) = app.try_state::<pet_input::PetInput>() {
                input.stop();
            }
            #[cfg(target_os = "macos")]
            pet_input::macos::stop();
            desktop::flush_settings(app);
        }
    });
}

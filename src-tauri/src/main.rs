#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::Manager;

mod desktop;
mod lan_chat;
#[cfg(target_os = "macos")]
mod dock_menu;
#[cfg(windows)]
mod game_mode;
#[cfg(any(windows, target_os = "macos"))]
mod pet_input;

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

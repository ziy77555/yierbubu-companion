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

// 看门狗：主线程在处理 run_event 时若陷入同步 IPC 等待（WebView2 辅助功能/输入法桥接、
// COM 死锁），消息泵会停转、窗口"未响应"。但 IsHungAppWindow 只测浏览器进程的消息泵，
// WebView2 是多进程——渲染进程卡死时浏览器进程 HWND 仍收消息，IsHungAppWindow 恒 False，
// 所以上一版看门狗永不触发。改为"心跳"方案：前端 JS 每秒发一次心跳 IPC，主进程记录
// 最后心跳时间；渲染进程真挂死 → 心跳停 → 看门狗检测心跳超时后强制重启。
#[cfg(windows)]
fn spawn_watchdog() {
    std::thread::spawn(move || {
        use std::time::{Duration, Instant};

        // 等 setup 完全结束、前端开始发心跳后再开始探测
        std::thread::sleep(Duration::from_secs(6));

        // 以当前心跳计数为基线：即使前端启动稍慢，也不会把"尚未开始发心跳"误判为挂死
        let mut last_heartbeat_secs: u64 = desktop::heartbeat_count();
        let mut last_heartbeat = Instant::now();
        desktop::debug_log(&format!(
            "watchdog: 启动探测，初始心跳计数={last_heartbeat_secs}"
        ));

        const HEARTBEAT_TIMEOUT_SECS: u64 = 12; // 心跳停 12 秒判定渲染进程挂死（拖动等短阻塞不会误判）
        const CHECK_INTERVAL: Duration = Duration::from_secs(2);

        loop {
            std::thread::sleep(CHECK_INTERVAL);

            // 读当前心跳计数（渲染进程每秒自增一次）
            let current = desktop::heartbeat_count();
            desktop::debug_log(&format!("watchdog: 心跳计数={current}"));

            // 计数没变化且距离上次观测已超过超时 → 判定挂死
            if current == last_heartbeat_secs {
                let since = last_heartbeat.elapsed().as_secs();
                if since >= HEARTBEAT_TIMEOUT_SECS {
                    // 重启计数上限：防止 WebView2 渲染进程反复起不来导致无限重启循环。
                    // 用环境变量传递重启次数给新进程，超过上限则放弃重启（记录日志提示）。
                    const MAX_RESTARTS: u32 = 5;
                    let restart_count: u32 = std::env::var("YIERBUBU_RESTART_COUNT")
                        .ok()
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0);
                    if restart_count >= MAX_RESTARTS {
                        desktop::debug_log(&format!(
                            "watchdog: 重启已达 {restart_count} 次上限，放弃自动重启（渲染进程可能被系统安全软件拦截，需手动排查）"
                        ));
                        return;
                    }
                    desktop::debug_log(&format!(
                        "watchdog: 心跳停止 {since}s（计数={current}），判定渲染进程挂死，重启（第 {} 次）",
                        restart_count + 1
                    ));
                    // 不能直接 spawn 新进程：单实例插件会让新进程发现旧进程还活着，
                    // 通知旧进程后自杀，随后旧进程也自杀 → 新旧都退出，桌宠永久消失。
                    // 方案：写一个独立的 .cmd 脚本到临时目录（不依赖父进程存活），它 ping
                    // 延时 3 秒后用 explorer 启动新进程；本进程立即强杀，3 秒后单实例锁释放，
                    // explorer 把新进程拉起。脚本文件比内联 cmd 可靠——不受 job object
                    // kill-on-close 影响，主进程死亡也不会终止脚本。
                    if let Ok(exe) = std::env::current_exe() {
                        let exe = exe.as_os_str().to_string_lossy().to_string();
                        let tmp = std::env::temp_dir();
                        let script_path = tmp.join("yierbubu-watchdog-restart.cmd");
                        let script = format!(
                            "@echo off\r\nping 127.0.0.1 -n 4 >nul\r\nset YIERBUBU_RESTART_COUNT={}\r\nexplorer.exe \"{exe}\"\r\n",
                            restart_count + 1
                        );
                        let write_ok = std::fs::write(&script_path, script).is_ok();
                        desktop::debug_log(&format!(
                            "watchdog: 中介脚本 write_ok={write_ok} path={}",
                            script_path.display()
                        ));
                        use std::os::windows::process::CommandExt;
                        let spawned = std::process::Command::new("cmd")
                            .arg("/c")
                            .arg(&script_path)
                            .creation_flags(0x08000000) // CREATE_NO_WINDOW
                            .spawn();
                        desktop::debug_log(&format!(
                            "watchdog: 中介 spawn 结果={}",
                            match &spawned { Ok(p) => format!("pid={}", p.id()), Err(e) => format!("err={e}") }
                        ));
                    }
                    // 强杀当前挂起进程（handle.exit 走主线程，主线程可能已死锁）
                    desktop::terminate_self();
                    return;
                }
            } else {
                // 心跳在动：刷新基线
                last_heartbeat_secs = current;
                last_heartbeat = Instant::now();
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

    // 看门狗必须在这里（WebView2 任何初始化之前）spawn：实测 main window 的 WebView2 初始化
    // 在 Builder::build 阶段就会卡死，导致 setup 闭包、RunEvent::Ready 永不执行——
    // 若在 setup 或 Ready 时才 spawn 看门狗，卡死时看门狗根本不启动。
    // 看门狗在独立线程跑，不阻塞主流程；它每 2 秒读心跳计数，停 12 秒即判定挂死并重启。
    #[cfg(windows)]
    spawn_watchdog();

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
            desktop::heartbeat,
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
        // 看门狗已在 setup 开头 spawn（不依赖 Ready，setup 卡死也能跑）。此处不再重复。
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

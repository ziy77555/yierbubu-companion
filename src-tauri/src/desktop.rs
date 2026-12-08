use std::{fs, io, path::PathBuf, sync::Mutex, time::Duration};

#[cfg(any(windows, target_os = "macos"))]
use std::sync::{
    atomic::{AtomicBool, Ordering},
    OnceLock,
};

use serde::{Deserialize, Serialize};
use tauri::{
    async_runtime::{self, JoinHandle},
    App, AppHandle, Emitter, LogicalSize, Manager, Monitor, PhysicalPosition, State, WebviewWindow,
    WebviewWindowBuilder,
};

#[cfg(windows)]
pub(crate) fn debug_log(msg: &str) {
    use std::io::Write;
    let dir = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let path = format!("{dir}\\YIERBUBU\\debug.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{msg}");
    }
}

// 探测窗口是否"未响应"（消息泵停转）。is_window_hung 是系统级判定，
// 在独立线程调用不会阻塞，即使主线程死锁也能安全使用。
// 注意：只测浏览器进程消息泵，捕获不到渲染进程卡死，已改用心跳看门狗，此函数保留备用。
#[cfg(windows)]
#[allow(dead_code)]
pub(crate) fn is_window_hung(hwnd: isize) -> bool {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::IsHungAppWindow;
    unsafe { IsHungAppWindow(HWND(hwnd as *mut _)).as_bool() }
}

// ---- 心跳看门狗：渲染进程保活探测 ----
// 前端 JS 每秒调用一次 heartbeat() 命令，这里自增一个原子计数。
// 看门狗线程观测计数：计数不再增长且超过超时阈值 → 判定渲染进程挂死 → 强杀重启。
// 这与 IsHungAppWindow 不同：它测的是"渲染进程是否仍在跑 JS"，而不是窗口消息泵，
// 因此能捕获渲染进程卡死而浏览器进程消息泵仍正常的情况。
// 计数在所有平台无条件定义（命令无条件注册），重启逻辑仅 Windows 存在。
static HEARTBEAT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[cfg(windows)]
pub(crate) fn heartbeat_count() -> u64 {
    HEARTBEAT.load(std::sync::atomic::Ordering::Relaxed)
}

#[cfg(windows)]
pub(crate) fn terminate_self() {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("taskkill")
        .args(["/F", "/PID", &std::process::id().to_string()])
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .status();
    // 兜底：taskkill 若失败（权限等），直接自杀
    std::process::exit(1);
}

#[tauri::command]
pub fn heartbeat() {
    HEARTBEAT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}
#[cfg(any(windows, target_os = "macos"))]
use tauri::{
    menu::{MenuBuilder, MenuItem},
    tray::TrayIcon,
};
use tauri_plugin_autostart::ManagerExt;

#[cfg(target_os = "macos")]
use crate::pet_input::macos::{self, InputStatus};

const SCALE_RANGE: std::ops::RangeInclusive<u16> = 25..=150;
const OPACITY_RANGE: std::ops::RangeInclusive<u16> = 10..=100;
#[cfg(target_os = "macos")]
const MACOS_SETTINGS_HEIGHT: f64 = 722.0;

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
pub enum Character {
    #[default]
    一二,
    布布,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct Preferences {
    character: Character,
    scale: u16,
    opacity: u16,
    always_on_top: bool,
    key_projection: bool,
    devices_face_pet: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            character: Character::一二,
            scale: 100,
            opacity: 100,
            always_on_top: true,
            key_projection: false,
            devices_face_pet: false,
        }
    }
}

// 陪伴类设置（提醒、统计、昵称、台词、聊天）单独存放，
// 避免改动原来的 Preferences 复制语义。
#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Extras {
    nickname: String,
    chat_name: String,
    sedentary_minutes: u16,
    hydration_minutes: u16,
    pomodoro: bool,
    pomodoro_focus: u16,
    pomodoro_break: u16,
    hourly_chime: bool,
    stats_enabled: bool,
    chat_port: u16,
    chat_lan: bool,
    quips: Vec<String>,
}

impl Default for Extras {
    fn default() -> Self {
        Self {
            nickname: String::new(),
            chat_name: String::new(),
            // 0 表示关闭该项提醒
            sedentary_minutes: 50,
            hydration_minutes: 60,
            pomodoro: false,
            pomodoro_focus: 25,
            pomodoro_break: 5,
            hourly_chime: false,
            stats_enabled: true,
            chat_port: 45_789,
            chat_lan: true,
            quips: Vec::new(),
        }
    }
}

impl Extras {
    fn sanitized(mut self) -> Self {
        self.nickname = self.nickname.trim().chars().take(16).collect();
        self.chat_name = self.chat_name.trim().chars().take(16).collect();
        self.sedentary_minutes = self.sedentary_minutes.min(180);
        self.hydration_minutes = self.hydration_minutes.min(240);
        self.pomodoro_focus = self.pomodoro_focus.clamp(5, 90);
        self.pomodoro_break = self.pomodoro_break.clamp(1, 30);
        self.chat_port = if self.chat_port < 1024 { 45_789 } else { self.chat_port };
        for quip in &mut self.quips {
            *quip = quip.trim().chars().take(60).collect();
        }
        self.quips.truncate(50);
        self.quips.retain(|quip| !quip.is_empty());
        self
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum PreferenceChange {
    Character(Character),
    Scale(u16),
    Opacity(u16),
    AlwaysOnTop(bool),
    KeyProjection(bool),
    DevicesFacePet(bool),
    Autostart(bool),
    #[cfg(target_os = "macos")]
    OverFullscreen(bool),
}

#[derive(Clone, Copy, Deserialize, PartialEq, Serialize)]
struct Position {
    x: i32,
    y: i32,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct SavedSettings {
    preferences: Preferences,
    extras: Extras,
    position: Option<Position>,
    #[cfg(target_os = "macos")]
    macos_input_paused: bool,
    #[cfg(target_os = "macos")]
    macos_over_fullscreen: bool,
}

struct SettingsFile {
    path: PathBuf,
    saved: SavedSettings,
    pending_save: Option<JoinHandle<()>>,
}

impl SettingsFile {
    fn load(path: PathBuf) -> Self {
        let mut saved = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|error| {
                eprintln!("failed to read pet settings: {error}");
                SavedSettings::default()
            }),
            Err(error) => {
                if error.kind() != io::ErrorKind::NotFound {
                    eprintln!("failed to open pet settings: {error}");
                }
                SavedSettings::default()
            }
        };
        if !SCALE_RANGE.contains(&saved.preferences.scale) {
            saved.preferences.scale = 100;
        }
        if !OPACITY_RANGE.contains(&saved.preferences.opacity) {
            saved.preferences.opacity = 100;
        }
        saved.extras = saved.extras.clone().sanitized();
        Self {
            path,
            saved,
            pending_save: None,
        }
    }

    fn save(&self) -> io::Result<()> {
        if let Some(directory) = self.path.parent() {
            fs::create_dir_all(directory)?;
        }
        let temp = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&temp, serde_json::to_vec(&self.saved)?)?;
        fs::rename(&temp, &self.path)
    }
}

pub struct Desktop {
    file: Mutex<SettingsFile>,
    base_size: LogicalSize<f64>,
    settings_window: Mutex<()>,
    #[cfg(any(windows, target_os = "macos"))]
    visible: AtomicBool,
    #[cfg(any(windows, target_os = "macos"))]
    paused: AtomicBool,
    #[cfg(any(windows, target_os = "macos"))]
    click_through: AtomicBool,
    #[cfg(any(windows, target_os = "macos"))]
    settings_focused: AtomicBool,
    #[cfg(any(windows, target_os = "macos"))]
    tray_items: OnceLock<TrayItems>,
}

impl Desktop {
    fn size(&self, scale: u16) -> LogicalSize<f64> {
        let factor = f64::from(scale) / 100.0;
        LogicalSize::new(
            self.base_size.width * factor,
            self.base_size.height * factor,
        )
    }

    #[cfg(any(windows, target_os = "macos"))]
    pub fn input_enabled(&self) -> bool {
        self.visible.load(Ordering::Relaxed)
            && !self.paused.load(Ordering::Relaxed)
            && !self.settings_focused.load(Ordering::Relaxed)
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    fn input_enabled(&self) -> bool {
        true
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PetSettings {
    preferences: Preferences,
    extras: Extras,
    input_enabled: bool,
    autostart: bool,
    #[cfg(windows)]
    game_mode: bool,
    #[cfg(target_os = "macos")]
    macos_input: InputStatus,
    #[cfg(target_os = "macos")]
    over_fullscreen: bool,
}

#[tauri::command]
pub fn get_pet_settings(app: AppHandle, desktop: State<'_, Desktop>) -> PetSettings {
    #[cfg(target_os = "macos")]
    let macos_input = {
        let paused = desktop.file.lock().unwrap().saved.macos_input_paused;
        macos::sync(&app, paused)
    };
    #[cfg(target_os = "macos")]
    let over_fullscreen = desktop.file.lock().unwrap().saved.macos_over_fullscreen;
    PetSettings {
        preferences: desktop.file.lock().unwrap().saved.preferences,
        extras: desktop.file.lock().unwrap().saved.extras.clone(),
        input_enabled: desktop.input_enabled(),
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        #[cfg(windows)]
        game_mode: crate::game_mode::is_elevated(),
        #[cfg(target_os = "macos")]
        macos_input,
        #[cfg(target_os = "macos")]
        over_fullscreen,
    }
}

#[tauri::command]
pub fn set_extras(app: AppHandle, desktop: State<'_, Desktop>, extras: Extras) -> Result<(), String> {
    let cleaned = extras.sanitized();
    let mut file = desktop.file.lock().unwrap();
    let previous = file.saved.extras.clone();
    file.saved.extras = cleaned.clone();
    if let Err(error) = file.save() {
        file.saved.extras = previous;
        return Err(error.to_string());
    }
    if previous.chat_name != cleaned.chat_name {
        if let Some(chat) = app.try_state::<crate::lan_chat::LanChat>() {
            chat.set_name(&cleaned.chat_name);
        }
    }
    drop(file);
    app.emit_to("main", "pet-extras", cleaned)
        .map_err(|error| error.to_string())
}

#[cfg(target_os = "macos")]
#[tauri::command]
pub fn set_macos_input(
    window: WebviewWindow,
    desktop: State<'_, Desktop>,
    enabled: bool,
) -> Result<InputStatus, String> {
    if window.label() != "settings" {
        return Err("请从桌宠设置调整键鼠同步".into());
    }
    let app = window.app_handle();
    let paused = !enabled;
    {
        let mut file = desktop.file.lock().unwrap();
        let previous = file.saved.macos_input_paused;
        if previous != paused {
            file.saved.macos_input_paused = paused;
            if let Err(error) = file.save() {
                file.saved.macos_input_paused = previous;
                return Err(error.to_string());
            }
            if let Some(task) = file.pending_save.take() {
                task.abort();
            }
        }
    }
    if enabled {
        macos::request_permission();
    }
    Ok(macos::sync(app, paused))
}

#[tauri::command]
pub fn set_pet_preference(
    app: AppHandle,
    desktop: State<'_, Desktop>,
    change: PreferenceChange,
) -> Result<(), String> {
    let window = app.get_webview_window("main").ok_or("找不到桌宠窗口")?;
    match change {
        PreferenceChange::Scale(scale) => {
            if !SCALE_RANGE.contains(&scale) {
                return Err("不支持这个尺寸".into());
            }
            if scale == desktop.file.lock().unwrap().saved.preferences.scale {
                return Ok(());
            }
            resize_window(&window, desktop.size(scale)).map_err(|error| error.to_string())?;
        }
        PreferenceChange::AlwaysOnTop(value) => {
            window
                .set_always_on_top(value)
                .map_err(|error| error.to_string())?;
        }
        PreferenceChange::Autostart(enabled) => {
            let manager = app.autolaunch();
            let result = if enabled {
                manager.enable()
            } else {
                manager.disable()
            };
            return result.map_err(|error| error.to_string());
        }
        #[cfg(target_os = "macos")]
        PreferenceChange::OverFullscreen(enabled) => {
            set_over_fullscreen(&app, enabled).map_err(|error| error.to_string())?;
            if let Some(settings) = app.get_webview_window("settings") {
                let _ = settings.set_focus();
            }
        }
        _ => {}
    }
    let mut file = desktop.file.lock().unwrap();
    match change {
        PreferenceChange::Character(value) => file.saved.preferences.character = value,
        PreferenceChange::Scale(value) => file.saved.preferences.scale = value,
        PreferenceChange::Opacity(value) => {
            if !OPACITY_RANGE.contains(&value) {
                return Err("透明度需在 10% 到 100% 之间".into());
            }
            if file.saved.preferences.opacity == value {
                return Ok(());
            }
            file.saved.preferences.opacity = value;
        }
        PreferenceChange::AlwaysOnTop(value) => file.saved.preferences.always_on_top = value,
        PreferenceChange::KeyProjection(value) => file.saved.preferences.key_projection = value,
        PreferenceChange::DevicesFacePet(value) => file.saved.preferences.devices_face_pet = value,
        PreferenceChange::Autostart(_) => unreachable!(),
        #[cfg(target_os = "macos")]
        PreferenceChange::OverFullscreen(value) => file.saved.macos_over_fullscreen = value,
    }
    let preferences = file.saved.preferences;
    let saved = if matches!(change, PreferenceChange::Scale(_) | PreferenceChange::Opacity(_)) {
        schedule_settings_save(&app, &mut file);
        Ok(())
    } else {
        if let Some(task) = file.pending_save.take() {
            task.abort();
        }
        file.save()
    };
    drop(file);
    if matches!(
        change,
        PreferenceChange::Character(_)
            | PreferenceChange::Opacity(_)
            | PreferenceChange::KeyProjection(_)
            | PreferenceChange::DevicesFacePet(_)
    ) {
        window
            .emit("pet-preferences", preferences)
            .map_err(|error| error.to_string())?;
    }
    saved.map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn open_pet_settings(app: AppHandle) -> Result<(), String> {
    async_runtime::spawn_blocking(move || show_settings(&app))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

fn show_settings(app: &AppHandle) -> tauri::Result<()> {
    let desktop = app.state::<Desktop>();
    let _opening = desktop.settings_window.lock().unwrap();
    if let Some(window) = app.get_webview_window("settings") {
        window.unminimize()?;
        window.show()?;
        return window.set_focus();
    }

    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == "settings")
        .expect("desktop settings window is configured");
    let builder = WebviewWindowBuilder::from_config(app, config)?;
    #[cfg(target_os = "macos")]
    let builder = builder.inner_size(config.width, MACOS_SETTINGS_HEIGHT);
    #[cfg(windows)]
    let builder = {
        let tray = app
            .tray_by_id("pet-tray")
            .expect("Windows tray is configured");
        // Set the owner at creation so the shell never sees an independent taskbar window.
        builder.owner_raw(tray_owner(&tray)?)
    };
    let window = builder.build()?;
    window.show()?;
    window.set_focus()
}

#[tauri::command]
pub async fn open_pet_chat(app: AppHandle) -> Result<(), String> {
    async_runtime::spawn_blocking(move || show_chat(&app))
        .await
        .map_err(|error| error.to_string())?
        .map_err(|error| error.to_string())
}

fn show_chat(app: &AppHandle) -> tauri::Result<()> {
    // 先把 State 绑到具名变量：锁守卫会活到函数末尾，
    // 直接链在临时值上会在语句结束时就释放（E0716）。
    let desktop = app.state::<Desktop>();
    let _opening = desktop.settings_window.lock().unwrap();
    if let Some(window) = app.get_webview_window("chat") {
        window.unminimize()?;
        window.show()?;
        return window.set_focus();
    }
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == "chat")
        .expect("pet chat window is configured");
    let window = WebviewWindowBuilder::from_config(app, config)?.build()?;
    window.show()?;
    window.set_focus()
}

#[cfg(windows)]
fn tray_owner(tray: &TrayIcon) -> tauri::Result<windows::Win32::Foundation::HWND> {
    let owner = tray.with_inner_tray_icon(|icon| icon.window_handle() as usize)?;
    Ok(windows::Win32::Foundation::HWND(owner as *mut _))
}

#[cfg(target_os = "macos")]
fn set_over_fullscreen(app: &AppHandle, enabled: bool) -> tauri::Result<()> {
    app.set_activation_policy(if enabled {
        tauri::ActivationPolicy::Accessory
    } else {
        tauri::ActivationPolicy::Regular
    })?;
    for label in ["main", "pet-menu"] {
        if let Some(window) = app.get_webview_window(label) {
            crate::dock_menu::set_overlay(&window, enabled)?;
        }
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn with_launch_policy(mut app: App) -> App {
    let over_fullscreen = app.path().app_config_dir().is_ok_and(|directory| {
        SettingsFile::load(directory.join("desktop.json"))
            .saved
            .macos_over_fullscreen
    });
    if over_fullscreen {
        app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    }
    app
}

#[cfg(any(windows, target_os = "macos"))]
pub fn set_settings_focus(app: &AppHandle, focused: bool) {
    let desktop = app.state::<Desktop>();
    if desktop.settings_focused.swap(focused, Ordering::Relaxed) != focused {
        let _ = app.emit_to("main", "pet-input-enabled", desktop.input_enabled());
    }
}

pub fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == "main")
        .expect("desktop pet window is configured")
        .clone();
    let file = SettingsFile::load(app.path().app_config_dir()?.join("desktop.json"));
    let initial = file.saved.preferences;
    let extras = file.saved.extras.clone();
    let position = file.saved.position;
    #[cfg(target_os = "macos")]
    let macos_input_paused = file.saved.macos_input_paused;
    #[cfg(target_os = "macos")]
    let macos_over_fullscreen = file.saved.macos_over_fullscreen;
    app.manage(Desktop {
        file: Mutex::new(file),
        base_size: LogicalSize::new(config.width, config.height),
        settings_window: Mutex::new(()),
        #[cfg(any(windows, target_os = "macos"))]
        visible: AtomicBool::new(true),
        #[cfg(any(windows, target_os = "macos"))]
        paused: AtomicBool::new(false),
        #[cfg(any(windows, target_os = "macos"))]
        click_through: AtomicBool::new(false),
        #[cfg(any(windows, target_os = "macos"))]
        settings_focused: AtomicBool::new(false),
        #[cfg(any(windows, target_os = "macos"))]
        tray_items: OnceLock::new(),
    });

    app.manage(crate::lan_chat::LanChat::new(
        extras.chat_port,
        extras.chat_name.clone(),
    ));
    crate::lan_chat::start(app.handle().clone());

    let size = app.state::<Desktop>().size(initial.scale);
    #[cfg(windows)]
    let tray = app
        .tray_by_id("pet-tray")
        .expect("Windows tray is configured");
    // 注意：这里刻意不调用 owner_raw。实测把隐藏的托盘消息窗口设为 owner 后，
    // 桌宠窗口 show() 后 WS_VISIBLE 位始终不置上（owned 窗口的显示受隐藏 owner 影响），
    // 导致桌宠完全不出现。先验证不设 owner 时窗口能否正常显示。
    // 让 Tauri 原生创建主窗口（tauri.conf 的 create 不再是 false），setup 里改为
    // 获取已创建窗口的引用。实测在 setup 里手动 WebviewWindowBuilder::from_config
    // .build() 同步创建 WebView2 主窗口，在 Windows 上会死锁：run_event 循环处理完
    // Ready/Moved/Resized 后卡住，主线程 hung（IsHungAppWindow=True、CPU 不涨）。
    // 原生创建由 Tauri/tao 用正确的时机处理 WebView2 controller 初始化，规避死锁。
    let window = app
        .get_webview_window("main")
        .expect("main window should be created by tauri from config");
    // 恢复用户上次保存的 always_on_top（原生创建用的是 config 里的默认值）
    let _ = window.set_always_on_top(initial.always_on_top);
    // 应用用户上次保存的缩放尺寸
    let _ = window.set_size(size);
    #[cfg(windows)]
    debug_log("setup: got native main window");
    #[cfg(windows)]
    if let Ok(hwnd) = window.hwnd() {
        use windows::Win32::Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE,
        };
        let color = DWMWA_COLOR_NONE;
        // Windows 11 can draw a DWM border even on an undecorated pet window.
        // Older versions ignore this attribute.
        let _ = unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                std::ptr::from_ref(&color).cast(),
                std::mem::size_of_val(&color) as u32,
            )
        };
    }
    let result = match position {
        Some(position) if position_is_reachable(&window, position, size) => {
            window.set_position(PhysicalPosition::new(position.x, position.y))
        }
        _ => reset_position(&window, size),
    };
    if let Err(error) = result {
        eprintln!("failed to restore pet position: {error}");
    }
    #[cfg(windows)]
    setup_tray(app, &tray)?;
    #[cfg(windows)]
    debug_log("setup: after setup_tray");
    #[cfg(target_os = "macos")]
    if let Some(tray) = app.tray_by_id("pet-tray") {
        setup_tray(app, &tray)?;
    }
    // pet-menu 窗口不在 setup 里创建：实测 setup 阶段创建第二个 WebView2 窗口
    // 会死锁（主线程阻塞、消息泵未运行，第二个 WebView2 控制器创建等不到消息），
    // 导致 setup 卡住、window.show() 永远不执行。改为右键菜单时懒创建。
    #[cfg(windows)]
    debug_log("setup: skip pet-menu build (lazy)");
    #[cfg(target_os = "macos")]
    if macos_over_fullscreen {
        set_over_fullscreen(app.handle(), true)?;
    }
    #[cfg(target_os = "macos")]
    crate::dock_menu::install(app.handle());
    window.show()?;
    #[cfg(windows)]
    debug_log("setup: after window.show()");
    // 某些机器上，创建时隐藏（visible=false）再 show() 不会真正置为可见：
    // 窗口的 WS_VISIBLE 位没置上，表现为进程在、桌宠不出现。
    // Tauri 的 is_visible() 可能返回缓存的可见标志（show 后恒 true），
    // 改用 Win32 IsWindowVisible 读取真实 WS_VISIBLE 位，必要时强制显示。
    #[cfg(windows)]
    if let Ok(hwnd) = window.hwnd() {
        use windows::Win32::UI::WindowsAndMessaging::{IsWindowVisible, ShowWindow, SW_SHOW};
        let real_visible = unsafe { IsWindowVisible(hwnd) }.as_bool();
        debug_log(&format!(
            "setup: hwnd={hwnd:?} real_visible={real_visible} tauri_is_visible={:?}",
            window.is_visible()
        ));
        if !real_visible {
            let ret = unsafe { ShowWindow(hwnd, SW_SHOW) };
            let after = unsafe { IsWindowVisible(hwnd) }.as_bool();
            debug_log(&format!(
                "setup: forced ShowWindow(SW_SHOW) ret={ret:?} after_visible={after}"
            ));
            eprintln!("pet window was not visible after show(), forced Win32 show");
        }
    }
    #[cfg(windows)]
    debug_log("setup: before PetInput::start");
    #[cfg(windows)]
    match crate::pet_input::PetInput::start(app.handle().clone()) {
        Ok(input) => {
            debug_log("setup: PetInput started");
            app.manage(input);
        }
        Err(error) => {
            debug_log(&format!("setup: PetInput start FAILED: {error}"));
            eprintln!("failed to start Windows background input: {error}");
        }
    }
    #[cfg(target_os = "macos")]
    macos::sync(app.handle(), macos_input_paused);
    #[cfg(windows)]
    debug_log("setup: before outer_position");
    if let Ok(position) = window.outer_position() {
        #[cfg(windows)]
        debug_log("setup: outer_position ok, calling remember_position");
        remember_position(app.handle(), position);
        #[cfg(windows)]
        debug_log("setup: remember_position done");
    } else {
        #[cfg(windows)]
        debug_log("setup: outer_position FAILED");
    }
    #[cfg(windows)]
    debug_log("setup: about to return Ok(())");
    Ok(())
}

fn position_is_reachable(
    window: &WebviewWindow,
    position: Position,
    size: LogicalSize<f64>,
) -> bool {
    window.available_monitors().is_ok_and(|monitors| {
        monitors.iter().any(|monitor| {
            let area = monitor.work_area();
            let size = size.to_physical::<i32>(monitor.scale_factor());
            let margin = (50.0 * monitor.scale_factor()).round() as i32;
            let visible_width = position
                .x
                .saturating_add(size.width)
                .min(area.position.x + area.size.width as i32)
                .saturating_sub(position.x.max(area.position.x));
            let visible_height = position
                .y
                .saturating_add(size.height)
                .min(area.position.y + area.size.height as i32)
                .saturating_sub(position.y.max(area.position.y));
            visible_width >= margin && visible_height >= margin
        })
    })
}

fn reset_position(window: &WebviewWindow, size: LogicalSize<f64>) -> tauri::Result<()> {
    let monitor = window
        .primary_monitor()?
        .or_else(|| window.current_monitor().ok().flatten());
    if let Some(monitor) = monitor {
        window.set_position(bottom_right(&monitor, size))?;
    }
    Ok(())
}

fn resize_window(window: &WebviewWindow, size: LogicalSize<f64>) -> tauri::Result<()> {
    window.set_size(size)?;
    if let (Ok(Some(monitor)), Ok(position)) = (window.current_monitor(), window.outer_position()) {
        let area = monitor.work_area();
        let size = size.to_physical::<i32>(monitor.scale_factor());
        let target = PhysicalPosition::new(
            position.x.clamp(
                area.position.x,
                area.position.x + (area.size.width as i32 - size.width).max(0),
            ),
            position.y.clamp(
                area.position.y,
                area.position.y + (area.size.height as i32 - size.height).max(0),
            ),
        );
        if target != position {
            if let Err(error) = window.set_position(target) {
                eprintln!("failed to keep resized pet on screen: {error}");
            }
        }
    }
    Ok(())
}

fn bottom_right(monitor: &Monitor, size: LogicalSize<f64>) -> PhysicalPosition<i32> {
    let area = monitor.work_area();
    let size = size.to_physical::<i32>(monitor.scale_factor());
    let margin = (16.0 * monitor.scale_factor()).round() as i32;
    PhysicalPosition::new(
        area.position.x + (area.size.width as i32 - size.width - margin).max(0),
        area.position.y + (area.size.height as i32 - size.height - margin).max(0),
    )
}

pub fn remember_position(app: &AppHandle, at: PhysicalPosition<i32>) {
    let Some(desktop) = app.try_state::<Desktop>() else {
        return;
    };
    let position = Position { x: at.x, y: at.y };
    // 缩短锁的临界区：只读/写数据，不在此持锁期间调用会触发异步保存的逻辑，
    // 避免主线程持有 file 锁时被后台保存任务（或 PetInput worker）反抢锁，
    // 形成主线程等待锁、锁持有者又等待主线程消息泵的死锁（表现为窗口未响应）。
    let changed = {
        let mut file = desktop.file.lock().unwrap();
        if file.saved.position == Some(position) {
            false
        } else {
            file.saved.position = Some(position);
            true
        }
    };
    if changed {
        let mut file = desktop.file.lock().unwrap();
        schedule_settings_save(app, &mut file);
    }
}

fn schedule_settings_save(app: &AppHandle, file: &mut SettingsFile) {
    if let Some(task) = file.pending_save.take() {
        task.abort();
    }
    let app = app.clone();
    file.pending_save = Some(async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(250)).await;
        flush_settings(&app);
    }));
}

#[cfg(target_os = "macos")]
pub fn pet_needs_recovery(app: &AppHandle) -> bool {
    app.try_state::<Desktop>().is_some_and(|desktop| {
        !desktop.visible.load(Ordering::Relaxed) || desktop.click_through.load(Ordering::Relaxed)
    })
}

pub fn focus_existing(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    #[cfg(any(windows, target_os = "macos"))]
    if let Some(desktop) = app.try_state::<Desktop>() {
        #[cfg(target_os = "macos")]
        if desktop.click_through.load(Ordering::Relaxed) {
            if let Err(error) = run_menu_action(app, MenuAction::DisablePassThrough) {
                eprintln!("恢复桌宠点击失败: {error}");
            }
        }
        let _ = set_visible(&window, &desktop, true);
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

pub fn flush_settings(app: &AppHandle) {
    if let Some(desktop) = app.try_state::<Desktop>() {
        let mut file = desktop.file.lock().unwrap();
        if file.pending_save.take().is_some() {
            if let Err(error) = file.save() {
                eprintln!("failed to save pet settings: {error}");
            }
        }
    }
}

#[cfg(any(windows, target_os = "macos"))]
struct TrayItems {
    visibility: MenuItem<tauri::Wry>,
    pause: MenuItem<tauri::Wry>,
    click_through: MenuItem<tauri::Wry>,
}

#[cfg(any(windows, target_os = "macos"))]
fn setup_tray(app: &App, tray: &TrayIcon) -> tauri::Result<()> {
    let item = |id: &str, label: &str| MenuItem::with_id(app, id, label, true, None::<&str>);
    let items = TrayItems {
        visibility: item("visibility", "隐藏桌宠")?,
        pause: item("pause-input", "暂停键鼠响应")?,
        click_through: item("click-through", "开启鼠标穿透")?,
    };
    let menu = MenuBuilder::new(app)
        .text("settings", "设置…")
        .separator()
        .items(&[&items.visibility, &items.pause, &items.click_through])
        .text("reset-position", "重置位置")
        .separator()
        .text("quit", "退出")
        .build()?;
    tray.set_menu(Some(menu))?;
    let _ = app.state::<Desktop>().tray_items.set(items);
    tray.on_menu_event(|app, event| {
        let desktop = app.state::<Desktop>();
        let action = match event.id().as_ref() {
            "settings" => MenuAction::Settings,
            "visibility" if desktop.visible.load(Ordering::Relaxed) => MenuAction::Hide,
            "visibility" => MenuAction::Show,
            "pause-input" if desktop.paused.load(Ordering::Relaxed) => MenuAction::Resume,
            "pause-input" => MenuAction::Pause,
            "click-through" if desktop.click_through.load(Ordering::Relaxed) => {
                MenuAction::DisablePassThrough
            }
            "click-through" => MenuAction::EnablePassThrough,
            "reset-position" => MenuAction::Reset,
            "quit" => MenuAction::Quit,
            _ => return,
        };
        if let Err(error) = run_menu_action(app, action) {
            eprintln!("failed to apply tray action: {error}");
        }
    });
    Ok(())
}

#[cfg(any(windows, target_os = "macos"))]
fn set_visible(window: &WebviewWindow, desktop: &Desktop, visible: bool) -> tauri::Result<()> {
    if visible {
        window.show()?;
    } else {
        window.hide()?;
    }
    desktop.visible.store(visible, Ordering::Relaxed);
    let _ = window.emit("pet-input-enabled", desktop.input_enabled());
    #[cfg(any(windows, target_os = "macos"))]
    if let Some(items) = desktop.tray_items.get() {
        items.visibility.set_text(if visible {
            "隐藏桌宠"
        } else {
            "显示桌宠"
        })?;
    }
    Ok(())
}

#[cfg(any(windows, target_os = "macos"))]
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MenuAction {
    Settings,
    Hide,
    Show,
    Pause,
    Resume,
    EnablePassThrough,
    DisablePassThrough,
    Reset,
    Chat,
    Quip,
    Stats,
    Quit,
}

#[cfg(any(windows, target_os = "macos"))]
pub fn run_menu_action(app: &AppHandle, action: MenuAction) -> Result<(), String> {
    if matches!(action, MenuAction::Quit) {
        static EXITING: AtomicBool = AtomicBool::new(false);
        if !EXITING.swap(true, Ordering::Relaxed) {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.emit("pet-exit", ());
            }
            let handle = app.clone();
            async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(2850)).await;
                handle.exit(0);
            });
        }
        return Ok(());
    }
    let window = app.get_webview_window("main").ok_or("找不到桌宠窗口")?;
    let desktop = app.state::<Desktop>();
    let apply = || -> tauri::Result<()> {
        match action {
            MenuAction::Settings => {
                let app = app.clone();
                async_runtime::spawn(async move {
                    if let Err(error) = open_pet_settings(app).await {
                        eprintln!("打开设置失败: {error}");
                    }
                });
            }
            MenuAction::Hide | MenuAction::Show => {
                set_visible(&window, &desktop, matches!(action, MenuAction::Show))?;
            }
            MenuAction::Pause | MenuAction::Resume => {
                let paused = matches!(action, MenuAction::Pause);
                desktop.paused.store(paused, Ordering::Relaxed);
                let _ = window.emit("pet-input-enabled", desktop.input_enabled());
                #[cfg(any(windows, target_os = "macos"))]
                if let Some(items) = desktop.tray_items.get() {
                    items.pause.set_text(if paused {
                        "恢复键鼠响应"
                    } else {
                        "暂停键鼠响应"
                    })?;
                }
            }
            MenuAction::EnablePassThrough | MenuAction::DisablePassThrough => {
                let enabled = matches!(action, MenuAction::EnablePassThrough);
                window.set_ignore_cursor_events(enabled)?;
                desktop.click_through.store(enabled, Ordering::Relaxed);
                #[cfg(any(windows, target_os = "macos"))]
                if let Some(items) = desktop.tray_items.get() {
                    items.click_through.set_text(if enabled {
                        "关闭鼠标穿透"
                    } else {
                        "开启鼠标穿透"
                    })?;
                }
            }
            MenuAction::Chat => {
                let app = app.clone();
                async_runtime::spawn(async move {
                    if let Err(error) = open_pet_chat(app).await {
                        eprintln!("打开同事聊天失败: {error}");
                    }
                });
            }
            MenuAction::Quip => {
                let _ = window.emit("pet-quip", ());
            }
            MenuAction::Stats => {
                let _ = window.emit("pet-stats", ());
            }
            MenuAction::Reset => {
                let scale = desktop.file.lock().unwrap().saved.preferences.scale;
                reset_position(&window, desktop.size(scale))?;
                set_visible(&window, &desktop, true)?;
            }
            MenuAction::Quit => unreachable!(),
        }
        Ok(())
    };
    apply().map_err(|e| e.to_string())
}

#[cfg(any(windows, target_os = "macos"))]
fn ensure_pet_menu(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    if let Some(menu) = app.get_webview_window("pet-menu") {
        return Ok(menu);
    }
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == "pet-menu")
        .expect("pet menu config");
    let builder = WebviewWindowBuilder::from_config(app, config)?;
    // 同 main 窗口：Windows 上必须去掉 WebView2 的白色重定向位图，否则白底盖住内容。
    #[cfg(windows)]
    let builder = builder.no_redirection_bitmap(true);
    #[cfg(windows)]
    let builder = builder.background_color(tauri::webview::Color(0, 0, 0, 0));
    #[cfg(target_os = "macos")]
    let builder = builder.visible_on_all_workspaces(true);
    // 懒创建：open_pet_menu 在右键事件里触发，此时事件循环已启动，
    // 创建第二个 WebView2 窗口不会再像 setup 阶段那样死锁。
    // 刻意不设 owner，避免隐藏 owner 影响菜单窗口显示。
    #[cfg(windows)]
    debug_log("open_pet_menu: lazy-build pet-menu");
    let menu = builder.build()?;
    Ok(menu)
}

#[cfg(any(windows, target_os = "macos"))]
#[tauri::command]
pub fn open_pet_menu(window: WebviewWindow, x: f64, y: f64) -> Result<(), String> {
    if window.label() != "main" {
        return Err("请从桌宠打开菜单".into());
    }
    let menu = ensure_pet_menu(window.app_handle()).map_err(|e| e.to_string())?;
    let place = || -> tauri::Result<()> {
        use tauri::LogicalPosition;
        let scale = window.scale_factor()?;
        let origin = window.inner_position()?.to_logical::<f64>(scale);
        let anchor = LogicalPosition::new(origin.x + x, origin.y + y);

        // Windows locates monitors in physical pixels; CoreGraphics uses screen points.
        #[cfg(windows)]
        let point = anchor.to_physical::<f64>(scale);
        #[cfg(target_os = "macos")]
        let point = anchor;

        let mut left = point.x;
        let mut top = point.y;
        if let Some(monitor) = window
            .monitor_from_point(left, top)?
            .or(window.current_monitor()?)
        {
            let config = window
                .config()
                .app
                .windows
                .iter()
                .find(|w| w.label == "pet-menu")
                .unwrap();
            let area = monitor.work_area();
            let dpi = monitor.scale_factor();
            #[cfg(windows)]
            let (start, span, size) = (
                area.position.cast::<f64>(),
                area.size.cast::<f64>(),
                LogicalSize::new(config.width, config.height).to_physical::<f64>(dpi),
            );
            #[cfg(target_os = "macos")]
            let (start, span, size) = (
                area.position.to_logical::<f64>(dpi),
                area.size.to_logical::<f64>(dpi),
                LogicalSize::new(config.width, config.height),
            );
            left = fit_menu_axis(left, size.width, start.x, span.width);
            top = fit_menu_axis(top, size.height, start.y, span.height);
        }
        #[cfg(windows)]
        menu.set_position(PhysicalPosition::new(
            left.round() as i32,
            top.round() as i32,
        ))?;
        #[cfg(target_os = "macos")]
        menu.set_position(LogicalPosition::new(left, top))?;
        menu.show()?;
        menu.set_focus()
    };
    place().map_err(|e| e.to_string())
}

#[cfg(any(windows, target_os = "macos"))]
fn fit_menu_axis(anchor: f64, size: f64, start: f64, span: f64) -> f64 {
    let end = start + span;
    let origin = if anchor + size > end {
        anchor - size
    } else {
        anchor
    };
    origin.clamp(start, (end - size).max(start))
}

#[cfg(not(any(windows, target_os = "macos")))]
#[tauri::command]
pub async fn open_pet_menu(app: AppHandle) -> Result<(), String> {
    open_pet_settings(app).await
}

#[cfg(any(windows, target_os = "macos"))]
#[tauri::command]
pub fn pet_menu_paused(desktop: State<'_, Desktop>) -> bool {
    desktop.paused.load(Ordering::Relaxed)
}

#[cfg(any(windows, target_os = "macos"))]
#[tauri::command]
pub fn close_pet_menu(window: WebviewWindow, action: Option<MenuAction>) -> Result<(), String> {
    if window.label() != "pet-menu" {
        return Err("请从桌宠菜单操作".into());
    }
    window.hide().map_err(|e| e.to_string())?;
    if let Some(action) = action {
        run_menu_action(window.app_handle(), action)?;
    }
    Ok(())
}

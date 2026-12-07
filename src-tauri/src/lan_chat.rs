// 局域网同事聊天：UDP 广播，零服务器、零配置，消息不出内网。
// 每台机器 8 秒广播一次在线心跳，收到别人的心跳或消息就更新同事列表。
use std::{
    collections::HashMap,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::{net::UdpSocket, time::interval};

const PROTOCOL: u32 = 1;
const HEARTBEAT: Duration = Duration::from_secs(8);
const PEER_TTL: Duration = Duration::from_secs(30);
const MAX_TEXT: usize = 500;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatPacket {
    pub v: u32,
    pub kind: String,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub to: String,
    #[serde(default)]
    pub ts: u64,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Peer {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: String,
    pub name: String,
    pub text: String,
    pub to: String,
    pub ts: u64,
    /// 自己发出去的消息回显到聊天窗口
    pub mine: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatSnapshot {
    pub id: String,
    pub name: String,
    pub port: u16,
    pub online: bool,
    pub peers: Vec<Peer>,
}

struct PeerEntry {
    name: String,
    seen: Instant,
}

pub struct LanChat {
    id: String,
    port: u16,
    name: Mutex<String>,
    socket: Mutex<Option<Arc<UdpSocket>>>,
    peers: Mutex<HashMap<String, PeerEntry>>,
}

/// 用机器名 + 用户名做稳定指纹，重启后同事还能认出是同一个人。
fn peer_id() -> String {
    let machine = std::env::var("COMPUTERNAME").unwrap_or_default();
    let user = std::env::var("USERNAME").unwrap_or_default();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in format!("{machine}\\{user}").bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:012x}")
}

fn default_name() -> String {
    std::env::var("USERNAME").unwrap_or_else(|_| "同事".into())
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or_default()
}

fn broadcast_addr(port: u16) -> SocketAddr {
    SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::BROADCAST, port))
}

impl LanChat {
    pub fn new(port: u16, name: String) -> Self {
        Self {
            id: peer_id(),
            port,
            name: Mutex::new(if name.trim().is_empty() { default_name() } else { name }),
            socket: Mutex::new(None),
            peers: Mutex::new(HashMap::new()),
        }
    }

    pub fn set_name(&self, name: &str) {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return;
        }
        *self.name.lock().unwrap() = trimmed.chars().take(16).collect();
    }

    fn display_name(&self) -> String {
        self.name.lock().unwrap().clone()
    }

    fn online(&self) -> bool {
        self.socket.lock().unwrap().is_some()
    }

    fn peer_list(&self) -> Vec<Peer> {
        let peers = self.peers.lock().unwrap();
        peers
            .iter()
            .filter(|(_, entry)| entry.seen.elapsed() < PEER_TTL)
            .map(|(id, entry)| Peer {
                id: id.clone(),
                name: entry.name.clone(),
            })
            .collect()
    }

    fn remember(&self, id: &str, name: &str) {
        let mut peers = self.peers.lock().unwrap();
        let name = if name.trim().is_empty() { id } else { name };
        peers.insert(
            id.to_string(),
            PeerEntry {
                name: name.chars().take(16).collect(),
                seen: Instant::now(),
            },
        );
    }

    fn hello(&self) -> ChatPacket {
        ChatPacket {
            v: PROTOCOL,
            kind: "hello".into(),
            id: self.id.clone(),
            name: self.display_name(),
            text: String::new(),
            to: String::new(),
            ts: now_ms(),
        }
    }

    fn prune(&self) {
        let mut peers = self.peers.lock().unwrap();
        peers.retain(|_, entry| entry.seen.elapsed() < PEER_TTL);
    }
}

/// 启动广播监听。端口被占用（比如另一个实例）时静默降级为「离线」，不影响桌宠本体。
pub fn start(app: AppHandle) {
    let port = app.state::<LanChat>().port;
    tauri::async_runtime::spawn(async move {
        let socket = match UdpSocket::bind(("0.0.0.0", port)).await {
            Ok(socket) => Arc::new(socket),
            Err(error) => {
                eprintln!("局域网聊天无法监听 {port} 端口: {error}");
                return;
            }
        };
        let _ = socket.set_broadcast(true);
        *app.state::<LanChat>().socket.lock().unwrap() = Some(socket.clone());

        {
            let app = app.clone();
            let socket = socket.clone();
            tokio::spawn(async move {
                let mut ticker = interval(HEARTBEAT);
                loop {
                    ticker.tick().await;
                    let packet = app.state::<LanChat>().hello();
                    if let Ok(bytes) = serde_json::to_vec(&packet) {
                        let _ = socket.send_to(&bytes, broadcast_addr(port)).await;
                    }
                    let state = app.state::<LanChat>();
                    state.prune();
                    let _ = app.emit("pet-chat-peers", state.peer_list());
                }
            });
        }

        let mut buffer = vec![0u8; 2048];
        loop {
            let (len, _from) = match socket.recv_from(&mut buffer).await {
                Ok(value) => value,
                Err(_) => continue,
            };
            handle_packet(&app, &buffer[..len]);
        }
    });
}

fn handle_packet(app: &AppHandle, bytes: &[u8]) {
    let packet: ChatPacket = match serde_json::from_slice(bytes) {
        Ok(packet) => packet,
        Err(_) => return,
    };
    if packet.v != PROTOCOL {
        return;
    }
    let state = app.state::<LanChat>();
    if packet.id == state.id || packet.id.is_empty() {
        return;
    }
    state.remember(&packet.id, &packet.name);

    match packet.kind.as_str() {
        "msg" => {
            let text = packet.text.chars().take(MAX_TEXT).collect::<String>();
            if text.trim().is_empty() {
                return;
            }
            // 指定了收件人但不是我的，只记住他在线，不弹消息。
            if !packet.to.is_empty() && packet.to != state.id {
                let _ = app.emit("pet-chat-peers", state.peer_list());
                return;
            }
            let message = ChatMessage {
                id: packet.id.clone(),
                name: packet.name.clone(),
                text,
                to: packet.to.clone(),
                ts: if packet.ts == 0 { now_ms() } else { packet.ts },
                mine: false,
            };
            let _ = app.emit("pet-chat-message", message);
        }
        "bye" => {
            state.peers.lock().unwrap().remove(&packet.id);
        }
        _ => {}
    }
    let _ = app.emit("pet-chat-peers", state.peer_list());
}

#[tauri::command]
pub fn chat_snapshot(state: State<'_, LanChat>) -> ChatSnapshot {
    ChatSnapshot {
        id: state.id.clone(),
        name: state.display_name(),
        port: state.port,
        online: state.online(),
        peers: state.peer_list(),
    }
}

#[tauri::command]
pub async fn chat_send(app: AppHandle, text: String, to: Option<String>) -> Result<(), String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("说点什么再发吧".into());
    }
    let state = app.state::<LanChat>();
    let socket = state
        .socket
        .lock()
        .unwrap()
        .clone()
        .ok_or("局域网聊天未就绪（端口可能被占用）")?;

    let packet = ChatPacket {
        v: PROTOCOL,
        kind: "msg".into(),
        id: state.id.clone(),
        name: state.display_name(),
        text: trimmed.chars().take(MAX_TEXT).collect(),
        to: to.unwrap_or_default(),
        ts: now_ms(),
    };
    let bytes = serde_json::to_vec(&packet).map_err(|error| error.to_string())?;
    socket
        .send_to(&bytes, broadcast_addr(state.port))
        .await
        .map_err(|error| error.to_string())?;

    // 广播不会回环给自己，这里补一条本地回显，聊天窗口才能显示自己说的话。
    let _ = app.emit(
        "pet-chat-message",
        ChatMessage {
            id: packet.id,
            name: packet.name,
            text: packet.text,
            to: packet.to,
            ts: packet.ts,
            mine: true,
        },
    );
    Ok(())
}

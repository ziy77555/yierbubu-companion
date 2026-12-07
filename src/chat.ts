import './chat.css';
import { tauri } from './desktopApi';

interface Peer {
  id: string;
  name: string;
}

interface ChatMessage {
  id: string;
  name: string;
  text: string;
  to: string;
  ts: number;
  mine: boolean;
}

interface ChatSnapshot {
  id: string;
  name: string;
  port: number;
  online: boolean;
  peers: Peer[];
}

const MAX_ITEMS = 200;

const nameLabel = document.querySelector<HTMLElement>('#chat-name')!;
const stateLabel = document.querySelector<HTMLElement>('#chat-state')!;
const peersList = document.querySelector<HTMLUListElement>('#peers')!;
const log = document.querySelector<HTMLOListElement>('#log')!;
const compose = document.querySelector<HTMLFormElement>('#compose')!;
const toSelect = document.querySelector<HTMLSelectElement>('#to')!;
const textInput = document.querySelector<HTMLInputElement>('#text')!;
const sendButton = document.querySelector<HTMLButtonElement>('#compose button')!;
const settingsButton = document.querySelector<HTMLButtonElement>('#chat-settings')!;

let me: ChatSnapshot | null = null;

function timeLabel(ts: number): string {
  const date = ts > 0 ? new Date(ts) : new Date();
  return `${String(date.getHours()).padStart(2, '0')}:${String(date.getMinutes()).padStart(2, '0')}`;
}

function renderPeers(peers: Peer[]): void {
  peersList.replaceChildren();
  if (peers.length === 0) {
    const item = document.createElement('li');
    item.className = 'empty';
    item.textContent = '还没发现同事（同一网段、同一端口）';
    peersList.append(item);
  } else {
    for (const peer of peers) {
      const item = document.createElement('li');
      item.textContent = peer.name;
      peersList.append(item);
    }
  }

  // 收件人下拉里保留当前选择，避免刚选的同事因为一次刷新被重置。
  const selected = toSelect.value;
  toSelect.replaceChildren(new Option('所有人', ''));
  for (const peer of peers) toSelect.append(new Option(`发给 ${peer.name}`, peer.id));
  toSelect.value = peers.some((peer) => peer.id === selected) ? selected : '';
}

function appendMessage(message: ChatMessage): void {
  const item = document.createElement('li');
  if (message.mine) item.className = 'mine';
  const meta = document.createElement('span');
  meta.className = 'meta';
  const target = message.to ? (message.to === me?.id ? '（仅你可见）' : '') : '';
  meta.textContent = `${message.mine ? '我' : message.name} · ${timeLabel(message.ts)}${target}`;
  const body = document.createElement('span');
  body.className = 'body';
  body.textContent = message.text;
  item.append(meta, body);
  log.append(item);
  while (log.children.length > MAX_ITEMS) log.firstElementChild?.remove();
  log.scrollTop = log.scrollHeight;
}

function setState(snapshot: ChatSnapshot): void {
  me = snapshot;
  nameLabel.textContent = snapshot.name;
  stateLabel.textContent = snapshot.online
    ? `在线 · 端口 ${snapshot.port}`
    : '未就绪：端口被占用或无法监听';
  textInput.disabled = !snapshot.online;
  sendButton.disabled = !snapshot.online;
  renderPeers(snapshot.peers);
}

async function send(): Promise<void> {
  if (!tauri || !me?.online) return;
  const text = textInput.value.trim();
  if (!text) return;
  textInput.value = '';
  try {
    await tauri.core.invoke('chat_send', { text, to: toSelect.value || null });
  } catch (error) {
    stateLabel.textContent = typeof error === 'string' ? error : '发送失败';
  }
}

compose.addEventListener('submit', (event) => {
  event.preventDefault();
  void send();
});

settingsButton.addEventListener('click', () => {
  void tauri?.core.invoke('open_pet_settings').catch(console.error);
});

if (tauri) {
  const window = tauri.window.getCurrentWindow();
  void window.listen<Peer[]>('pet-chat-peers', ({ payload }) => {
    if (me) me.peers = payload;
    renderPeers(payload);
  });
  void window.listen<ChatMessage>('pet-chat-message', ({ payload }) => {
    appendMessage(payload);
  });
  tauri.core
    .invoke<ChatSnapshot>('chat_snapshot')
    .then(setState)
    .catch((error: unknown) => {
      stateLabel.textContent = '读取聊天状态失败';
      console.error(error);
    });
} else {
  nameLabel.textContent = '预览模式';
  stateLabel.textContent = '请从桌宠右键菜单打开「同事聊天」';
  textInput.disabled = true;
  sendButton.disabled = true;
}

textInput.focus();

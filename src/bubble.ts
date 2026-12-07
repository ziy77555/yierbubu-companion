// 桌宠头顶的对话气泡：提醒、报时、统计播报都走这里，
// 不用系统通知弹窗，避免打断正在写代码的人。
const HOLD_MS = 4_200;
const FADE_MS = 220;

let element: HTMLDivElement | null = null;
let hideTimer = 0;
let visibleUntil = 0;

function node(): HTMLDivElement | null {
  if (!element) element = document.querySelector<HTMLDivElement>('#pet-bubble');
  return element;
}

export function initBubble(): void {
  const bubble = node();
  if (!bubble) return;
  bubble.setAttribute('role', 'status');
  bubble.setAttribute('aria-live', 'polite');
}

export function bubbleBusy(now = Date.now()): boolean {
  return now < visibleUntil;
}

export function hideBubble(): void {
  window.clearTimeout(hideTimer);
  visibleUntil = 0;
  const bubble = node();
  if (!bubble) return;
  bubble.classList.remove('is-visible');
  window.setTimeout(() => {
    if (!bubble.classList.contains('is-visible')) bubble.textContent = '';
  }, FADE_MS);
}

/**
 * 说一句话。holdMs 为展示时长；busy 时不打断正在显示的长句，
 * 由调用方决定是排队还是丢弃。
 */
export function say(text: string, holdMs = HOLD_MS): void {
  const bubble = node();
  const message = text.trim();
  if (!bubble || !message) return;

  bubble.textContent = message;
  bubble.classList.add('is-visible');
  visibleUntil = Date.now() + holdMs;
  window.clearTimeout(hideTimer);
  hideTimer = window.setTimeout(hideBubble, holdMs);
}

/** 按优先级说话：正在显示更长的内容时不覆盖。 */
export function saySoon(text: string, holdMs = HOLD_MS): boolean {
  if (bubbleBusy() && holdMs <= HOLD_MS) return false;
  say(text, holdMs);
  return true;
}

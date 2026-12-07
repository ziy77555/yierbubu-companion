// 打字统计：按键次数、活跃时长、按小时分布。
// 只存本地 WebView 的 localStorage，不上传、不发网络。
const STORAGE_KEY = 'yierbubu.stats.v1';
const KEEP_DAYS = 30;
const ACTIVE_GAP_MS = 90_000;
const SAVE_INTERVAL_MS = 5_000;

interface DayStats {
  keys: number;
  activeMs: number;
  hours: number[];
}

interface StatsFile {
  days: Record<string, DayStats>;
  totalKeys: number;
  since: string;
}

function emptyDay(): DayStats {
  return { keys: 0, activeMs: 0, hours: new Array(24).fill(0) };
}

function dayKey(date: Date): string {
  const month = String(date.getMonth() + 1).padStart(2, '0');
  const day = String(date.getDate()).padStart(2, '0');
  return `${date.getFullYear()}-${month}-${day}`;
}

function read(): StatsFile {
  const fallback: StatsFile = { days: {}, totalKeys: 0, since: dayKey(new Date()) };
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return fallback;
    const parsed = JSON.parse(raw) as Partial<StatsFile>;
    const days: Record<string, DayStats> = {};
    for (const [key, value] of Object.entries(parsed.days ?? {})) {
      const hours = Array.isArray(value?.hours) ? value.hours.slice(0, 24) : [];
      while (hours.length < 24) hours.push(0);
      days[key] = {
        keys: Number(value?.keys) || 0,
        activeMs: Number(value?.activeMs) || 0,
        hours,
      };
    }
    return {
      days,
      totalKeys: Number(parsed.totalKeys) || 0,
      since: typeof parsed.since === 'string' ? parsed.since : fallback.since,
    };
  } catch {
    return fallback;
  }
}

let file = read();
let dirty = false;
let saveTimer = 0;
let lastActivityAt = 0;
let enabled = true;

function scheduleSave(): void {
  dirty = true;
  if (saveTimer) return;
  saveTimer = window.setTimeout(flushStats, SAVE_INTERVAL_MS);
}

export function flushStats(): void {
  window.clearTimeout(saveTimer);
  saveTimer = 0;
  if (!dirty) return;
  dirty = false;
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(file));
  } catch {
    // 存储被禁用时统计只在本次运行内有效，不影响桌宠其他功能。
  }
}

export function setStatsEnabled(value: boolean): void {
  enabled = value;
}

function today(now = new Date()): DayStats {
  const key = dayKey(now);
  const existing = file.days[key];
  if (existing) return existing;
  const created = emptyDay();
  file.days[key] = created;
  return created;
}

function prune(now = new Date()): void {
  const cutoff = now.getTime() - KEEP_DAYS * 86_400_000;
  for (const key of Object.keys(file.days)) {
    const [year, month, day] = key.split('-').map(Number);
    if (new Date(year, month - 1, day).getTime() < cutoff) delete file.days[key];
  }
}

let prunedOn = '';

export function recordKey(now = new Date()): void {
  if (!enabled) return;
  const current = dayKey(now);
  if (prunedOn !== current) {
    prunedOn = current;
    prune(now);
  }
  const day = today(now);
  day.keys += 1;
  day.hours[now.getHours()] += 1;
  file.totalKeys += 1;
  scheduleSave();
}

/** 记录一次键鼠活动，连续活动累计为「活跃时长」。 */
export function recordActivity(now = performance.now()): void {
  if (!enabled) return;
  const previous = lastActivityAt;
  lastActivityAt = now;
  if (previous === 0) return;
  const gap = now - previous;
  if (gap <= 0 || gap > ACTIVE_GAP_MS) return;
  today().activeMs += gap;
  scheduleSave();
}

export function resetActivityClock(): void {
  lastActivityAt = 0;
}

export function formatDuration(ms: number): string {
  const minutes = Math.round(ms / 60_000);
  if (minutes < 1) return '不到 1 分钟';
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  if (hours === 0) return `${rest} 分钟`;
  return rest === 0 ? `${hours} 小时` : `${hours} 小时 ${rest} 分`;
}

export interface StatsSummary {
  keys: number;
  activeMs: number;
  totalKeys: number;
  peakHour: number;
  weekKeys: number;
}

const weekday = ['日', '一', '二', '三', '四', '五', '六'];

export function summary(now = new Date()): StatsSummary {
  const day = today(now);
  let peakHour = -1;
  let peak = 0;
  day.hours.forEach((count, hour) => {
    if (count > peak) {
      peak = count;
      peakHour = hour;
    }
  });
  let weekKeys = 0;
  for (let offset = 0; offset < 7; offset += 1) {
    const date = new Date(now.getFullYear(), now.getMonth(), now.getDate() - offset);
    weekKeys += file.days[dayKey(date)]?.keys ?? 0;
  }
  return {
    keys: day.keys,
    activeMs: day.activeMs,
    totalKeys: file.totalKeys,
    peakHour,
    weekKeys,
  };
}

/** 「今日战报」一句话，给气泡播报用。 */
export function todayReport(now = new Date()): string {
  const data = summary(now);
  if (data.keys === 0) return '今天还没敲几下呢～';
  const peak = data.peakHour >= 0 ? `，最忙是 ${data.peakHour} 点` : '';
  const hour = now.getHours();
  const prefix = hour >= 18 ? '今天敲了' : '目前为止敲了';
  return `${prefix} ${data.keys.toLocaleString('zh-CN')} 下，活跃 ${formatDuration(data.activeMs)}${peak}。`;
}

/** 最近 7 天的按键数，供设置页画小柱状图。 */
export function recentDays(now = new Date()): { label: string; keys: number }[] {
  const rows: { label: string; keys: number }[] = [];
  for (let offset = 6; offset >= 0; offset -= 1) {
    const date = new Date(now.getFullYear(), now.getMonth(), now.getDate() - offset);
    rows.push({
      label: offset === 0 ? '今天' : `周${weekday[date.getDay()]}`,
      keys: file.days[dayKey(date)]?.keys ?? 0,
    });
  }
  return rows;
}

window.addEventListener('pagehide', flushStats);
document.addEventListener('visibilitychange', () => {
  if (document.hidden) flushStats();
});

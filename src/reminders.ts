import type { PetExtras } from './desktopApi';
import { saySoon } from './bubble';

export type ReminderKind = 'sedentary' | 'water' | 'focus' | 'break' | 'hour';

interface ReminderHooks {
  /** 提醒触发时通知外面（可用于触发桌宠动作）。 */
  onFire?: (kind: ReminderKind) => void;
}

const IDLE_RESET_MS = 5 * 60_000;
const GLOBAL_COOLDOWN_MS = 20_000;

export interface Reminders {
  update(extras: PetExtras, now?: number): void;
  /** 键鼠有动作时调用，用于久坐计时与番茄钟启动。 */
  noteActivity(now?: number): void;
  pause(): void;
  resume(): void;
  pomodoroPhase(): 'focus' | 'break' | 'off';
}

export function createReminders(hooks: ReminderHooks = {}): Reminders {
  let extras: PetExtras | null = null;
  let paused = false;
  let lastActivityAt = 0;
  let sitStartedAt = 0;
  let nextWaterAt = 0;
  let phase: 'focus' | 'break' | 'off' = 'off';
  let phaseEndsAt = 0;
  let lastFiredAt = 0;
  let lastHourChimed = -1;
  let timer = 0;

  function allowed(now: number): boolean {
    return !paused && !document.hidden && now - lastFiredAt > GLOBAL_COOLDOWN_MS;
  }

  function fire(kind: ReminderKind, text: string, now: number): void {
    if (!allowed(now)) return;
    if (!saySoon(text, kind === 'sedentary' || kind === 'break' ? 6_000 : 4_500)) return;
    lastFiredAt = now;
    hooks.onFire?.(kind);
  }

  function greeting(hour: number): string {
    if (hour < 6) return '这么晚还在敲键盘，注意身体呀。';
    if (hour < 11) return '上午好，今天也要稳稳地来。';
    if (hour < 14) return '中午了，先吃口饭再干活吧。';
    if (hour < 18) return '下午容易困，起来走两步提提神。';
    if (hour < 23) return '快收工了，记得把日报写了。';
    return '夜深了，早点休息哦。';
  }

  function resetSitting(now: number): void {
    sitStartedAt = now;
  }

  function startPomodoro(now: number): void {
    if (!extras || !extras.pomodoro) {
      phase = 'off';
      return;
    }
    if (phase === 'off') {
      phase = 'focus';
      phaseEndsAt = now + extras.pomodoroFocus * 60_000;
    }
  }

  function tick(): void {
    if (!extras || paused || document.hidden) return;
    const now = Date.now();

    // 久坐：连续活动满设定时长提醒一次，之后按同一间隔重复；离开座位 5 分钟自动重置。
    if (extras.sedentaryMinutes > 0) {
      if (lastActivityAt > 0 && now - lastActivityAt >= IDLE_RESET_MS) {
        resetSitting(now);
      } else if (sitStartedAt > 0 && now - sitStartedAt >= extras.sedentaryMinutes * 60_000) {
        fire('sedentary', `${extras.sedentaryMinutes} 分钟啦，站起来走两步、看一眼远处吧。`, now);
        sitStartedAt = now;
      }
    }

    // 喝水：固定节奏，不看活动。
    if (extras.hydrationMinutes > 0) {
      if (nextWaterAt === 0) nextWaterAt = now + extras.hydrationMinutes * 60_000;
      if (now >= nextWaterAt) {
        fire('water', '该喝口水了，杯子就在手边呢。', now);
        nextWaterAt = now + extras.hydrationMinutes * 60_000;
      }
    }

    // 番茄钟：专注 / 休息交替。
    if (extras.pomodoro) {
      const hadActivity = lastActivityAt > 0 && now - lastActivityAt < IDLE_RESET_MS;
      if (phase === 'off' && hadActivity) startPomodoro(now);
      if (phase !== 'off' && now >= phaseEndsAt) {
        if (phase === 'focus') {
          phase = 'break';
          phaseEndsAt = now + extras.pomodoroBreak * 60_000;
          fire('break', `专注 ${extras.pomodoroFocus} 分钟了，休息 ${extras.pomodoroBreak} 分钟吧。`, now);
        } else {
          phase = 'focus';
          phaseEndsAt = now + extras.pomodoroFocus * 60_000;
          fire('focus', '休息结束，我们继续。', now);
        }
      }
    } else {
      phase = 'off';
    }

    // 整点报时。
    if (extras.hourlyChime) {
      const date = new Date();
      if (date.getMinutes() === 0 && date.getHours() !== lastHourChimed) {
        lastHourChimed = date.getHours();
        fire('hour', `${date.getHours()} 点整，${greeting(date.getHours())}`, now);
      }
    }
  }

  function restart(): void {
    window.clearInterval(timer);
    timer = window.setInterval(tick, 1_000);
  }

  restart();

  return {
    update(next: PetExtras, now = Date.now()) {
      const previous = extras;
      extras = next;
      // 间隔被改动时重建计时，避免旧计时继续生效。
      if (!previous
        || previous.sedentaryMinutes !== next.sedentaryMinutes
        || previous.hydrationMinutes !== next.hydrationMinutes) {
        if (previous?.hydrationMinutes !== next.hydrationMinutes) nextWaterAt = 0;
        if (previous?.sedentaryMinutes !== next.sedentaryMinutes) {
          sitStartedAt = lastActivityAt > 0 ? now : 0;
        }
      }
      if (previous?.pomodoro !== next.pomodoro
        || previous?.pomodoroFocus !== next.pomodoroFocus
        || previous?.pomodoroBreak !== next.pomodoroBreak) {
        phase = 'off';
      }
      lastHourChimed = new Date().getHours();
    },
    noteActivity(now = Date.now()) {
      lastActivityAt = now;
      if (sitStartedAt === 0 || now - sitStartedAt >= IDLE_RESET_MS) resetSitting(now);
      if (extras?.pomodoro && phase === 'off') startPomodoro(now);
    },
    pause() {
      paused = true;
    },
    resume() {
      paused = false;
    },
    pomodoroPhase() {
      return phase;
    },
  };
}

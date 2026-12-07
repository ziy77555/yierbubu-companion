import type { Character } from './bearScene';

interface PetWindow {
  startDragging(): Promise<void>;
  listen<T>(event: string, callback: (event: { payload: T }) => void): Promise<() => void>;
}

export interface PetPreferences {
  character: Character;
  scale: number;
  opacity: number;
  alwaysOnTop: boolean;
  keyProjection: boolean;
  devicesFacePet: boolean;
}

// 陪伴类设置：提醒节奏、打字统计、昵称与台词、同事聊天。
export interface PetExtras {
  nickname: string;
  chatName: string;
  sedentaryMinutes: number;
  hydrationMinutes: number;
  pomodoro: boolean;
  pomodoroFocus: number;
  pomodoroBreak: number;
  hourlyChime: boolean;
  statsEnabled: boolean;
  chatPort: number;
  chatLan: boolean;
  quips: string[];
}

export const defaultExtras: PetExtras = {
  nickname: '',
  chatName: '',
  sedentaryMinutes: 50,
  hydrationMinutes: 60,
  pomodoro: false,
  pomodoroFocus: 25,
  pomodoroBreak: 5,
  hourlyChime: false,
  statsEnabled: true,
  chatPort: 45789,
  chatLan: true,
  quips: [],
};

export type PreferenceChange =
  | {
      [Name in keyof PetPreferences]: { kind: Name; value: PetPreferences[Name] };
    }[keyof PetPreferences]
  | { kind: 'autostart' | 'overFullscreen'; value: boolean };

export interface PetSettings {
  preferences: PetPreferences;
  extras: PetExtras;
  inputEnabled: boolean;
  autostart: boolean;
  gameMode?: boolean;
  macosInput?: MacosInputStatus;
  overFullscreen?: boolean;
}

export type MacosInputStatus = 'running' | 'paused' | 'needsPermission' | 'unavailable' | 'unsupported';

declare global {
  interface Window {
    __TAURI__?: {
      window: { getCurrentWindow(): PetWindow };
      core: { invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> };
    };
  }
}

export const tauri = window.__TAURI__;

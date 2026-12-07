import './settings.css';
import {
  defaultExtras, tauri, type MacosInputStatus, type PetExtras, type PetPreferences, type PetSettings, type PreferenceChange,
} from './desktopApi';

const form = document.querySelector<HTMLFormElement>('#settings')!;
const fields = document.querySelector<HTMLFieldSetElement>('#settings-fields')!;
const status = document.querySelector<HTMLParagraphElement>('#settings-status')!;
const ranges = (['scale', 'opacity'] as const).map((kind) => ({
  kind,
  input: document.querySelector<HTMLInputElement>(`#pet-${kind}`)!,
  output: document.querySelector<HTMLOutputElement>(`#${kind}-value`)!,
}));
const deviceDirection = document.querySelector<HTMLSelectElement>('#device-direction')!;
const gameMode = document.querySelector<HTMLElement>('#game-mode')!;
const gameModeAction = document.querySelector<HTMLButtonElement>('#game-mode-action')!;
const gameModeActive = document.querySelector<HTMLSpanElement>('#game-mode-active')!;
const gameModeStatus = document.querySelector<HTMLParagraphElement>('#game-mode-status')!;
const gameModeDialog = document.querySelector<HTMLDialogElement>('#game-mode-dialog')!;
const macosInput = document.querySelector<HTMLDivElement>('#macos-input')!;
const macosInputAction = document.querySelector<HTMLButtonElement>('#macos-input-action')!;
const macosInputStatus = document.querySelector<HTMLParagraphElement>('#macos-input-status')!;
const macosOverFullscreen = document.querySelector<HTMLDivElement>('#macos-over-fullscreen')!;
const macosInputLabels: Record<MacosInputStatus, { action?: string; detail: string }> = {
  running: { action: '暂停', detail: '桌宠可在后台响应键鼠。' },
  paused: { action: '恢复', detail: '全局键鼠同步已暂停。' },
  needsPermission: {
    action: '请求授权',
    detail: '请在系统设置的「隐私与安全性 → 输入监控」中允许 YIERBUBU。若系统提示，请重新打开应用。',
  },
  unavailable: { action: '重试', detail: '暂时无法开启键鼠同步，请重试或重新打开应用。' },
  unsupported: { detail: '全局键鼠同步需要 macOS 10.15 或更高版本。' },
};
let macosInputState: MacosInputStatus | undefined;
let macosInputUpdating = false;
let macosInputRefreshPending = false;
let saving = Promise.resolve();

// 陪伴区块的控件（昵称、提醒间隔、番茄钟、报时、统计、台词）
const companion = {
  nickname: form.elements.namedItem('nickname') as HTMLInputElement,
  sedentary: form.elements.namedItem('sedentaryMinutes') as HTMLSelectElement,
  hydration: form.elements.namedItem('hydrationMinutes') as HTMLSelectElement,
  pomodoro: form.elements.namedItem('pomodoro') as HTMLInputElement,
  focus: form.elements.namedItem('pomodoroFocus') as HTMLSelectElement,
  rest: form.elements.namedItem('pomodoroBreak') as HTMLSelectElement,
  chime: form.elements.namedItem('hourlyChime') as HTMLInputElement,
  stats: form.elements.namedItem('statsEnabled') as HTMLInputElement,
  quips: form.elements.namedItem('quips') as HTMLTextAreaElement,
};
const pomodoroTuning = document.querySelector<HTMLDivElement>('#pomodoro-tuning')!;
const companionInputs = new Set<Element>([
  companion.nickname, companion.sedentary, companion.hydration, companion.pomodoro,
  companion.focus, companion.rest, companion.chime, companion.stats, companion.quips,
]);
let extras: PetExtras = defaultExtras;
let extrasSaveTimer = 0;

function displayPercentage(input: HTMLInputElement, output: HTMLOutputElement): void {
  const label = `${input.value}%`;
  output.value = label;
  input.setAttribute('aria-valuetext', label);
}

function displayPreferences(preferences: PetPreferences, autostart: boolean, overFullscreen?: boolean): void {
  for (const { kind, input, output } of ranges) {
    input.value = String(preferences[kind]);
    displayPercentage(input, output);
  }
  deviceDirection.value = String(preferences.devicesFacePet);
  macosOverFullscreen.hidden = overFullscreen === undefined;
  for (const input of form.querySelectorAll<HTMLInputElement>('input[type="radio"], input[type="checkbox"]')) {
    if (input.name === 'autostart' || input.name === 'overFullscreen') {
      input.checked = (input.name === 'autostart' ? autostart : overFullscreen) === true;
      continue;
    }
    // 陪伴区块的开关由 displayCompanion 填充，这里跳过以免被当成外观偏好清空。
    if (companionInputs.has(input)) continue;
    const value = preferences[input.name as keyof PetPreferences];
    input.checked = input.type === 'radio' ? input.value === String(value) : value === true;
  }
}

function displayCompanion(next: PetExtras): void {
  extras = next;
  companion.nickname.value = next.nickname;
  setSelect(companion.sedentary, next.sedentaryMinutes);
  setSelect(companion.hydration, next.hydrationMinutes);
  companion.pomodoro.checked = next.pomodoro;
  setSelect(companion.focus, next.pomodoroFocus);
  setSelect(companion.rest, next.pomodoroBreak);
  companion.chime.checked = next.hourlyChime;
  companion.stats.checked = next.statsEnabled;
  companion.quips.value = next.quips.join('\n');
  pomodoroTuning.hidden = !next.pomodoro;
}

/** 选项里没有的值（比如手改过配置文件）就补一个选项，避免显示错位。 */
function setSelect(select: HTMLSelectElement, value: number): void {
  const text = String(value);
  if (![...select.options].some((option) => option.value === text)) {
    select.add(new Option(`${value} 分钟`, text));
  }
  select.value = text;
}

function collectCompanion(): PetExtras {
  return {
    ...extras,
    nickname: companion.nickname.value.trim().slice(0, 16),
    sedentaryMinutes: Number(companion.sedentary.value) || 0,
    hydrationMinutes: Number(companion.hydration.value) || 0,
    pomodoro: companion.pomodoro.checked,
    pomodoroFocus: Number(companion.focus.value) || 25,
    pomodoroBreak: Number(companion.rest.value) || 5,
    hourlyChime: companion.chime.checked,
    statsEnabled: companion.stats.checked,
    quips: companion.quips.value.split('\n').map((line) => line.trim()).filter(Boolean),
  };
}

async function saveCompanion(): Promise<void> {
  if (!tauri) return;
  extras = collectCompanion();
  pomodoroTuning.hidden = !extras.pomodoro;
  try {
    await tauri.core.invoke('set_extras', { extras });
    status.hidden = true;
  } catch (error) {
    showError('保存陪伴设置失败。', error);
  }
}

function scheduleCompanionSave(): void {
  window.clearTimeout(extrasSaveTimer);
  extrasSaveTimer = window.setTimeout(() => {
    saving = saving.then(saveCompanion);
  }, 400);
}

function showError(message: string, error?: unknown): void {
  if (error) console.error(message, error);
  status.textContent = message;
  status.hidden = false;
}

async function loadSettings(): Promise<void> {
  if (!tauri) {
    showError('请从桌宠打开设置。');
    return;
  }
  try {
    const { preferences, extras: loadedExtras, autostart, gameMode: gameModeEnabled, macosInput, overFullscreen } =
      await tauri.core.invoke<PetSettings>('get_pet_settings');
    displayPreferences(preferences, autostart, overFullscreen);
    displayCompanion(loadedExtras ?? defaultExtras);
    displayMacosInput(macosInput);
    gameMode.hidden = gameModeEnabled === undefined;
    gameModeAction.hidden = gameModeEnabled === true;
    gameModeActive.hidden = gameModeEnabled !== true;
    fields.disabled = false;
  } catch (error) {
    showError('读取设置失败。', error);
  }
}

gameModeAction.addEventListener('click', () => {
  gameModeStatus.textContent = '';
  gameModeDialog.showModal();
});

gameModeDialog.addEventListener('submit', async (event) => {
  if (!tauri || event.submitter?.getAttribute('value') !== 'restart') return;
  event.preventDefault();
  fields.disabled = true;
  gameModeDialog.close();
  gameModeStatus.textContent = '正在请求 Windows 管理员权限…';
  try {
    await saving;
    await tauri.core.invoke('restart_in_game_mode');
  } catch (error) {
    gameModeStatus.textContent = typeof error === 'string' ? error : '无法重启 YIERBUBU，请重试。';
    fields.disabled = false;
    gameModeAction.focus();
  }
});

function displayMacosInput(state: MacosInputStatus | undefined): void {
  macosInputState = state;
  macosInput.hidden = state === undefined;
  if (state === undefined) return;
  const { action, detail } = macosInputLabels[state];
  macosInputAction.hidden = action === undefined;
  macosInputAction.textContent = action ?? '';
  macosInputStatus.textContent = detail;
}

async function updateMacosInput(enabled?: boolean): Promise<void> {
  if (!tauri || macosInputState === undefined) return;
  const refreshing = enabled === undefined;
  if (macosInputUpdating) {
    if (refreshing) macosInputRefreshPending = true;
    return;
  }
  macosInputUpdating = true;
  macosInputAction.disabled = true;
  try {
    if (refreshing) {
      const settings = await tauri.core.invoke<PetSettings>('get_pet_settings');
      displayMacosInput(settings.macosInput);
    } else {
      displayMacosInput(await tauri.core.invoke<MacosInputStatus>('set_macos_input', { enabled }));
      status.hidden = true;
    }
  } catch (error) {
    showError(refreshing ? '读取键鼠同步状态失败。' : '更新键鼠同步状态失败。', error);
  } finally {
    macosInputUpdating = false;
    macosInputAction.disabled = false;
    if (macosInputRefreshPending) {
      macosInputRefreshPending = false;
      void updateMacosInput();
    }
  }
}

window.addEventListener('focus', () => {
  void updateMacosInput();
});

macosInputAction.addEventListener('click', () => {
  void updateMacosInput(macosInputState !== 'running');
});

function preferenceFor(input: EventTarget | null): PreferenceChange | undefined {
  if (input === deviceDirection) return { kind: 'devicesFacePet', value: deviceDirection.value === 'true' };
  if (!(input instanceof HTMLInputElement)) return;
  switch (input.name) {
    case 'character':
      return { kind: 'character', value: input.value === '布布' ? '布布' : '一二' };
    case 'alwaysOnTop':
      return { kind: 'alwaysOnTop', value: input.checked };
    case 'keyProjection':
      return { kind: 'keyProjection', value: input.checked };
    case 'autostart':
    case 'overFullscreen':
      return { kind: input.name, value: input.checked };
  }
}

async function savePreference(change: PreferenceChange): Promise<void> {
  try {
    await tauri?.core.invoke('set_pet_preference', { change });
    status.hidden = true;
  } catch (error) {
    showError('保存设置失败。', error);
  }
}

for (const { kind, input, output } of ranges) {
  let pending: number | undefined;
  let queued = false;
  input.addEventListener('input', () => {
    displayPercentage(input, output);
    pending = input.valueAsNumber;
    if (queued) return;
    queued = true;
    saving = saving.then(async () => {
      // 拖动快于设置更新时，跳过中间值，保留最后一次选择。
      while (pending !== undefined) {
        const value = pending;
        pending = undefined;
        await savePreference({ kind, value });
      }
      queued = false;
    });
  });
}

form.addEventListener('submit', (event) => event.preventDefault());
form.addEventListener('change', (event) => {
  const change = preferenceFor(event.target);
  if (!change) return;
  saving = saving.then(() => savePreference(change));
});
form.addEventListener('change', (event) => {
  if (event.target instanceof Element && companionInputs.has(event.target)) scheduleCompanionSave();
});
companion.quips.addEventListener('input', scheduleCompanionSave);
companion.nickname.addEventListener('input', scheduleCompanionSave);

void loadSettings();

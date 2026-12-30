import { tr, ui } from './locale.svelte';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export interface Term {
  language?: string;
  spoken: string;
  written: string;
}
export interface Prefs {
  favorites: string[];
  autoLanguages: string[];
  mixedLanguages: string[];
  sounds: boolean;
  glow: boolean;
  palette: string;
  onboarded: boolean;
  microphone: string;
  language: string;
  shortcut: string;
  hold: boolean;
  paste: boolean;
  history: boolean;
  cleanText: boolean;
  voiceLayout: boolean;
  autoStop: number;
  terms: Term[];
}
export interface Entry {
  original?: string | null;
  id: number;
  time: number;
  text: string;
  language: string;
  duration: number;
}
export interface Live {
  trial?: boolean;
  glow?: boolean;
  palette?: string;
  phase: 'loading' | 'failed' | 'idle' | 'starting' | 'recording' | 'importing' | 'finishing';
  total?: number;
  original?: string | null;
  text: string;
  seconds: number;
  note: string;
  level: number;
  external: boolean;
  serial: number;
}
export interface Snapshot {
  installed: Record<string, number>;
  prefs: Prefs;
  live: Live;
  selfTest: boolean;
  access: boolean;
  fullAccess: boolean;
  scoped: boolean;
  backup: boolean;
  autostart: boolean;
  shortcutError: string;
  wayland: boolean;
  platform: string;
}
export const initial: Live = {
  phase: 'loading',
  text: '',
  seconds: 0,
  level: 0,
  note: '',
  external: false,
  serial: 0,
};
export const shortcuts = ['Ctrl+Shift+Space', 'Alt+Shift+Space', 'Ctrl+Alt+D', 'Ctrl+Shift+F9'];
export const shortcutName = (s: string, mac: boolean) =>
  s
    .split('+')
    .map((k) => {
      if (k === 'Space') return tr('Пробел');
      if (k === 'Super') return mac ? '⌘' : 'Super';
      if (k === 'Alt' && mac) return 'Option';
      return k;
    })
    .join(' + ');
export const duration = (n: number) =>
  [Math.floor(n / 60), n % 60].map((t) => String(t).padStart(2, '0')).join(':');
export const clock = (time: number) =>
  new Date(time * 1000).toLocaleTimeString(ui.language, {
    hour: '2-digit',
    minute: '2-digit',
    hourCycle: 'h23',
  });
export const day = (time: number) => {
  const d = new Date(time * 1000),
    now = new Date();
  if (d.toDateString() === now.toDateString()) return tr('Сегодня');
  now.setDate(now.getDate() - 1);
  if (d.toDateString() === now.toDateString()) return tr('Вчера');
  return d.toLocaleDateString(ui.language, { month: 'long', day: 'numeric', year: 'numeric' });
};
export const snapshot = () => invoke<Snapshot>('snapshot');
export const subscribe = (cb: (s: Live) => void) => listen<Live>('session', (e) => cb(e.payload));
export const record = (cmd: string) => invoke('record', { cmd });

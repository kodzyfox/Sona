import { Channel, invoke } from '@tauri-apps/api/core';
import { tr, ui } from './locale.svelte';
import manifest from '../src-tauri/src/catalog.json';

export const packs = manifest.packs;
export const base = 'en-ru-uk';
export type Installed = Record<string, number>;
export function installPack(id: string, report: (n: number) => void) {
  const progress = new Channel<number>();
  progress.onmessage = report;
  return invoke<Installed>('install_pack', { id, progress });
}
const names = new Intl.DisplayNames('ru', { type: 'language' });
const english = new Intl.DisplayNames('en', { type: 'language' });
const variants: Record<string, string> = {
  'no-Bokmål': 'Букмол',
  'no-Nynorsk': 'Нюнорск',
  'ku-Kurmanji': 'Курманджи',
  'ku-Sorani': 'Сорани',
  'zh-Hans': 'упрощённый',
  'zh-Hant': 'традиционный',
  'uz-Latn': 'латиница',
  'uz-Latin-Russian': 'латиница + русский',
  'uz-Cyrl': 'кириллица',
  sr_latn: 'латиница',
  'ja-Hira': 'хирагана',
  'ja-Kana': 'катакана',
  'hi-Deva': 'деванагари',
  'mr-Deva': 'деванагари',
  'ar-EG': 'Египет',
  'ar-Levantine': 'Левант',
  'ar-Gulf': 'Персидский залив',
  'ar-IQ': 'Ирак',
  'ar-MA': 'Марокко',
  'ar-DZ': 'Алжир',
  'ar-TN': 'Тунис',
  'ar-LY': 'Ливия',
  'ar-SD': 'Судан',
  'ar-YE': 'Йемен',
  'ar-MR': 'Мавритания',
};
export const family = (code: string) => (code.startsWith('ku-') ? code : code.split(/[-_]/)[0]);
const lang = (code: string) => code.split(/[-_]/)[0];
export const codes = [...new Set(packs.flatMap((p) => p.codes))];
const label = (code: string) => {
  const v = names.of(lang(code)) || code;
  return v.charAt(0).toUpperCase() + v.slice(1);
};
export const russian = Object.fromEntries(codes.map((c) => [c, label(c)]));
function localized(code: string) {
  if (ui.language === 'ru') return russian[code];
  const name = english.of(lang(code)) || code;
  return name.charAt(0).toUpperCase() + name.slice(1);
}
export const languages: Record<string, string> = Object.defineProperties(
  {
    get mixed() {
      return tr('Несколько языков');
    },
    get auto() {
      return tr('Автоопределение');
    },
  },
  Object.fromEntries(
    codes.map((c) => [
      c,
      {
        enumerable: true,
        get() {
          if (c === 'en') return 'English';
          if (c === 'uk') return tr('Українська');
          return localized(c) + (variants[c] ? ' · ' + tr(variants[c]) : '');
        },
      },
    ]),
  ),
);
const native = (code: string) => {
  try {
    return new Intl.DisplayNames(lang(code), { type: 'language' }).of(lang(code)) || '';
  } catch {
    return '';
  }
};
const searchNames = Object.fromEntries(
  codes.map((c) => [
    c,
    [c, native(c), russian[c], languages[c], english.of(lang(c))].join(' ').toLowerCase(),
  ]),
);
export const matches = (code: string, q: string) => searchNames[code]?.includes(q);
export function installedCodes(files: Installed) {
  const extra = packs
    .filter((p) => files[p.id])
    .flatMap((p) => p.codes)
    .sort((a, b) => languages[a].localeCompare(languages[b], ui.language));
  return [...new Set(['ru', 'en', 'uk', ...extra])];
}
// TinyLID selects the first spelling in model order for each spoken language.
export const defaults = (list: string[]) =>
  list.filter((c) => codes.find((x) => list.includes(x) && family(x) === family(c)) === c);
export function title(id: string, items: string[]) {
  const labels = [...new Set(items.filter((c) => c !== 'en' || id === base).map(localized))];
  return labels.join(', ') + (id === 'en-fa' ? ' + English' : '');
}
export function details(id: string, items: string[]) {
  const variants =
    items.filter((c) => c !== 'en').length -
    new Set(items.filter((c) => c !== 'en').map(localized)).size;
  if (variants > 0) {
    const number = items.filter((c) => c !== 'en').length;
    return (
      number +
      ' ' +
      (number < 5 ? tr('варианта') : tr('вариантов')) +
      ' · ' +
      items
        .filter((c) => c !== 'en')
        .map((c) => languages[c].split(' · ').at(-1))
        .join(', ')
    );
  }
  if (id === base) return tr('Входит в Sona');
  if (id === 'en-fa') return tr('Альтернативная модель для персидского');
  if (items.includes('en')) return tr('Также поддерживает английский');
  return '';
}

import english from './en.json';

const key = 'sona.uiLanguage';
function readLanguage() {
  return localStorage.getItem(key) === 'ru' ? 'ru' : 'en';
}
export const ui = $state({ language: readLanguage() });
function sync() {
  ui.language = readLanguage();
  document.documentElement.lang = ui.language;
}
sync();
window.addEventListener('storage', (event) => {
  if (event.key === key || event.key === null) sync();
});
export function chooseLanguage(language: string) {
  localStorage.setItem(key, language);
  sync();
}
// Older versions used Russian without storing a language until the user changed it.
export function initializeLanguage(onboarded: boolean) {
  if (localStorage.getItem(key) === null) chooseLanguage(onboarded ? 'ru' : 'en');
}
const translations: Record<string, string> = english;
const prefixes = Object.keys(english).filter((key) => key.endsWith(' ') || key.endsWith('('));
export function tr(text: string): string {
  if (ui.language !== 'en' || !text) return text;
  if (Object.hasOwn(english, text)) return translations[text];
  const prefix = prefixes.find((key) => text.startsWith(key));
  return prefix ? translations[prefix] + text.slice(prefix.length) : text;
}

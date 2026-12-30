import { tr } from './locale.svelte';
export const palettes = [
  {
    id: 'coral',
    get name() {
      return tr('Графит и коралл');
    },
    canvas: '#101114',
    panel: '#1D1E24',
    accent: '#FF805C',
    secondary: '#BD9AFF',
  },
  {
    id: 'ice',
    get name() {
      return tr('Полночь и лёд');
    },
    canvas: '#0B1120',
    panel: '#162137',
    accent: '#78D8FF',
    secondary: '#909BFF',
  },
  {
    id: 'mint',
    get name() {
      return tr('Чернила и мята');
    },
    canvas: '#0C1415',
    panel: '#182526',
    accent: '#61E1B7',
    secondary: '#8EDBFA',
  },
  {
    id: 'lavender',
    get name() {
      return tr('Сланец и лаванда');
    },
    canvas: '#121219',
    panel: '#21212E',
    accent: '#B9A1FF',
    secondary: '#F1A8DD',
  },
  {
    id: 'apricot',
    get name() {
      return tr('Эспрессо и абрикос');
    },
    canvas: '#181210',
    panel: '#2A201D',
    accent: '#FFB07C',
    secondary: '#FFD78B',
  },
  {
    id: 'platinum',
    get name() {
      return tr('Уголь и платина');
    },
    canvas: '#101010',
    panel: '#202020',
    accent: '#E5E5E5',
    secondary: '#A9B2C1',
  },
  {
    id: 'rose',
    get name() {
      return tr('Слива и роза');
    },
    canvas: '#190F1B',
    panel: '#2C1C30',
    accent: '#FF93BB',
    secondary: '#D6A0FF',
  },
  {
    id: 'sage',
    get name() {
      return tr('Хвоя и шалфей');
    },
    canvas: '#101713',
    panel: '#1E2922',
    accent: '#AFD7A6',
    secondary: '#E2D299',
  },
  {
    id: 'lime',
    get name() {
      return tr('Базальт и лайм');
    },
    canvas: '#111410',
    panel: '#20241E',
    accent: '#C4F56A',
    secondary: '#74E6AD',
  },
  {
    id: 'sun',
    get name() {
      return tr('Индиго и солнце');
    },
    canvas: '#111326',
    panel: '#202442',
    accent: '#FFD369',
    secondary: '#FFA581',
  },
];
export type Palette = (typeof palettes)[number];
export function paletteFor(id?: string) {
  return palettes.find((p) => p.id === id) ?? palettes[0];
}
export function applyPalette(p: Palette) {
  const style = document.documentElement.style;
  style.setProperty('--canvas', p.canvas);
  style.setProperty('--panel', p.panel);
  style.setProperty('--accent', p.accent);
  style.setProperty('--secondary', p.secondary);
}

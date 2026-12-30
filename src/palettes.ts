export const palettes = [
  {
    id: 'coral',
    name: 'Графит и коралл',
    canvas: '#101114',
    panel: '#1D1E24',
    accent: '#FF805C',
    secondary: '#BD9AFF',
  },
  {
    id: 'ice',
    name: 'Полночь и лёд',
    canvas: '#0B1120',
    panel: '#162137',
    accent: '#78D8FF',
    secondary: '#909BFF',
  },
  {
    id: 'mint',
    name: 'Чернила и мята',
    canvas: '#0C1415',
    panel: '#182526',
    accent: '#61E1B7',
    secondary: '#8EDBFA',
  },
  {
    id: 'lavender',
    name: 'Сланец и лаванда',
    canvas: '#121219',
    panel: '#21212E',
    accent: '#B9A1FF',
    secondary: '#F1A8DD',
  },
  {
    id: 'apricot',
    name: 'Эспрессо и абрикос',
    canvas: '#181210',
    panel: '#2A201D',
    accent: '#FFB07C',
    secondary: '#FFD78B',
  },
  {
    id: 'platinum',
    name: 'Уголь и платина',
    canvas: '#101010',
    panel: '#202020',
    accent: '#E5E5E5',
    secondary: '#A9B2C1',
  },
  {
    id: 'rose',
    name: 'Слива и роза',
    canvas: '#190F1B',
    panel: '#2C1C30',
    accent: '#FF93BB',
    secondary: '#D6A0FF',
  },
  {
    id: 'sage',
    name: 'Хвоя и шалфей',
    canvas: '#101713',
    panel: '#1E2922',
    accent: '#AFD7A6',
    secondary: '#E2D299',
  },
  {
    id: 'lime',
    name: 'Базальт и лайм',
    canvas: '#111410',
    panel: '#20241E',
    accent: '#C4F56A',
    secondary: '#74E6AD',
  },
  {
    id: 'sun',
    name: 'Индиго и солнце',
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

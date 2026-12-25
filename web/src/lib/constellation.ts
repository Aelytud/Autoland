import { ASCII_STYLES, type AsciiStyle, type AsciiStyleId } from '@aelytud/kronos-ui';
import { PHOTOS, type Background, type Photo } from './home.js';

function register(style: AsciiStyle): AsciiStyleId {
  const id = style.id as AsciiStyleId;
  if (!ASCII_STYLES.some(s => s.id === id)) ASCII_STYLES.push({ ...style, id });
  return id;
}

export const horizon = register({
  id: 'portal-horizon', name: 'Horizon', idea: 'A drifting field of luminous particles in perspective.',
  frame(put, cols, rows, t) {
    for (let i = 0; i < 22; i++) {
      const z = ((i + t * 0.48) % 22) / 22;
      const span = 0.34 + z * 0.86;
      for (let j = -cols; j <= cols; j += 2) {
        const x = cols / 2 + j * span;
        const wave = Math.sin(j * 0.063 + t * 0.36 + z * 4) + Math.cos(j * 0.031 - z * 6);
        const y = rows * (0.19 + 0.88 * z * z + wave * 0.09);
        const light = (0.25 + z * 0.55) * Math.min(1, z * 8);
        put(x, y, j % 16 === 0 ? '+' : z > 0.7 ? ':' : '.', light);
      }
    }
  }
});

const ART_NAMES: Record<string, string> = { grain: 'Fine grain', weather: 'Weather chart', hexdump: 'Hex dump', contours: 'Contours', wind: 'Wind', hill: 'Hill', sand: 'Sand' };
export const ARTS: { id: AsciiStyleId; label: string }[] = ASCII_STYLES.map((s) => ({ id: s.id, label: ART_NAMES[s.id] ?? s.name }));

const today = () => Math.floor((Date.now() - new Date().getTimezoneOffset() * 60_000) / 86_400_000);
/** What is on show today. */
export const photoOf = (b: Background): Photo => (b.daily ? PHOTOS[today() % PHOTOS.length]! : b.photo);
export const artOf = (b: Background): AsciiStyleId => (b.daily ? ARTS[today() % ARTS.length]!.id : (ARTS.find((a) => a.id === b.art)?.id ?? 'contours'));

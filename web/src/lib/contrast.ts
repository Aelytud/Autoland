/*
 * Keeps text readable on whatever lies behind it: how much of a veil a picture needs so that white
 * or black text has a contrast of about 4.5 to 1 on it. Brightness is 0 (black) to 1 (white).
 */

/** The brightest ground on which white text still reads, and the darkest one for black text. */
const FOR_WHITE = 0.46;
const FOR_BLACK = 0.56;

export function brightness(hex: string): number {
  const n = Number.parseInt(hex.slice(1), 16);
  return (0.299 * ((n >> 16) & 255) + 0.587 * ((n >> 8) & 255) + 0.114 * (n & 255)) / 255;
}

export interface Veil {
  /** White text on a dark veil, or black text on a light one. */
  isDark: boolean;
  /** 0..1, how dense the veil is. */
  alpha: number;
}

/** `wish` is the dimming the person chose, 0..1; it only ever gets more. */
export function veilFor(darkest: number, brightest: number, wish: number, wantsDark = (darkest + brightest) / 2 < 0.55): Veil {
  const needed = wantsDark ? 1 - FOR_WHITE / Math.max(brightest, FOR_WHITE) : (FOR_BLACK - Math.min(darkest, FOR_BLACK)) / (1 - Math.min(darkest, FOR_BLACK));
  return { isDark: wantsDark, alpha: Math.min(1, Math.max(needed, wish)) };
}

/** The same behind a whole page: how much of the colour of the theme lies over the picture. */
export function pageVeil(isLight: boolean, darkest: number, brightest: number, wish: number): number {
  const needed = isLight ? (0.8 - Math.min(darkest, 0.8)) / (0.94 - Math.min(darkest, 0.8)) : (Math.max(brightest, 0.2) - 0.2) / (Math.max(brightest, 0.2) - 0.05);
  return Math.min(1, Math.max(needed, wish));
}

/** Brightness of the darker and the lighter parts of some RGBA pixels: one of ten lies outside on each side. */
export function brightnessOf(pixels: ArrayLike<number>): [dark: number, light: number] {
  const all: number[] = [];
  for (let i = 0; i + 3 < pixels.length; i += 4) all.push((0.299 * pixels[i]! + 0.587 * pixels[i + 1]! + 0.114 * pixels[i + 2]!) / 255);
  all.sort((a, b) => a - b);
  return [all[Math.floor(all.length * 0.1)] ?? 0, all[Math.floor(all.length * 0.9)] ?? 1];
}

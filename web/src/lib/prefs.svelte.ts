// How this person likes their start page. Kept in the browser: it is a matter of taste,
// not something an admin manages.

export type Wallpaper = 'none' | 'forest' | 'peaks' | 'ocean' | 'stars' | 'custom';
const KNOWN: readonly unknown[] = ['none', 'forest', 'peaks', 'ocean', 'stars', 'custom'];

export interface Prefs {
  wallpaper: Wallpaper;
  /** A picture the person chose, scaled down, as a data URL. */
  customImage: string | null;
  showWhere: boolean;
  showStatus: boolean;
  showQuick: boolean;
  showAdmin: boolean;
  /** Explicit user density override; `null` follows `settings.portal.defaultDensity`. */
  compact: boolean | null;
  hidden: string[];
  /** Where apps open: a new tab (default) or this one. */
  openIn: 'new' | 'same';
}

const KEY = 'autoland:prefs';
const DEFAULTS: Prefs = { wallpaper: 'forest', customImage: null, showWhere: true, showStatus: true, showQuick: true, showAdmin: true, compact: null, hidden: [], openIn: 'new' };

function read(): Prefs {
  try {
    const parsed = JSON.parse(localStorage.getItem(KEY) ?? '{}') as Partial<Prefs>;
    return {
      ...DEFAULTS,
      ...parsed,
      wallpaper: parsed.wallpaper && KNOWN.includes(parsed.wallpaper) ? parsed.wallpaper : DEFAULTS.wallpaper,
      compact: typeof parsed.compact === 'boolean' ? parsed.compact : null,
      hidden: Array.isArray(parsed.hidden) ? parsed.hidden.filter((h): h is string => typeof h === 'string') : [],
      openIn: parsed.openIn === 'same' ? 'same' : 'new'
    };
  } catch {
    return { ...DEFAULTS };
  }
}

export const prefs = $state<Prefs>(typeof localStorage === 'undefined' ? { ...DEFAULTS } : read());

export function savePrefs(patch: Partial<Prefs>): void {
  Object.assign(prefs, patch);
  try {
    localStorage.setItem(KEY, JSON.stringify(prefs));
  } catch {
    // A picture too large for storage: keep it for this visit only.
  }
}

export function resetPrefs(): void {
  savePrefs({ ...DEFAULTS, hidden: [] });
}

/** Scales a chosen picture to at most 1920 px wide so it fits in browser storage. */
export async function pictureToDataUrl(file: File): Promise<string> {
  const bitmap = await createImageBitmap(file);
  const scale = Math.min(1, 1920 / bitmap.width);
  const canvas = document.createElement('canvas');
  canvas.width = Math.round(bitmap.width * scale);
  canvas.height = Math.round(bitmap.height * scale);
  canvas.getContext('2d')?.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
  return canvas.toDataURL('image/jpeg', 0.82);
}

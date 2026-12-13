// How this person likes their start page. Kept in the browser: it is a matter of taste,
// not something an admin manages.

export type Wallpaper = 'none' | 'meadow' | 'lake' | 'dusk' | 'forest' | 'custom';

export interface Prefs {
  wallpaper: Wallpaper;
  /** A picture the person chose, scaled down, as a data URL. */
  customImage: string | null;
  showWhere: boolean;
  showStatus: boolean;
  showQuick: boolean;
  showAdmin: boolean;
  compact: boolean;
  hidden: string[];
}

const KEY = 'autoland:prefs';
const DEFAULTS: Prefs = { wallpaper: 'meadow', customImage: null, showWhere: true, showStatus: true, showQuick: true, showAdmin: true, compact: false, hidden: [] };

function read(): Prefs {
  try {
    return { ...DEFAULTS, ...(JSON.parse(localStorage.getItem(KEY) ?? '{}') as Partial<Prefs>) };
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

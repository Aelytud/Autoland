// The start page of this person. The server keeps it, so every device shows the same page; the
// copy in the browser makes the first paint right and stands in when the server is out of reach.
import { errorMessage, pushToast } from '@aelytud/kronos-ui';
import { portalApi } from '$lib/api/portal.js';
import { clean, defaults, layOut, mapPictures, type Home, type Widget } from '$lib/home.js';

const KEY = 'autoland:home';
const OWNER_KEY = 'autoland:home:owner';
/** Set while the copy here holds something the server has not got yet. */
const WAITING_KEY = 'autoland:home:waiting';
/** Where version 1 kept its choices, and its logos. */
const OLD_KEY = 'autoland:prefs';
const OLD_ICONS_KEY = 'autoland:icons';

const store = typeof localStorage === 'undefined' ? null : localStorage;

function read(key: string): unknown {
  try {
    return JSON.parse(store?.getItem(key) ?? 'null');
  } catch {
    return null;
  }
}
function write(key: string, value: string | null): void {
  try {
    if (value === null) store?.removeItem(key);
    else store?.setItem(key, value);
  } catch {
    // No room or no storage: the server still has it.
  }
}

function old(): Record<string, unknown> | null {
  const page = read(OLD_KEY) as Record<string, unknown> | null;
  const icons = read(OLD_ICONS_KEY);
  return page || icons ? { ...page, icons } : null;
}

/** Favorites were kept per device and person. */
function oldPins(person: string): string[] {
  const { pinnedIds } = (read(`autoland:portal:prefs:${person}`) ?? {}) as { pinnedIds?: unknown };
  return Array.isArray(pinnedIds) ? pinnedIds.filter((s): s is string => typeof s === 'string') : [];
}

export const home = $state<Home>(clean(read(KEY) ?? old()));

// --- Saving ---------------------------------------------------------------------------------

let timer: ReturnType<typeof setTimeout> | undefined;
let isKnown = false;
let isSaving = false;
let hasWarned = false;

/** What the page tells about saving. */
export const saving = $state<{ failed: boolean }>({ failed: false });

function keep(): void {
  write(KEY, JSON.stringify(home));
  write(WAITING_KEY, '1');
}

async function upload(): Promise<void> {
  clearTimeout(timer);
  timer = undefined;
  if (isSaving) {
    timer = setTimeout(() => void upload(), 300);
    return;
  }
  isSaving = true;
  try {
    await portalApi.saveHome($state.snapshot(home));
    if (!timer) write(WAITING_KEY, null);
    write(OLD_KEY, null);
    write(OLD_ICONS_KEY, null);
    hasWarned = false;
    saving.failed = false;
  } catch (e) {
    saving.failed = true;
    if (!hasWarned) pushToast({ title: 'Your page is not saved on the server', description: `${errorMessage(e)} This device keeps your changes and tries again.`, tone: 'warning' });
    hasWarned = true;
  } finally {
    isSaving = false;
  }
}

function saveSoon(): void {
  keep();
  if (!isKnown) return;
  clearTimeout(timer);
  timer = setTimeout(() => void upload(), 700);
}

/** Saves right away what waits, when the page is closed or put away. */
export function flushHome(): void {
  if (timer) void upload();
}

/** Takes over the page as the server knows it. A page that only this browser knows moves there. */
export async function syncHome(person: string): Promise<void> {
  const owner = store?.getItem(OWNER_KEY);
  // Someone else used this browser before.
  if (owner && owner !== person) {
    for (const key of [KEY, WAITING_KEY, OLD_KEY, OLD_ICONS_KEY]) write(key, null);
    Object.assign(home, defaults());
    past.length = 0;
    future.length = 0;
  }
  write(OWNER_KEY, person);
  try {
    const { home: theirs } = await portalApi.getHome();
    const isWaiting = store?.getItem(WAITING_KEY) === '1';
    isKnown = true;
    if (theirs && !isWaiting) {
      Object.assign(home, clean(theirs));
      write(KEY, JSON.stringify(home));
    } else {
      const pins = theirs ? [] : oldPins(person);
      if (pins.length && !home.pins.length) home.pins = pins;
      // A server that lost the page gets it back from here.
      if (!isWaiting && !pins.length && !old() && !read(KEY)) return;
      await uploadPictures();
      saveSoon();
    }
  } catch {
    // The copy in the browser has to do; nothing is written over what the server may have.
  }
}

/** After a while in the background another device may have changed the page. */
export async function refreshHome(): Promise<void> {
  if (!isKnown || timer || isSaving) return;
  if (store?.getItem(WAITING_KEY) === '1') return void upload();
  try {
    const { home: theirs } = await portalApi.getHome();
    if (!theirs || timer || isSaving) return;
    const next = clean(theirs);
    if (JSON.stringify(next) !== JSON.stringify(home)) Object.assign(home, next);
    write(KEY, JSON.stringify(home));
  } catch {
    // Next time.
  }
}

// --- Changing, and taking back -----------------------------------------------------------------

interface Step {
  before: Partial<Home>;
  after: Partial<Home>;
  tag: string;
  time: number;
}
const MAX_STEPS = 50;
const past: Step[] = [];
const future: Step[] = [];
/** Counts every change of the two lists, which are not reactive themselves. */
let steps = $state(0);

export const history = {
  get canUndo() {
    return steps >= 0 && past.length > 0;
  },
  get canRedo() {
    return steps >= 0 && future.length > 0;
  }
};

function put(patch: Partial<Home>): void {
  Object.assign(home, structuredClone(patch));
  steps++;
  saveSoon();
}

/**
 * Changes the look or the layout of the page, with a step for undo. Changes with the same tag right
 * after each other, such as a slider that is dragged, are one step.
 */
export function change(patch: Partial<Home>, tag = ''): void {
  const next = $state.snapshot(patch) as Partial<Home>;
  const before = Object.fromEntries(Object.keys(next).map((k) => [k, $state.snapshot(home[k as keyof Home])])) as Partial<Home>;
  if (JSON.stringify(before) === JSON.stringify(next)) return;
  const last = past.at(-1);
  if (tag && last?.tag === tag && Date.now() - last.time < 1500) {
    last.after = next;
    last.time = Date.now();
  } else {
    past.push({ before, after: next, tag, time: Date.now() });
    if (past.length > MAX_STEPS) past.shift();
  }
  future.length = 0;
  put(next);
}

export function undo(): void {
  const step = past.pop();
  if (!step) return;
  future.push(step);
  put(step.before);
}
export function redo(): void {
  const step = future.pop();
  if (!step) return;
  past.push(step);
  put(step.after);
}
/** What was changed before is no longer a step back from here. */
export function forgetSteps(): void {
  past.length = 0;
  future.length = 0;
  steps++;
}

/** What someone writes or ticks off inside a widget is content, not a step in the layout. */
export function setContent(id: string, config: Record<string, unknown>): void {
  home.widgets = home.widgets.map((w) => (w.id === id ? { ...w, config } : w));
  saveSoon();
}
export function setPins(pins: string[]): void {
  home.pins = pins;
  saveSoon();
}
export function setIcons(icons: Record<string, string>): void {
  home.icons = icons;
  saveSoon();
}

export const newId = (kind: string): string => `${kind}-${Date.now().toString(36)}${Math.floor(Math.random() * 1296).toString(36)}`;

/** Behind the original, so that the copy is easy to find. */
export function duplicateWidget(id: string): Widget | null {
  const list = $state.snapshot(home.widgets) as Widget[];
  const at = list.findIndex((w) => w.id === id);
  if (at < 0) return null;
  const { order: _, ...original } = structuredClone(list[at]!);
  // With the same place it moves right under the original.
  const copy = { ...original, id: newId(original.kind) };
  change({ widgets: [...list.slice(0, at + 1), copy, ...list.slice(at + 1)] });
  return copy;
}

/** Back to how a new page looks. Favorites, logos and what widgets hold stay. */
export function resetLook(): void {
  const { widgets: _, pins: _p, icons: _i, sections, ...look } = defaults();
  const own = home.sections.filter((s) => s.id.startsWith('own-'));
  const plain = <T extends { order?: number }>(list: T[]) => list.map(({ order: _o, ...x }) => x as T);
  change({ ...look, ...layOut(sections.flatMap((s) => (s.id === 'admin' ? [...plain(own), s] : [s])), plain(home.widgets)) });
}

// --- Pictures ------------------------------------------------------------------------------------

/** What an `<img>` can load. */
export const pictureUrl = (value: string | null | undefined): string | null => (value?.startsWith('own:') ? `/api/v1/home/pictures/${value.slice(4)}` : value || null);

/** Scales a picture down until it is small enough to keep. */
async function shrink(file: Blob, maxWidth: number, maxBytes: number): Promise<Blob> {
  const bitmap = await createImageBitmap(file);
  const type = file.type === 'image/png' ? 'image/webp' : 'image/jpeg';
  for (let width = Math.min(maxWidth, bitmap.width), quality = 0.86; ; width *= 0.8, quality = Math.max(0.6, quality - 0.06)) {
    const canvas = document.createElement('canvas');
    canvas.width = Math.max(1, Math.round(width));
    canvas.height = Math.max(1, Math.round((bitmap.height * width) / bitmap.width));
    canvas.getContext('2d')?.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
    const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done, type, quality));
    if (!blob) throw new Error('This picture cannot be read.');
    if (blob.size <= maxBytes || width < 200) return blob;
  }
}

/** Keeps a chosen file on the server and answers with what to store in the document. */
export async function keepPicture(file: Blob, maxWidth = 2560): Promise<string> {
  let small: Blob;
  try {
    small = await shrink(file, maxWidth, 1_500_000);
  } catch {
    throw new Error('That file could not be read as a picture.');
  }
  return `own:${await portalApi.addPicture(small)}`;
}

const toBlob = async (url: string) => (await fetch(url)).blob();
function toDataUrl(blob: Blob): Promise<string> {
  return new Promise((done, fail) => {
    const reader = new FileReader();
    reader.onload = () => done(String(reader.result));
    reader.onerror = () => fail(new Error('That file could not be read.'));
    reader.readAsDataURL(blob);
  });
}

async function exchange(page: Home, wants: (value: string) => boolean, change: (value: string) => Promise<string | null>): Promise<Home> {
  const found = new Set<string>();
  mapPictures(page, (v) => (found.add(v), v));
  const changed = new Map<string, string | null>();
  for (const value of found) if (wants(value)) changed.set(value, await change(value));
  return mapPictures(page, (v) => (changed.has(v) ? changed.get(v)! : v));
}
const isInline = (v: string) => v.startsWith('data:');
/** `data:` cannot be fetched under the content security policy, so it is read by hand. */
function fromDataUrl(url: string): Blob {
  const [head = '', body = ''] = url.split(',');
  return new Blob([Uint8Array.from(atob(body), (c) => c.charCodeAt(0))], { type: head.slice(5).split(';')[0] });
}

/** Pictures that sit in the document itself move to the server. */
async function uploadPictures(): Promise<void> {
  try {
    const page = await exchange($state.snapshot(home) as Home, isInline, (v) => keepPicture(fromDataUrl(v)));
    Object.assign(home, page);
  } catch {
    // They stay in the document until the next visit.
  }
}

/** The whole page as a file, own pictures included. */
export async function exportHome(): Promise<Blob> {
  const page = await exchange(
    $state.snapshot(home) as Home,
    (v) => v.startsWith('own:'),
    async (v) => {
      const blob = await toBlob(pictureUrl(v)!);
      return blob.type.startsWith('image/') ? toDataUrl(blob) : null;
    }
  );
  return new Blob([JSON.stringify({ app: 'autoland', ...page }, null, 2)], { type: 'application/json' });
}

export async function importHome(file: File): Promise<void> {
  if (file.size > 60_000_000) throw new Error('This file is too large.');
  let raw: unknown;
  try {
    raw = JSON.parse(await file.text());
  } catch {
    raw = null;
  }
  const isPage = typeof raw === 'object' && raw !== null && (raw as { app?: unknown }).app === 'autoland';
  if (!isPage) throw new Error('This is no page from Autoland.');
  // Pictures that belong to another account cannot be read from here.
  const page = await exchange(clean(raw), isInline, (v) => keepPicture(fromDataUrl(v)));
  const { version: _, ...rest } = page;
  change(rest);
}

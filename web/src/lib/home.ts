/*
 * The start page of one person as a document: what it holds, how it begins, and how a document
 * from an older version or from a file becomes a valid one. Plain functions without the browser,
 * so `npm test` can check them.
 */

export const PHOTOS = ['forest', 'peaks', 'ocean', 'stars'] as const;
export type Photo = (typeof PHOTOS)[number];

/** What an own color of the drawing and a second color of the background start with. */
export const FIRST_INK = '#4797ff';
export const SECOND_COLOR = '#7a4b63';

export interface Background {
  source: 'none' | 'photo' | 'custom' | 'art' | 'color';
  photo: Photo;
  /** Style of the character art. */
  art: string;
  /** Another photo or drawing every day. */
  daily: boolean;
  /** `own:<id>` for an uploaded picture, or its https address. */
  picture: string | null;
  /** One colour, or a second one to blend into. */
  colors: [string, string | null];
  position: 'top' | 'center' | 'bottom';
  /** 0..100: how far the picture steps back behind the text. */
  dim: number;
  /** In px. */
  blur: number;
  /** Of the art, 0..100. */
  strength: number;
  /** Colour of the art; `null` is the colour of the text. */
  ink: string | null;
  /** Size of one character in px. */
  cell: number;
  /** 0 stands still, 100 is the usual pace. */
  speed: number;
  /** The art follows the pointer. */
  follows: boolean;
}

export interface Header {
  /** `none`: only the buttons are left, for a page made of widgets. */
  size: 'large' | 'medium' | 'small' | 'none';
  align: 'center' | 'start';
  greets: boolean;
  /** Instead of "Good morning, …"; `{name}` and `{greeting}` are filled in. */
  text: string;
  date: boolean;
  clock: 'none' | 'line' | 'large';
  search: boolean;
  status: boolean;
}

export type SectionKind = 'favorites' | 'recent' | 'guides' | 'apps' | 'admin';
export type AppView = 'cards' | 'compact' | 'tiles';

/** Where something stands on the grid of the page. Without `x` and `y` it takes the first free place. */
export interface Place {
  x?: number;
  y?: number;
  /** Order on a phone, once someone sorted it there. */
  order?: number;
}
/** Columns of the grid, and its rows in px with the gap between them. */
export const COLUMNS = 12;
export const MAX_ROWS = 72;
export const rowsOf = (spacing: Home['spacing']): { rowHeight: number; gap: number } => (spacing === 'dense' ? { rowHeight: 16, gap: 8 } : { rowHeight: 8, gap: 16 });

export interface Section extends Place {
  id: string;
  kind: SectionKind;
  /** Empty: the usual name. */
  title: string;
  isShown: boolean;
  /** Empty: as the rest of the page. */
  view: AppView | '';
  /** Apps placed here by hand, in this order. The others follow. */
  apps: string[];
  w: number;
  /** What it last needed; a section is as high as what it holds. */
  h: number;
}

export interface Widget extends Place {
  id: string;
  kind: string;
  /** Empty: the widget names itself. */
  title: string;
  w: number;
  h: number;
  config: Record<string, unknown>;
}

export type Surface = 'outline' | 'filled' | 'glass' | 'plain';

export interface Home {
  version: 2;
  /** Sections and widgets share one grid with fine rows. Documents without it come from before. */
  grid: 1;
  /** Behind the greeting. */
  background: Background;
  /** Behind the whole page. */
  pageBackground: Background;
  header: Header;
  width: 'normal' | 'wide' | 'full';
  spacing: 'normal' | 'dense';
  /** Empty space on the grid stays where it was left. */
  keepsGaps: boolean;
  /** `null` follows the default of the server. */
  view: AppView | null;
  surface: Surface;
  /** The drawing at the foot of the page. */
  hasGround: boolean;
  openIn: 'new' | 'same';
  sections: Section[];
  /** Apps that only the search still finds. */
  hidden: string[];
  widgets: Widget[];
  /** Favorites, in order. */
  pins: string[];
  /** Logos chosen by hand, by app id. */
  icons: Record<string, string>;
}

/** The sections every page has. Those with kind `apps` collect apps by what they are for. */
export const SECTIONS: { id: string; kind: SectionKind; title: string }[] = [
  { id: 'favorites', kind: 'favorites', title: 'Favorites' },
  { id: 'recent', kind: 'recent', title: 'Recently opened' },
  { id: 'guides', kind: 'guides', title: 'Where does it go?' },
  { id: 'keep', kind: 'apps', title: 'Keep your things' },
  { id: 'watch', kind: 'apps', title: 'Watch and listen' },
  { id: 'home', kind: 'apps', title: 'At home' },
  { id: 'together', kind: 'apps', title: 'Play and work' },
  { id: 'more', kind: 'apps', title: 'More' },
  { id: 'admin', kind: 'admin', title: 'Admin tools' }
];

export const MAX_WIDGETS = 60;
const MAX_SECTIONS = 30;
/** Narrower, and names of apps no longer fit. */
export const MIN_SECTION = 3;
const MAX_LIST = 300;
const MAX_NOTE = 20_000;

export const sectionTitle = (s: Section): string => s.title || SECTIONS.find((b) => b.id === s.id)?.title || 'Untitled';
/** Sections of one's own can be removed, the others only hidden. */
export const isOwnSection = (s: Section): boolean => !SECTIONS.some((b) => b.id === s.id);

/**
 * Places for a page that has none yet: sections below each other over the full width, the widgets
 * as a block before the section with the number `at`.
 */
export function layOut(list: Section[], cards: Widget[], at = 0): { sections: Section[]; widgets: Widget[] } {
  let y = 0;
  let placed: Widget[] = [];
  const block = () => {
    const taken: { x: number; y: number; w: number; h: number }[] = [];
    placed = cards.map((c) => {
      const s = { x: 0, y: 0, w: c.w, h: c.h };
      while (taken.some((t) => s.x < t.x + t.w && t.x < s.x + s.w && s.y < t.y + t.h && t.y < s.y + s.h)) {
        if (s.x + s.w < COLUMNS) s.x++;
        else {
          s.x = 0;
          s.y++;
        }
      }
      taken.push(s);
      return { ...c, x: s.x, y: y + s.y };
    });
    y += Math.max(0, ...taken.map((t) => t.y + t.h));
  };
  const sections = list.map((s, i) => {
    if (i === at) block();
    const here = { ...s, x: 0, y, w: COLUMNS };
    y += s.h;
    return here;
  });
  if (at >= list.length) block();
  return { sections, widgets: placed };
}

const BANNER: Background = { source: 'photo', photo: 'forest', art: 'contours', daily: false, picture: null, colors: ['#1d3b53', null], position: 'center', dim: 30, blur: 0, strength: 45, ink: null, cell: 13, speed: 100, follows: true };
const PAGE: Background = { ...BANNER, source: 'none', photo: 'stars' };

const SECTION_ROWS = 8;
export function defaults(): Home {
  const usual = layOut(
    SECTIONS.map(({ id, kind }) => ({ id, kind, title: '', isShown: true, view: '', apps: [], w: COLUMNS, h: SECTION_ROWS })),
    [
      { id: 'weather', kind: 'weather', title: '', w: 4, h: 6, config: {} },
      { id: 'calendar', kind: 'calendar', title: '', w: 4, h: 6, config: { style: 'week' } },
      { id: 'status', kind: 'status', title: '', w: 4, h: 6, config: {} }
    ]
  );
  return {
    version: 2,
    grid: 1,
    background: structuredClone(BANNER),
    pageBackground: structuredClone(PAGE),
    header: { size: 'large', align: 'center', greets: true, text: '', date: true, clock: 'line', search: true, status: true },
    width: 'normal',
    spacing: 'normal',
    keepsGaps: false,
    view: null,
    surface: 'outline',
    hasGround: true,
    openIn: 'new',
    sections: usual.sections,
    hidden: [],
    widgets: usual.widgets,
    pins: [],
    icons: {}
  };
}

type Dict = Record<string, unknown>;
const isDict = (v: unknown): v is Dict => typeof v === 'object' && v !== null && !Array.isArray(v);
const text = (v: unknown, max: number, otherwise = ''): string => (typeof v === 'string' ? v.slice(0, max) : otherwise);
const flag = (v: unknown, otherwise: boolean): boolean => (typeof v === 'boolean' ? v : otherwise);
const oneOf = <T>(v: unknown, all: readonly T[], otherwise: T): T => (all.includes(v as T) ? (v as T) : otherwise);
const within = (v: unknown, min: number, max: number, otherwise: number): number => (typeof v === 'number' && Number.isFinite(v) ? Math.min(max, Math.max(min, v)) : otherwise);
const color = <T>(v: unknown, otherwise: T): string | T => (typeof v === 'string' && /^#[0-9a-f]{6}$/i.test(v) ? v : otherwise);
const names = (v: unknown): string[] => (Array.isArray(v) ? [...new Set(v.filter((s): s is string => typeof s === 'string' && s.length <= 200))].slice(0, MAX_LIST) : []);

/** Addresses of pictures the page may load. */
export function picture(v: unknown): string | null {
  if (typeof v !== 'string') return null;
  if (/^own:[0-9a-f-]{1,64}$/.test(v)) return v;
  if (/^data:image\/(jpeg|png|webp);base64,/.test(v)) return v;
  return v.length <= 2000 && /^https:\/\/[^\s]+$/i.test(v) ? v : null;
}

/** Widgets keep what they do not know, but nothing endless. */
function settings(v: unknown, depth = 0): unknown {
  if (typeof v === 'string') return v.startsWith('data:') ? (picture(v) ?? '') : v.slice(0, MAX_NOTE);
  if (typeof v === 'number') return Number.isFinite(v) ? v : 0;
  if (typeof v === 'boolean' || v === null) return v;
  if (depth >= 4) return null;
  if (Array.isArray(v)) return v.slice(0, MAX_LIST).map((x) => settings(x, depth + 1));
  if (isDict(v)) return Object.fromEntries(Object.entries(v).slice(0, 60).map(([k, x]) => [k, settings(x, depth + 1)]));
  return null;
}

const MAX_Y = 5000;
/** Only a whole place counts. */
function place(v: Dict): Place {
  const has = (k: string) => typeof v[k] === 'number' && Number.isFinite(v[k]);
  return {
    ...(has('x') && has('y') ? { x: Math.round(within(v.x, 0, COLUMNS - 1, 0)), y: Math.round(within(v.y, 0, MAX_Y, 0)) } : {}),
    ...(has('order') ? { order: Math.round(within(v.order, 0, 1000, 0)) } : {})
  };
}

function widgets(v: unknown): Widget[] {
  if (!Array.isArray(v)) return [];
  const seen = new Set<string>();
  return v
    .filter((w): w is Dict => isDict(w) && typeof w.id === 'string' && typeof w.kind === 'string' && !seen.has(w.id) && Boolean(seen.add(w.id)))
    .slice(0, MAX_WIDGETS)
    .map((w) => ({
      id: text(w.id, 80),
      kind: text(w.kind, 40),
      title: text(w.title, 80),
      w: Math.round(within(w.w, 1, 12, 4)),
      h: Math.round(within(w.h, 1, MAX_ROWS, 9)),
      ...place(w),
      config: isDict(w.config) ? (settings(w.config) as Dict) : {}
    }));
}

function sections(v: unknown): Section[] {
  const out: Section[] = [];
  const placed = new Set<string>();
  for (const s of Array.isArray(v) ? v.filter(isDict).slice(0, MAX_SECTIONS) : []) {
    const id = text(s.id, 60);
    const usual = SECTIONS.find((b) => b.id === id);
    if (!id || out.some((o) => o.id === id) || (!usual && !id.startsWith('own-'))) continue;
    // An app stands in one place.
    const apps = names(s.apps).filter((a) => !placed.has(a));
    apps.forEach((a) => placed.add(a));
    out.push({ id, kind: usual?.kind ?? 'apps', title: text(s.title, 60), isShown: flag(s.isShown, true), view: oneOf(s.view, ['', 'cards', 'compact', 'tiles'] as const, ''), apps, w: Math.round(within(s.w, MIN_SECTION, COLUMNS, COLUMNS)), h: Math.round(within(s.h, 1, 1000, SECTION_ROWS)), ...place(s) });
  }
  // A section that this document does not know yet goes behind the one it follows by default.
  SECTIONS.forEach((b, i) => {
    if (out.some((o) => o.id === b.id)) return;
    const before = SECTIONS.slice(0, i).reverse().map((p) => out.findIndex((o) => o.id === p.id)).find((at) => at >= 0);
    out.splice(before === undefined ? 0 : before + 1, 0, { id: b.id, kind: b.kind, title: '', isShown: true, view: '', apps: [], w: COLUMNS, h: SECTION_ROWS });
  });
  return out;
}

/** Before, widgets were one of the sections, in rows three times as high. */
function toOneGrid(doc: Dict): { sections: Section[]; widgets: Widget[] } {
  const before = Array.isArray(doc.sections) ? doc.sections.filter(isDict) : [];
  const at = before.findIndex((s) => s.id === 'widgets');
  const isHidden = at >= 0 && before[at]!.isShown === false;
  const list = sections(doc.sections);
  const base = defaults();
  const cards = doc.widgets === undefined ? base.widgets : widgets(Array.isArray(doc.widgets) ? doc.widgets.map((w) => (isDict(w) ? { ...w, x: undefined, y: undefined, h: typeof w.h === 'number' ? w.h * 3 : 9 } : w)) : []);
  // Hidden ones nobody touched stay away, others are kept where they do not disturb.
  const isUntouched = cards.length === base.widgets.length && cards.every((w, i) => w.id === base.widgets[i]!.id && JSON.stringify(w.config) === JSON.stringify(base.widgets[i]!.config));
  if (isHidden) return layOut(list, isUntouched ? [] : cards, list.length);
  const next = before.slice(at + 1).find((s) => list.some((l) => l.id === s.id));
  return layOut(list, cards, at < 0 ? 0 : next ? list.findIndex((l) => l.id === next.id) : list.length);
}

/** Version 1 was a flat list of choices in the browser. */
function fromFirstVersion(old: Dict): Dict {
  const wallpaper = old.wallpaper;
  const isPhoto = (PHOTOS as readonly unknown[]).includes(wallpaper);
  const switches: [key: string, section: string][] = [
    ['showWhere', 'guides'],
    ['showQuick', 'favorites'],
    ['showQuick', 'recent'],
    ['showAdmin', 'admin']
  ];
  const hidden = switches.filter(([key]) => old[key] === false).map(([, id]) => id);
  return {
    version: 2,
    background: {
      source: isPhoto || wallpaper === undefined ? 'photo' : wallpaper === 'custom' && picture(old.customImage) ? 'custom' : wallpaper === 'none' ? 'none' : 'photo',
      photo: isPhoto ? wallpaper : undefined,
      picture: old.customImage
    },
    header: { status: old.showStatus },
    view: old.compact === true ? 'compact' : old.compact === false ? 'cards' : null,
    hidden: old.hidden,
    openIn: old.openIn,
    pins: old.pins,
    icons: old.icons,
    sections: SECTIONS.map(({ id }) => ({ id, isShown: !hidden.includes(id) }))
  };
}

function background(v: unknown, like: Background): Background {
  const b = isDict(v) ? v : {};
  const colors = Array.isArray(b.colors) ? b.colors : [];
  return {
    source: oneOf(b.source, ['none', 'photo', 'custom', 'art', 'color'] as const, like.source),
    photo: oneOf(b.photo, PHOTOS, like.photo),
    art: text(b.art, 40, like.art),
    daily: flag(b.daily, like.daily),
    picture: picture(b.picture),
    colors: [color(colors[0], like.colors[0]), color(colors[1], null)],
    position: oneOf(b.position, ['top', 'center', 'bottom'] as const, like.position),
    dim: within(b.dim, 0, 90, like.dim),
    blur: within(b.blur, 0, 40, like.blur),
    strength: within(b.strength, 5, 100, like.strength),
    ink: color(b.ink, null),
    cell: within(b.cell, 8, 28, like.cell),
    speed: within(b.speed, 0, 200, like.speed),
    follows: flag(b.follows, like.follows)
  };
}

/** Takes over what fits, so no document can break the page. */
export function clean(raw: unknown): Home {
  const base = defaults();
  if (!isDict(raw)) return base;
  const doc = raw.version === 2 ? raw : fromFirstVersion(raw);
  const b = isDict(doc.background) ? doc.background : {};
  const h = isDict(doc.header) ? doc.header : {};
  // There was one background, which stood behind the greeting or behind the whole page.
  const isWhole = b.scope === 'page' && doc.pageBackground === undefined;
  const { sections: own, widgets: cards } = doc.grid === 1 ? { sections: sections(doc.sections), widgets: doc.widgets === undefined ? base.widgets : widgets(doc.widgets) } : toOneGrid(doc);
  return {
    version: 2,
    grid: 1,
    background: isWhole ? structuredClone({ ...BANNER, source: 'none' }) : background(b, BANNER),
    pageBackground: background(isWhole ? b : doc.pageBackground, PAGE),
    header: {
      size: oneOf(h.size, ['large', 'medium', 'small', 'none'] as const, base.header.size),
      align: oneOf(h.align, ['center', 'start'] as const, base.header.align),
      greets: flag(h.greets, true),
      text: text(h.text, 80),
      date: flag(h.date, true),
      clock: oneOf(h.clock, ['none', 'line', 'large'] as const, base.header.clock),
      search: flag(h.search, true),
      status: flag(h.status, true)
    },
    width: oneOf(doc.width, ['normal', 'wide', 'full'] as const, base.width),
    spacing: oneOf(doc.spacing, ['normal', 'dense'] as const, base.spacing),
    keepsGaps: flag(doc.keepsGaps, false),
    view: oneOf(doc.view, ['cards', 'compact', 'tiles', null] as const, null),
    surface: oneOf(doc.surface, ['outline', 'filled', 'glass', 'plain'] as const, base.surface),
    hasGround: flag(doc.hasGround, true),
    openIn: oneOf(doc.openIn, ['new', 'same'] as const, base.openIn),
    sections: own,
    hidden: names(doc.hidden),
    widgets: cards,
    pins: names(doc.pins),
    icons: isDict(doc.icons) ? Object.fromEntries(Object.entries(doc.icons).filter((e): e is [string, string] => typeof e[1] === 'string' && e[1].length <= 100).slice(0, MAX_LIST)) : {}
  };
}

/** Everything in a document that is a picture, to upload or to pack into a file. */
export function mapPictures(home: Home, change: (value: string) => string | null): Home {
  const swap = (v: unknown): unknown => {
    if (typeof v === 'string') return !v.startsWith('http') && picture(v) ? change(v) : v;
    if (Array.isArray(v)) return v.map(swap);
    return isDict(v) ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, swap(x)])) : v;
  };
  return swap(home) as Home;
}

/**
 * Which apps stand in which section: those placed by hand first, the others where their purpose
 * belongs. Admin tools never leave their section and nothing else gets in.
 */
export function arrange<T extends { id: string; purpose: string }>(list: Section[], apps: T[]): Map<string, T[]> {
  const out = new Map<string, T[]>(list.map((s) => [s.id, []]));
  const rest = new Map(apps.map((a) => [a.id, a]));
  for (const s of list) {
    if (s.kind !== 'apps' && s.kind !== 'admin') continue;
    for (const id of s.apps) {
      const app = rest.get(id);
      if (!app || (app.purpose === 'admin') !== (s.kind === 'admin')) continue;
      out.get(s.id)!.push(app);
      rest.delete(id);
    }
  }
  for (const app of rest.values()) (out.get(app.purpose) ?? out.get('more'))?.push(app);
  return out;
}

/** Moves an app into a section, before another one or to its end. */
export function placeApp(list: Section[], shown: string[], id: string, section: string, before: string | null): Section[] {
  return list.map((s) => {
    if (s.id !== section) return s.apps.includes(id) ? { ...s, apps: s.apps.filter((a) => a !== id) } : s;
    const order = shown.filter((a) => a !== id);
    const at = before === null ? order.length : Math.max(0, order.indexOf(before));
    return { ...s, apps: [...order.slice(0, at), id, ...order.slice(at)] };
  });
}

export function moveItem<T>(list: T[], from: number, to: number): T[] {
  if (from === to || from < 0 || to < 0 || from >= list.length || to >= list.length) return list;
  const out = [...list];
  const [item] = out.splice(from, 1);
  out.splice(to, 0, item!);
  return out;
}

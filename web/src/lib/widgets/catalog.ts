// Which widgets there are, their looks and sizes. `Widget.svelte` shows them, `WidgetForm.svelte`
// sets them up.
import type { WidgetOption } from '@aelytud/kronos-ui';
import type { Widget } from '$lib/home.js';
import type { PortalApp } from '$lib/types/portal.js';

export type WidgetKind =
  | 'greeting' | 'clock' | 'calendar' | 'timer' | 'countdown' | 'search'
  | 'app' | 'apps' | 'links' | 'status'
  | 'weather' | 'feed' | 'cluster'
  | 'halcyon' | 'homemanager' | 'acheron' | 'keto'
  | 'note' | 'todo' | 'picture' | 'page'
  | 'heading' | 'drawing';

export interface WidgetStyle {
  value: string;
  label: string;
  /** Smallest size at which it still reads well, and the size it starts with. */
  minW: number;
  minH: number;
  w: number;
  h: number;
}

export interface WidgetType extends WidgetOption {
  kind: WidgetKind;
  /** The first one is the usual one. */
  styles: WidgetStyle[];
  /** Has a line with its name on top. */
  hasTitle?: boolean;
  /** Settings a new one starts with. */
  start?: Record<string, unknown>;
}

/** Sizes below are given in steps of 72 px; the grid has three rows for each. */
const ROWS = 3;
const style = (value: string, label: string, minW: number, minH: number, w: number, h: number): WidgetStyle => ({ value, label, minW, minH: minH * ROWS, w, h: h * ROWS });
const type = (kind: WidgetKind, group: string, label: string, description: string, styles: WidgetStyle[], hasTitle = true, start: Record<string, unknown> = {}): WidgetType => ({ start, kind, group, label, description, styles, hasTitle, w: styles[0]!.w, h: styles[0]!.h });

const EVERYDAY = 'Everyday';
const APPS = 'Apps and links';
const NEWS = 'What is going on';
const SERVICES = 'From your apps';
const YOURS = 'Your own things';
const DECOR = 'For the look of the page';

export const WIDGETS: WidgetType[] = [
  type('greeting', EVERYDAY, 'Greeting', 'Says hello, with the date below. For pages without a header.', [style('start', 'Left', 3, 1, 6, 2), style('center', 'Centered', 3, 1, 12, 2)], false, { frame: 'plain' }),
  type('clock', EVERYDAY, 'Clock', 'Digital or with hands, or the time in several places.', [style('digits', 'Digital', 2, 1, 3, 2), style('hands', 'With hands', 2, 2, 3, 3), style('zones', 'Several places', 2, 2, 4, 3)], false),
  type('calendar', EVERYDAY, 'Calendar', 'Today, this week or whole months, as much as fits.', [style('auto', 'As much as fits', 1, 1, 4, 5), style('day', 'Only today', 1, 1, 2, 2)], false),
  type('weather', EVERYDAY, 'Weather', 'Now, the next hours and the next days.', [style('auto', 'As much as fits', 2, 2, 4, 3), style('now', 'Now', 2, 2, 3, 2), style('hours', 'Next hours', 3, 2, 5, 3), style('days', 'Next days', 2, 2, 3, 5)], false),
  type('countdown', EVERYDAY, 'Countdown', 'Days until a birthday, a holiday or a release.', [style('days', 'Days', 2, 2, 3, 2), style('exact', 'To the minute', 3, 2, 4, 2), style('list', 'Several days', 2, 2, 4, 3)], false),
  type('timer', EVERYDAY, 'Timer', 'Counts down for tea, laundry or a stretch of work.', [style('digits', 'Digits', 2, 2, 3, 2), style('ring', 'Ring', 2, 2, 3, 3)], false),
  type('search', EVERYDAY, 'Web search', 'Search the web with the engine you like.', [style('field', 'Field', 3, 1, 6, 1)], false),
  type('app', APPS, 'One app', 'One app, as large as you like.', [style('tile', 'Tile', 1, 2, 2, 2), style('row', 'Row', 2, 1, 3, 1), style('card', 'With description', 3, 2, 4, 2)], false),
  type('apps', APPS, 'Several apps', 'Favorites, recently opened ones or your own choice.', [style('icons', 'Logos', 2, 2, 4, 3), style('list', 'List', 2, 2, 3, 4)]),
  type('links', APPS, 'Links', 'Pages you open often.', [style('list', 'List', 2, 2, 4, 3), style('icons', 'Logos', 2, 2, 4, 2)]),
  type('status', APPS, 'App status', 'Whether your apps are running, and which one is not.', [style('summary', 'Summary', 2, 2, 4, 3), style('list', 'Every app', 2, 3, 4, 5), style('icons', 'Logos', 2, 2, 4, 3)]),
  type('feed', NEWS, 'News', 'Headlines of any site with a feed.', [style('titles', 'Headlines', 3, 2, 5, 4), style('text', 'With first lines', 3, 3, 5, 5), style('pictures', 'With pictures', 3, 3, 6, 5)]),
  type('cluster', NEWS, 'Servers', 'Load of every server, space and open alerts.', [style('nodes', 'Every server', 3, 3, 6, 4), style('summary', 'Summary', 3, 2, 4, 2), style('alerts', 'Alerts', 3, 2, 4, 3)]),
  type('halcyon', SERVICES, 'Game servers', 'Which servers are running and how to join.', [style('list', 'List', 3, 2, 4, 4), style('summary', 'Summary', 2, 2, 3, 2)]),
  type('homemanager', SERVICES, 'Power at home', 'What the house uses, produces and stores.', [style('now', 'Right now', 2, 2, 4, 3), style('today', 'Today', 3, 3, 5, 4), style('flow', 'Flow', 5, 4, 6, 5)]),
  type('acheron', SERVICES, 'Continue watching', 'Films and episodes you started.', [style('posters', 'Posters', 3, 3, 6, 4), style('list', 'List', 3, 2, 4, 3)]),
  type('keto', SERVICES, 'Workspaces', 'Desktops, browsers and games, to open or to start.', [style('list', 'List', 3, 2, 4, 3), style('start', 'Start', 3, 2, 4, 4), style('summary', 'Summary', 2, 2, 3, 2)]),
  type('note', YOURS, 'Note', 'A piece of paper to write on.', [style('normal', 'Normal text', 2, 2, 4, 3), style('large', 'Large text', 2, 2, 4, 3), style('mono', 'Typewriter', 2, 2, 4, 3)]),
  type('todo', YOURS, 'To-do list', 'Things to tick off.', [style('list', 'List', 2, 2, 4, 4)]),
  type('picture', YOURS, 'Picture', 'A photo of your own.', [style('cover', 'Fill the frame', 1, 1, 4, 4), style('contain', 'Show all of it', 1, 1, 4, 4)], false),
  type('page', YOURS, 'Web page', 'Another page inside this one, if it allows that.', [style('frame', 'Page', 3, 3, 8, 6)]),
  type('heading', DECOR, 'Heading', 'A title for what stands below it.', [style('large', 'Large', 2, 1, 12, 1), style('small', 'Small', 2, 1, 12, 1), style('line', 'With a line', 2, 1, 12, 1)], false, { frame: 'plain' }),
  type('drawing', DECOR, 'Drawing', 'A moving picture made of characters.', [style('fill', 'Drawing', 1, 1, 6, 3)], false)
];

export const typeOf = (kind: string): WidgetType | undefined => WIDGETS.find((w) => w.kind === kind);
export function styleOf(w: { kind: string; config: Record<string, unknown> }): WidgetStyle | undefined {
  const styles = typeOf(w.kind)?.styles;
  return styles?.find((s) => s.value === w.config.style) ?? styles?.[0];
}
/** The size a widget may have in the look it has. */
export const limitsOf = (w: Widget): { minW: number; minH: number } => ({ minW: styleOf(w)?.minW ?? 1, minH: styleOf(w)?.minH ?? 1 });

/** These read an app of the same name. */
const NEEDS_APP: readonly WidgetKind[] = ['halcyon', 'homemanager', 'acheron', 'keto'];
export const appFor = (kind: string, apps: PortalApp[]): PortalApp | undefined => ((NEEDS_APP as readonly string[]).includes(kind) ? apps.find((a) => a.slug === kind || a.name.toLowerCase() === kind) : undefined);

/** The app a widget reads, by the name people know. */
export const appNameOf = (kind: string): string | null => ((NEEDS_APP as readonly string[]).includes(kind) ? kind[0]!.toUpperCase() + kind.slice(1) : null);

/** What this person can add: nothing for an app they may not open, nor what only admins see. */
export function usableTypes(apps: PortalApp[], available: readonly string[], isAdmin: boolean): WidgetType[] {
  return WIDGETS.filter((w) => {
    if (NEEDS_APP.includes(w.kind)) return appFor(w.kind, apps) !== undefined;
    if (w.kind === 'cluster') return isAdmin;
    return (w.kind !== 'weather' && w.kind !== 'feed') || available.includes(w.kind);
  });
}

export interface LinkItem { title: string; url: string }
export interface TodoItem { text: string; done: boolean }
export interface DayItem { name: string; date: string; yearly?: boolean }
export interface ZoneItem { zone: string }

export const ENGINES: Record<string, { label: string; url: string }> = {
  duckduckgo: { label: 'DuckDuckGo', url: 'https://duckduckgo.com/?q=%s' },
  google: { label: 'Google', url: 'https://www.google.com/search?q=%s' },
  startpage: { label: 'Startpage', url: 'https://www.startpage.com/do/search?q=%s' },
  brave: { label: 'Brave', url: 'https://search.brave.com/search?q=%s' },
  ecosia: { label: 'Ecosia', url: 'https://www.ecosia.org/search?q=%s' },
  kagi: { label: 'Kagi', url: 'https://kagi.com/search?q=%s' },
  youtube: { label: 'YouTube', url: 'https://www.youtube.com/results?search_query=%s' },
  wikipedia: { label: 'Wikipedia', url: 'https://en.wikipedia.org/w/index.php?search=%s' }
};

/** Only addresses a link may lead to; adds the scheme that people leave out. */
export function webAddress(raw: unknown): string | null {
  const text = typeof raw === 'string' ? raw.trim() : '';
  if (!text) return null;
  try {
    const url = new URL(/^[a-z][a-z0-9+.-]*:/i.test(text) && !/^[\w.-]+:\d/.test(text) ? text : `https://${text}`);
    return (url.protocol === 'https:' || url.protocol === 'http:') && (url.hostname.includes('.') || url.hostname === 'localhost' || url.hostname.startsWith('[')) ? url.href : null;
  } catch {
    return null;
  }
}
export function hostOf(url: string): string {
  try {
    return new URL(url).host.replace(/^www\./, '');
  } catch {
    return url;
  }
}

type Config = Record<string, unknown>;
export const str = (config: Config, key: string, otherwise = ''): string => (typeof config[key] === 'string' ? (config[key] as string) : otherwise);
export const num = (config: Config, key: string, otherwise: number): number => (typeof config[key] === 'number' ? (config[key] as number) : otherwise);
export const flag = (config: Config, key: string, otherwise = false): boolean => (typeof config[key] === 'boolean' ? (config[key] as boolean) : otherwise);
/** Entries of a list that are objects or texts; anything else in a stored document is left out. */
export function list<T>(config: Config, key: string): T[] {
  const v = config[key];
  return Array.isArray(v) ? (v.filter((x) => x !== null && (typeof x === 'object' || typeof x === 'string')) as T[]) : [];
}

/** "2026-12-24" as a day without a time zone. */
export function parseDay(iso: string): Date | null {
  const [, y, m, d] = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso) ?? [];
  const date = y ? new Date(Number(y), Number(m) - 1, Number(d)) : null;
  return date && date.getMonth() === Number(m) - 1 ? date : null;
}
export const isoDay = (d: Date): string => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;

/** The day meant from today on: a yearly one comes back every year. */
export function nextDay(item: DayItem, today: Date): Date | null {
  const day = parseDay(item.date);
  if (!day || !item.yearly) return day;
  const start = new Date(today.getFullYear(), today.getMonth(), today.getDate());
  const next = new Date(day);
  next.setFullYear(today.getFullYear());
  if (next < start) next.setFullYear(today.getFullYear() + 1);
  return next < day ? day : next;
}
/** Whole days between two dates; summer time does not count. */
export const daysBetween = (from: Date, to: Date): number => Math.round((Date.UTC(to.getFullYear(), to.getMonth(), to.getDate()) - Date.UTC(from.getFullYear(), from.getMonth(), from.getDate())) / 86_400_000);
/** ISO week: the one with the Thursday. */
export function weekOf(d: Date): number {
  const thursday = new Date(d.getFullYear(), d.getMonth(), d.getDate() - ((d.getDay() + 6) % 7) + 3);
  return Math.ceil((daysBetween(new Date(thursday.getFullYear(), 0, 1), thursday) + 1) / 7);
}

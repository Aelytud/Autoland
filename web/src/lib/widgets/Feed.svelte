<script lang="ts">
  import { relativeTime } from '@aelytud/kronos-ui';
  import { portalApi } from '$lib/api/portal.js';
  import type { Feed, FeedItem } from '$lib/types/portal.js';
  import { hostOf, list, num, webAddress } from './catalog.js';
  import { live } from './live.svelte.js';
  import Loading from './Loading.svelte';
  import State from './State.svelte';

  interface Props {
    config: Record<string, unknown>;
    look: string;
    target?: string;
    sample?: boolean;
    onsetup?: () => void;
    /** Tells the name of the feed, for the title of the widget. */
    onname?: (name: string) => void;
  }
  let { config, look, target, sample = false, onsetup, onname }: Props = $props();

  const urls = $derived([...new Set(list<string>(config, 'urls').map(webAddress).filter((u): u is string => u !== null))].slice(0, 5));
  type Entry = FeedItem & { source: string };
  const answer = live<{ entries: Entry[]; failed: string[] }>(
    () => (urls.length ? urls.join('\n') : null),
    async (key) => {
      const asked = key.split('\n');
      const answers = await Promise.allSettled(asked.map((u) => portalApi.getFeed(u)));
      const feeds = answers.flatMap((a) => (a.status === 'fulfilled' ? [a.value] : [])) as Feed[];
      if (!feeds.length) throw (answers[0] as PromiseRejectedResult).reason;
      onname?.(feeds.length === 1 && asked.length === 1 ? feeds[0]!.title : '');
      const seen = new Set<string>();
      const entries = feeds
        .flatMap((f) => f.items.map((item) => ({ ...item, source: f.title })))
        .filter((e) => !seen.has(e.url) && Boolean(seen.add(e.url)));
      if (feeds.length > 1) entries.sort((a, b) => Date.parse(b.date ?? '') - Date.parse(a.date ?? '') || 0);
      return { entries, failed: asked.filter((_, i) => answers[i]?.status === 'rejected') };
    },
    10 * 60_000
  );
  const SAMPLE: Entry[] = [
    ['Your favorite site publishes something new', 'The first lines of the article stand here, so you know whether to read on.', 'forest'],
    ['A second headline, a little longer than the first one', 'Another piece of news with a sentence or two about what it is.', 'peaks'],
    ['What happened yesterday', 'A summary of the day.', 'ocean'],
    ['A long read for the weekend', 'Something for a quiet afternoon.', 'stars']
  ].map(([title, text, image], i) => ({ title: title!, text: text!, image: `/images/${image}-sm.jpg`, url: '#', source: 'Example', date: new Date(Date.now() - (i + 1) * 3 * 3_600_000).toISOString() }));

  const entries = $derived((answer.data?.entries ?? (sample && !urls.length ? SAMPLE : [])).slice(0, num(config, 'count', 15)));
  /** Some feeds have no pictures at all; then no room is kept for them. */
  const hasPictures = $derived(look === 'pictures' && entries.some((e) => e.image));
  let broken = $state<Record<string, true>>({});
</script>

{#if !urls.length && !sample}
  <State text="Headlines of the sites you choose." action="Add a feed" onclick={onsetup} />
{:else if answer.data || !urls.length}
  <ul class="w-list fe is-{look}">
    {#each entries as e (e.url + e.title)}
      <li>
        <a href={e.url} {target} rel="noopener noreferrer">
          {#if hasPictures}<span class="fe-pic">{#if e.image && !broken[e.image]}<img src={e.image} alt="" loading="lazy" referrerpolicy="no-referrer" onerror={() => (broken[e.image!] = true)} />{:else}{hostOf(e.url).slice(0, 1).toUpperCase()}{/if}</span>{/if}
          <span class="fe-text">
            <strong>{e.title}</strong>
            {#if look !== 'titles' && e.text}<span class="fe-lines">{e.text}</span>{/if}
            {#if look !== 'titles'}<span class="fe-from">{[urls.length > 1 ? e.source : '', e.date ? relativeTime(e.date) : ''].filter(Boolean).join(', ')}</span>{/if}
          </span>
          {#if look === 'titles' && e.date}<time>{relativeTime(e.date)}</time>{/if}
        </a>
      </li>
    {:else}
      <li><State text="Nothing in this feed yet." /></li>
    {/each}
    {#if answer.data?.failed.length}<li class="fe-failed">{answer.data.failed.map(hostOf).join(', ')} cannot be read right now.</li>{/if}
  </ul>
{:else if answer.error}
  <State text={answer.error.message || 'The feed cannot be reached.'} action={onsetup ? 'Change the address' : undefined} onclick={onsetup} />
{:else}
  <Loading rowHeight={look === 'titles' ? 36 : 72} />
{/if}

<style>
  a { display: flex; align-items: flex-start; gap: var(--space-3); padding: var(--space-2) 0; color: var(--ink); font-size: 14px; line-height: 20px; text-decoration: none; }
  a:hover strong { text-decoration: underline; text-underline-offset: 3px; }
  a:focus-visible { outline: 2px solid var(--focus); outline-offset: -2px; border-radius: var(--radius-sm); }
  .fe-text { flex: 1; display: flex; flex-direction: column; min-width: 0; }
  strong { font-weight: 400; }
  .is-titles strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .fe:not(.is-titles) a { padding: var(--space-3) 0; }
  .fe:not(.is-titles) strong { font-weight: 500; }
  .fe:not(.is-titles) strong, .fe-lines { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; }
  .fe-lines, .fe-from, time { font-size: 13px; line-height: 18px; color: var(--ink-muted); }
  time { flex: none; line-height: 20px; }
  .fe-pic { flex: none; display: grid; place-items: center; width: 96px; height: 64px; border-radius: var(--radius-sm); background: var(--bg-200); font-size: 18px; color: var(--ink-subtle); overflow: hidden; }
  .fe-pic img { width: 100%; height: 100%; object-fit: cover; }
  .fe-failed { padding: var(--space-2) 0; font-size: 13px; line-height: 18px; color: var(--ink-muted); }
  @container w (max-width: 300px) { .is-titles time { display: none; } .fe-pic { width: 64px; height: 48px; } .is-pictures .fe-lines { display: none; } }
</style>

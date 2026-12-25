<script lang="ts">
  /** What people fill themselves: notes, to-do lists, pictures, pages and a search field. */
  import { Checkbox, Icon } from '@aelytud/kronos-ui';
  import { pictureUrl } from '$lib/state/home.svelte.js';
  import { ENGINES, flag, list, num, str, webAddress, type TodoItem } from './catalog.js';
  import State from './State.svelte';

  interface Props {
    kind: 'note' | 'todo' | 'picture' | 'page' | 'search';
    config: Record<string, unknown>;
    look: string;
    title: string;
    target?: string;
    sample?: boolean;
    onsetup?: () => void;
    onconfig?: (config: Record<string, unknown>) => void;
  }
  let { kind, config, look, title, target, sample = false, onsetup, onconfig }: Props = $props();

  // --- To-do
  const todos = $derived.by(() => {
    const own = list<TodoItem>(config, 'items').map((t) => ({ text: String(t.text ?? ''), done: t.done === true }));
    return own.length || !sample ? own : [{ text: 'Water the plants', done: true }, { text: 'Book the train', done: false }, { text: 'Call home', done: false }];
  });
  const done = $derived(todos.filter((t) => t.done).length);
  const hidesDone = $derived(flag(config, 'hideDone'));
  let draft = $state('');
  const setTodos = (items: TodoItem[]) => onconfig?.({ ...config, items });
  function addTodo(e: SubmitEvent): void {
    e.preventDefault();
    if (!draft.trim()) return;
    setTodos([...todos, { text: draft.trim(), done: false }]);
    draft = '';
  }

  // --- Search
  const engine = $derived.by(() => {
    const own = webAddress(config.address);
    if (str(config, 'engine') === 'own' && own) return { label: new URL(own).hostname.replace(/^www\./, ''), url: str(config, 'address') };
    return ENGINES[str(config, 'engine')] ?? ENGINES.duckduckgo!;
  });
  let query = $state('');
  function search(e: SubmitEvent): void {
    e.preventDefault();
    if (!query.trim()) return;
    const asked = encodeURIComponent(query.trim());
    const url = webAddress(engine.url.includes('%s') ? engine.url.replaceAll('%s', asked) : engine.url + asked);
    if (!url) return;
    if (target) window.open(url, '_blank', 'noopener,noreferrer');
    else location.href = url;
  }

  // --- Picture
  const image = $derived(pictureUrl(str(config, 'image')) ?? (sample ? '/images/ocean-sm.jpg' : null));
  const leads = $derived(webAddress(config.link));
  let failed = $state<string | null>(null);

  // --- Page
  const pageUrl = $derived(webAddress(config.url));
  const isSelf = $derived(pageUrl !== null && new URL(pageUrl).origin === location.origin);
  const zoom = $derived(Math.min(2, Math.max(0.5, num(config, 'zoom', 100) / 100)));
  let round = $state(0);
  $effect(() => {
    const minutes = num(config, 'reload', 0);
    if (kind !== 'page' || !minutes) return;
    const timer = setInterval(() => round++, minutes * 60_000);
    return () => clearInterval(timer);
  });
</script>

{#if kind === 'note'}
  <textarea
    class="ow-note is-{look}"
    aria-label={title || 'Note'}
    placeholder="Write something down"
    value={str(config, 'text') || (sample ? 'Bring back the drill.\nThe parcel is at the neighbours.' : '')}
    maxlength="20000"
    spellcheck="false"
    oninput={(e) => onconfig?.({ ...config, text: e.currentTarget.value })}
  ></textarea>
{:else if kind === 'todo'}
  <div class="ow-todo">
    <ul>
      {#each todos as t, i (i)}
        {#if !(hidesDone && t.done)}
          <li class:is-done={t.done}>
            <Checkbox label={t.text} checked={t.done} onchange={(v) => setTodos(todos.map((x, j) => (j === i ? { ...x, done: v } : x)))} />
            <button type="button" aria-label="Remove {t.text}" onclick={() => setTodos(todos.filter((_, j) => j !== i))}><Icon name="x" size={14} /></button>
          </li>
        {/if}
      {/each}
      {#if hidesDone && done > 0 && done === todos.length}<li class="ow-quiet">Everything is done.</li>{/if}
    </ul>
    <form onsubmit={addTodo}>
      <Icon name="plus" size={16} /><input bind:value={draft} aria-label="New entry" placeholder="Add something" maxlength="300" autocomplete="off" />
    </form>
  </div>
{:else if kind === 'search'}
  <form class="ow-search" onsubmit={search}>
    <Icon name="search" size={18} /><input bind:value={query} type="search" aria-label="Search with {engine.label}" placeholder="Search with {engine.label}" autocomplete="off" spellcheck="false" />
  </form>
{:else if kind === 'picture'}
  {#if !image}
    <div class="ow-pad"><State text="No picture yet." action="Choose a picture" onclick={onsetup} /></div>
  {:else if failed === image}
    <div class="ow-pad"><State text="This picture cannot be loaded." action="Choose another" onclick={onsetup} /></div>
  {:else}
    {#snippet img()}<img src={image} alt={title} referrerpolicy="no-referrer" style:object-fit={look === 'contain' ? 'contain' : 'cover'} onerror={() => (failed = image)} />{/snippet}
    {#if leads}<a class="ow-pic" href={leads} {target} rel={target ? 'noopener noreferrer' : undefined} aria-label={title || leads}>{@render img()}</a>{:else}<div class="ow-pic">{@render img()}</div>{/if}
  {/if}
{:else if pageUrl && !isSelf}
  <div class="ow-page">
    {#key round}
      <iframe src={pageUrl} title={title || pageUrl} loading="lazy" referrerpolicy="no-referrer" sandbox="allow-scripts allow-same-origin allow-forms allow-popups allow-popups-to-escape-sandbox" style:width="{100 / zoom}%" style:height="{100 / zoom}%" style:transform={zoom === 1 ? undefined : `scale(${zoom})`}></iframe>
    {/key}
  </div>
{:else if isSelf}
  <div class="ow-pad"><State text="This start page cannot show itself." action="Choose another page" onclick={onsetup} /></div>
{:else if sample}
  <div class="ow-pad"><State text="The page you choose appears here." /></div>
{:else}
  <div class="ow-pad"><State text="No page chosen yet." action="Choose a page" onclick={onsetup} /></div>
{/if}

<style>
  .ow-note { display: block; width: 100%; height: 100%; padding: 0; border: 0; background: none; color: var(--ink); font: inherit; font-size: 14px; line-height: 21px; resize: none; }
  .ow-note.is-large { font-size: 20px; line-height: 28px; }
  .ow-note.is-mono { font-family: var(--font-mono); font-size: 13px; line-height: 20px; }
  .ow-note:focus, input:focus { outline: none; }
  .ow-note::placeholder, input::placeholder { color: var(--ink-subtle); opacity: 1; }
  .ow-todo { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  ul { list-style: none; flex: 0 1 auto; min-height: 0; margin: 0; padding: 0; overflow: auto; }
  li { display: flex; align-items: center; justify-content: space-between; gap: var(--space-2); min-height: 34px; font-size: 14px; line-height: 20px; }
  li :global(label) { min-width: 0; overflow-wrap: anywhere; }
  li.is-done :global(label) { color: var(--ink-subtle); text-decoration: line-through; }
  .ow-quiet { color: var(--ink-muted); }
  li button { display: grid; place-items: center; flex: none; width: 28px; height: 28px; padding: 0; border: 0; border-radius: var(--radius-md); background: none; color: var(--ink-muted); cursor: pointer; opacity: 0; }
  li:hover button, li button:focus-visible { opacity: 1; }
  li button:hover { background: var(--hover); color: var(--ink); }
  @media (hover: none) { li button { opacity: 1; } }
  form { flex: none; display: flex; align-items: center; gap: var(--space-2); color: var(--ink-subtle); }
  .ow-todo form { height: 34px; }
  /* In line with the boxes above. */
  .ow-todo form :global(svg) { width: 18px; }
  input { flex: 1; min-width: 0; height: 100%; padding: 0; border: 0; background: none; color: var(--ink); font: inherit; font-size: 14px; }
  .ow-search { height: 100%; gap: var(--space-3); padding: 0 var(--space-4); }
  .ow-search input { font-size: clamp(16px, 26cqh, 28px); }
  .ow-search input::-webkit-search-cancel-button { display: none; }
  .ow-pic { display: block; height: 100%; }
  .ow-pic:focus-visible { outline: 2px solid var(--focus); outline-offset: -2px; }
  img { display: block; width: 100%; height: 100%; }
  .ow-pad { padding: var(--space-4); }
  .ow-page { height: 100%; overflow: hidden; background: white; }
  iframe { display: block; border: 0; transform-origin: top left; }
</style>

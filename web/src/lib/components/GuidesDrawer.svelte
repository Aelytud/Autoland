<script lang="ts">
  import { Badge, Button, ConfirmDialog, Drawer, EmptyState, ErrorState, Input, ListSkeleton, Select, TagInput, errorMessage, pushToast, Reveal } from '@aelytud/kronos-ui';
  import { portalApi } from '$lib/api/portal.js';
  import { loadPortal } from '$lib/state/portal.svelte.js';
  import type { GuideEntry, PortalApp } from '$lib/types/portal.js';
  import { webAddress } from '$lib/widgets/catalog.js';

  /** Where admins write what the people of a group find under "Where does it go?". */
  interface Props {
    open: boolean;
    apps: PortalApp[];
  }
  let { open = $bindable(), apps }: Props = $props();

  let guides = $state.raw<GuideEntry[] | null>(null);
  let groups = $state.raw<string[]>([]);
  let problem = $state<string | null>(null);

  const EMPTY = { title: '', description: '', badge: '', appSlug: '', destinationName: '', url: '', groups: [] as string[], sortOrder: '0' };
  /** `null` shows the list. */
  let form = $state<typeof EMPTY | null>(null);
  let editingId = $state<string | null>(null);
  let isTried = $state(false);
  let isSaving = $state(false);
  let deleting = $state<GuideEntry | null>(null);
  let isDeleting = $state(false);

  const missing = $derived({
    title: form && !form.title.trim() ? 'Say what it is for' : undefined,
    destinationName: form && !form.destinationName.trim() ? 'Give the place a name' : undefined,
    url: form && !form.appSlug && !webAddress(form.url) ? 'Enter a web address' : undefined
  });

  async function load(): Promise<void> {
    problem = null;
    try {
      const answer = await portalApi.getGuides(true);
      guides = answer.guides;
      groups = answer.availableGroups;
    } catch (e) {
      problem = errorMessage(e);
    }
  }
  $effect(() => {
    if (open) void load();
    else form = null;
  });

  function start(g?: GuideEntry): void {
    editingId = g?.id ?? null;
    isTried = false;
    form = g ? { title: g.title, description: g.description ?? '', badge: g.badge ?? '', appSlug: g.appSlug ?? '', destinationName: g.destinationName, url: g.url ?? '', groups: [...g.groups], sortOrder: String(g.sortOrder) } : { ...EMPTY, groups: [] };
  }
  function pickApp(slug: string): void {
    if (!form) return;
    const app = apps.find((a) => a.slug === slug);
    const isUntouched = !form.destinationName || apps.some((a) => a.name === form!.destinationName);
    form.appSlug = slug;
    if (app && isUntouched) form.destinationName = app.name;
  }
  async function save(): Promise<void> {
    isTried = true;
    if (!form || missing.title || missing.destinationName || missing.url) return;
    isSaving = true;
    try {
      const app = apps.find((a) => a.slug === form!.appSlug);
      const entry = {
        title: form.title.trim(),
        description: form.description.trim() || null,
        badge: form.badge.trim() || null,
        appSlug: form.appSlug || null,
        destinationName: form.destinationName.trim(),
        url: app?.launchUrl ?? webAddress(form.url),
        groups: form.groups,
        sortOrder: Math.round(Number(form.sortOrder)) || 0
      };
      await (editingId ? portalApi.updateGuide(editingId, entry) : portalApi.createGuide(entry));
      pushToast({ title: editingId ? 'Guide saved' : 'Guide added', tone: 'success' });
      form = null;
      await Promise.all([load(), loadPortal(false)]);
    } catch (e) {
      pushToast({ title: 'The guide could not be saved', description: errorMessage(e), tone: 'danger' });
    } finally {
      isSaving = false;
    }
  }
  async function remove(): Promise<void> {
    if (!deleting) return;
    isDeleting = true;
    try {
      await portalApi.deleteGuide(deleting.id);
      pushToast({ title: 'Guide deleted' });
      deleting = null;
      await Promise.all([load(), loadPortal(false)]);
    } catch (e) {
      pushToast({ title: 'The guide could not be deleted', description: errorMessage(e), tone: 'danger' });
    } finally {
      isDeleting = false;
    }
  }
</script>

<Drawer title={form ? (editingId ? 'Edit guide' : 'New guide') : 'Where does it go?'} description={form ? undefined : 'Tell people where shared things belong, for example the album of the family. Each group sees its own.'} bind:open size="md">
  {#if form}
    <form id="guide-form" class="gd-form" onsubmit={(e) => { e.preventDefault(); void save(); }}>
      <Input bind:value={form.title} label="What goes there" placeholder="Photos of the summer party" maxlength={120} error={isTried ? missing.title : undefined} />
      <Input bind:value={form.description} label="Hint" optional placeholder="Upload them to the shared album" maxlength={240} />
      <Select value={form.appSlug} label="Where" options={[{ value: '', label: 'Another web address' }, ...apps.map((a) => ({ value: a.slug, label: a.name }))]} onchange={pickApp} />
      <Reveal when={!form.appSlug}><Input bind:value={form.url} label="Address" placeholder="https://" error={isTried ? missing.url : undefined} /></Reveal>
      <Input bind:value={form.destinationName} label="Name of the place" placeholder="Immich" maxlength={80} error={isTried ? missing.destinationName : undefined} />
      <TagInput bind:value={form.groups} suggestions={groups} label="Groups that see it" placeholder="Everyone" />
      <div class="gd-pair">
        <Input bind:value={form.badge} label="Label" optional placeholder="25 GB free" maxlength={40} />
        <Input bind:value={form.sortOrder} type="number" label="Position" hint="Lower comes first" />
      </div>
    </form>
  {:else if problem}
    <ErrorState title="The guides could not be loaded" description={problem} onretry={() => void load()} />
  {:else if !guides}
    <ListSkeleton rows={4} />
  {:else}
    <ul>
      {#each guides as g (g.id)}
        <li>
          <div>
            <strong>{g.title}{#if g.badge}<Badge tone="neutral">{g.badge}</Badge>{/if}</strong>
            <span>{g.destinationName}, for {g.groups.length ? g.groups.join(', ') : 'everyone'}</span>
          </div>
          <Button size="sm" variant="ghost" onclick={() => start(g)}>Edit</Button>
          <Button size="sm" variant="ghost" onclick={() => (deleting = g)}>Delete</Button>
        </li>
      {:else}
        <li><EmptyState title="No guides yet" description="Add the first one below." /></li>
      {/each}
    </ul>
  {/if}
  {#snippet footer()}
    {#if form}
      <Button variant="ghost" onclick={() => (form = null)}>Back</Button>
      <Button variant="primary" type="submit" form="guide-form" loading={isSaving}>{editingId ? 'Save' : 'Add guide'}</Button>
    {:else}
      <Button variant="ghost" onclick={() => (open = false)}>Close</Button>
      <Button variant="primary" icon="plus" onclick={() => start()}>New guide</Button>
    {/if}
  {/snippet}
</Drawer>

<ConfirmDialog
  open={deleting !== null}
  title={deleting ? `Delete “${deleting.title}”?` : ''}
  description="It disappears from the start page of everyone who sees it."
  confirmLabel="Delete guide"
  tone="danger"
  loading={isDeleting}
  onclose={() => {
    if (!isDeleting) deleting = null;
  }}
  onconfirm={() => void remove()}
/>

<style>
  .gd-form { display: flex; flex-direction: column; gap: var(--space-4); }
  .gd-pair { display: grid; grid-template-columns: minmax(0, 2fr) minmax(0, 1fr); gap: var(--space-3); }
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: flex; align-items: center; gap: var(--space-1); padding: var(--space-3) 0; font-size: 14px; line-height: 20px; }
  li:first-child { padding-top: 0; }
  li + li { border-top: 1px solid var(--line); }
  li > div { flex: 1; display: flex; flex-direction: column; min-width: 0; }
  strong { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2); font-weight: 500; }
  li span { font-size: 13px; line-height: 18px; color: var(--ink-muted); }
</style>

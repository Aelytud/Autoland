<script lang="ts">
  import { Skeleton } from '@aelytud/kronos-ui';

  /** Stands in for the content until it is there, with the same shape. */
  interface Props {
    shape?: 'rows' | 'figures' | 'posters' | 'big';
    rowHeight?: number;
  }
  let { shape = 'rows', rowHeight = 36 }: Props = $props();
  const WIDTHS = [72, 54, 64, 46, 68, 58, 50, 62];
</script>

<div class="ld is-{shape}" aria-busy="true" aria-label="Loading">
  {#if shape === 'rows'}
    {#each WIDTHS as w, i (i)}
      <span class="ld-row" style:height="{rowHeight}px"><Skeleton shape="block" height={12} width="{w}%" /></span>
    {/each}
  {:else if shape === 'figures'}
    {#each { length: 4 }, i (i)}
      <span class="ld-figure"><Skeleton shape="block" height={12} width={64} /><Skeleton shape="block" height={20} width={88} /></span>
    {/each}
  {:else if shape === 'posters'}
    {#each { length: 8 }, i (i)}
      <span class="ld-poster"><Skeleton shape="block" height="100%" width="100%" /></span>
    {/each}
  {:else}
    <Skeleton shape="block" height={34} width={92} /><Skeleton shape="block" height={12} width="60%" />
  {/if}
</div>

<style>
  .ld { height: 100%; overflow: hidden; }
  .ld-row { display: flex; align-items: center; }
  .is-figures { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); align-content: start; gap: var(--space-4); }
  .ld-figure { display: flex; flex-direction: column; gap: var(--space-2); }
  .is-posters { container-type: size; display: flex; gap: var(--space-3); }
  .ld-poster { flex: none; height: calc(100cqh - 42px); aspect-ratio: 2 / 3; }
  .is-big { display: flex; flex-direction: column; gap: var(--space-2); }
</style>

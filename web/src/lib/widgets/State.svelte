<script lang="ts">
  import { Button } from '@aelytud/kronos-ui';

  /** What a widget says when it has nothing to show: a sentence and at most one thing to do. */
  interface Props {
    text: string;
    action?: string;
    href?: string;
    target?: string;
    onclick?: () => void;
  }
  let { text, action, href, target, onclick }: Props = $props();
</script>

<div class="st">
  <p>{text}</p>
  {#if action && href}
    <a class="u-btn u-btn-secondary u-btn-sm" {href} {target} rel={target ? 'noopener noreferrer' : undefined}><span class="u-btn-label">{action}</span></a>
  {:else if action && onclick}
    <Button size="sm" {onclick}>{action}</Button>
  {/if}
</div>

<style>
  .st { display: flex; flex-direction: column; align-items: flex-start; gap: var(--space-2); max-height: 100%; overflow: auto; font-size: 14px; line-height: 20px; }
  p { margin: 0; color: var(--ink-muted); }
</style>

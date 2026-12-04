<script lang="ts">
  import type { ClockFormat } from '../types/autoland.js';

  interface Props {
    username: string;
    clockFormat: ClockFormat;
    showStatsSummary: boolean;
    appCount: number;
    healthyCount: number;
    probedCount: number;
  }

  let {
    username,
    clockFormat,
    showStatsSummary,
    appCount,
    healthyCount,
    probedCount
  }: Props = $props();

  let now = $state(new Date());

  $effect(() => {
    const timer = setInterval(() => {
      now = new Date();
    }, 15000);
    return () => clearInterval(timer);
  });

  const greeting = $derived.by(() => {
    const hour = now.getHours();
    if (hour < 12) return 'Good morning';
    if (hour < 18) return 'Good afternoon';
    return 'Good evening';
  });

  const timeLabel = $derived(
    new Intl.DateTimeFormat(undefined, {
      hour: '2-digit',
      minute: '2-digit',
      hour12: clockFormat === '12h'
    }).format(now)
  );

  const dateLabel = $derived(
    new Intl.DateTimeFormat(undefined, {
      weekday: 'long',
      month: 'short',
      day: 'numeric'
    }).format(now)
  );
</script>

<section class="e-greeting">
  <div>
    <div style="font-size: 16px; line-height: 24px; font-weight: 500">
      {greeting}, {username}
    </div>
    {#if showStatsSummary}
      <div class="u-muted" style="font-size: 13px">
        <span class="u-num">{appCount}</span>
        {appCount === 1 ? 'application' : 'applications'} available
        {#if probedCount > 0}
          · <span class="u-num">{healthyCount}/{probedCount}</span> healthy
        {/if}
      </div>
    {/if}
  </div>
  <div style="text-align: right">
    <div class="e-greeting-clock">{timeLabel}</div>
    <div class="u-muted" style="font-size: 13px">{dateLabel}</div>
  </div>
</section>

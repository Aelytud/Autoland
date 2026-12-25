<script lang="ts">
  /** Counts down. When it ends is kept with the widget, so it goes on after a reload and on every device. */
  import { Button, pushToast } from '@aelytud/kronos-ui';
  import { untrack } from 'svelte';
  import { flag, num } from './catalog.js';

  interface Props {
    config: Record<string, unknown>;
    look: string;
    title: string;
    name: string;
    onconfig?: (config: Record<string, unknown>) => void;
  }
  let { config, look, title, name, onconfig }: Props = $props();

  const whole = $derived(Math.min(1440, Math.max(1, num(config, 'minutes', 25))) * 60_000);
  /** Set while it runs. */
  const endsAt = $derived(num(config, 'endsAt', 0));
  /** What is left while it is paused. */
  const kept = $derived(Math.min(whole, num(config, 'left', 0)));
  let now = $state(Date.now());
  const left = $derived(endsAt ? Math.min(whole, Math.max(0, endsAt - now)) : kept || whole);
  const isRunning = $derived(endsAt > now);
  const isOver = $derived(endsAt > 0 && !isRunning);

  $effect(() => {
    if (!endsAt) return;
    const wasRunning = endsAt > Date.now();
    now = Date.now();
    if (!wasRunning) return;
    const timer = setInterval(() => {
      now = Date.now();
      if (now < endsAt) return;
      clearInterval(timer);
      untrack(ring);
    }, 250);
    return () => clearInterval(timer);
  });

  let sound: AudioContext | null = null;
  function ring(): void {
    pushToast({ title: name ? `${name}: time is up` : 'Time is up', tone: 'success' });
    if (!flag(config, 'sound', true)) return;
    try {
      sound ??= new AudioContext();
      for (const [i, pitch] of [660, 880, 660, 880].entries()) {
        const at = sound.currentTime + i * 0.28;
        const tone = sound.createOscillator(), loud = sound.createGain();
        tone.frequency.value = pitch;
        loud.gain.setValueAtTime(0.0001, at);
        loud.gain.exponentialRampToValueAtTime(0.16, at + 0.02);
        loud.gain.exponentialRampToValueAtTime(0.0001, at + 0.24);
        tone.connect(loud).connect(sound.destination);
        tone.start(at);
        tone.stop(at + 0.25);
      }
    } catch {
      // No sound here; the message is there.
    }
  }
  $effect(() => () => void sound?.close());

  const set = (patch: Record<string, unknown>) => onconfig?.({ ...config, ...patch });
  function start(): void {
    // Browsers allow sound only after a click, so it is prepared here.
    if (flag(config, 'sound', true)) sound ??= new AudioContext();
    now = Date.now();
    set({ endsAt: now + (isOver ? whole : left), left: 0 });
  }
  const pause = () => set({ endsAt: 0, left });
  const reset = () => set({ endsAt: 0, left: 0 });

  const text = $derived.by(() => {
    const s = Math.ceil(left / 1000);
    const h = Math.floor(s / 3600);
    const mm = String(Math.floor((s % 3600) / 60)).padStart(2, '0'), ss = String(s % 60).padStart(2, '0');
    return h ? `${h}:${mm}:${ss}` : `${mm}:${ss}`;
  });
  const isTouched = $derived(endsAt > 0 || kept > 0);
</script>

<div class="tm is-{look}" class:is-long={text.length > 5}>
  {#if name && !title}<span class="tm-name">{name}</span>{/if}
  <div class="tm-face">
    {#if look === 'ring'}
      <svg viewBox="0 0 100 100" aria-hidden="true">
        <circle cx="50" cy="50" r="46" class="tm-track" />
        <circle cx="50" cy="50" r="46" class="tm-left" pathLength="100" stroke-dasharray="{(left / whole) * 100} 100" transform="rotate(-90 50 50)" class:is-gone={left === 0} />
      </svg>
    {/if}
    <time role="timer" aria-label="{text} left">{text}</time>
  </div>
  <div class="tm-acts">
    {#if isRunning}<Button size="sm" onclick={pause}>Pause</Button>{:else}<Button size="sm" onclick={start}>{isOver ? 'Again' : isTouched ? 'Go on' : 'Start'}</Button>{/if}
    {#if isTouched}<Button size="sm" variant="ghost" onclick={reset}>Reset</Button>{/if}
  </div>
</div>

<style>
  .tm { container-type: size; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: var(--space-2); height: 100%; min-height: 0; }
  .tm-name { flex: none; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 13px; line-height: 18px; color: var(--ink-muted); }
  .tm-face { position: relative; display: grid; place-items: center; min-height: 0; }
  time { font-size: clamp(22px, min(26cqw, 100cqh - 48px), 200px); line-height: 1.1; font-weight: 600; letter-spacing: -0.02em; font-variant-numeric: tabular-nums; }
  .is-long time { font-size: clamp(20px, min(19cqw, 100cqh - 48px), 160px); }
  .is-ring .tm-face { flex: 1; aspect-ratio: 1; max-width: 100%; }
  .is-ring time { position: absolute; font-size: clamp(18px, min(20cqw, 100cqh * 0.17), 110px); }
  svg { display: block; width: 100%; height: 100%; }
  circle { fill: none; stroke-width: 3; }
  .tm-track { stroke: var(--line-strong); }
  .tm-left { stroke: var(--ink); stroke-linecap: round; }
  .tm-left.is-gone { stroke: none; }
  .tm-acts { flex: none; display: flex; gap: var(--space-1); }
</style>

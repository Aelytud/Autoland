/** Another app answered with "not signed in". */
export class SignInNeeded extends Error {}
/** The app is there, but this person may not see that part of it. */
export class NotAllowed extends Error {}
/** No answer at all: the app is down, or it does not let this page read from it. */
export class NoAnswer extends Error {}

export interface Live<T> {
  readonly data: T | null;
  readonly error: Error | null;
  retry(): void;
}

/**
 * Loads something for as long as the component is on the page, again after `every` ms and when the
 * tab comes back. A `null` key loads nothing. After an error the last answer stays.
 */
export function live<T>(key: () => string | null, load: (key: string) => Promise<T>, every: number): Live<T> {
  let data = $state.raw<T | null>(null);
  let error = $state.raw<Error | null>(null);
  let again = () => {};
  const current = $derived(key());
  $effect(() => {
    const asked = current;
    data = null;
    error = null;
    if (asked === null) return;
    let isGone = false;
    let last = 0;
    async function run(): Promise<void> {
      if (document.hidden) return;
      last = Date.now();
      try {
        const answer = await load(asked!);
        if (isGone) return;
        data = answer;
        error = null;
      } catch (e) {
        if (!isGone) error = e instanceof Error ? e : new Error(String(e));
      }
    }
    again = () => void run();
    again();
    const timer = setInterval(again, every);
    // Coming back to the tab asks again, unless the answer is still fresh.
    const back = () => {
      if (Date.now() - last > Math.min(every, 20_000)) again();
    };
    document.addEventListener('visibilitychange', back);
    return () => {
      isGone = true;
      clearInterval(timer);
      document.removeEventListener('visibilitychange', back);
    };
  });
  return {
    get data() {
      return data;
    },
    get error() {
      return error;
    },
    retry() {
      error = null;
      again();
    }
  };
}

/** Asks another app of this domain with the person's own session there, so its rights apply. */
export async function askApp<T>(launchUrl: string, path: string): Promise<T> {
  let res: Response;
  try {
    res = await fetch(new URL(path, launchUrl), { credentials: 'include', signal: AbortSignal.timeout(10_000) });
  } catch {
    throw new NoAnswer();
  }
  if (res.status === 401) throw new SignInNeeded();
  if (res.status === 403) throw new NotAllowed();
  if (!res.ok || !res.headers.get('content-type')?.includes('json')) throw new NoAnswer();
  return (await res.json()) as T;
}

/** The time, for components that show it; `step` in ms. */
export function clock(step: () => number): { readonly now: Date } {
  let now = $state.raw(new Date());
  $effect(() => {
    const every = step();
    let timer: ReturnType<typeof setTimeout>;
    const tick = () => {
      now = new Date();
      timer = setTimeout(tick, every - (Date.now() % every));
    };
    tick();
    return () => clearTimeout(timer);
  });
  return {
    get now() {
      return now;
    }
  };
}

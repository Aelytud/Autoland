import { ASCII_STYLES, type AsciiStyle, type AsciiStyleId } from '@aelytud/kronos-ui';

// Backport the KronosUI style while the launcher pins 0.11.3.
const style: AsciiStyle = {
  id: 'constellation',
  name: 'Constellation',
  idea: 'Drifting beacons linked by dotted orbital paths.',
  init(cols, rows, rnd) {
    return Array.from({ length: Math.min(100, Math.ceil(cols * rows / 170)) },
      () => ({ x: rnd() * cols, y: rnd() * rows, phase: rnd() * Math.PI * 2 }));
  },
  frame(put, cols, rows, t, seeds: { x: number; y: number; phase: number }[]) {
    const stars = seeds.map(({ x, y, phase }) => ({
      x: Math.round(x + 3 * Math.cos(phase + t * 0.22)),
      y: Math.round(y + 1.5 * Math.sin(phase + t * 0.22)),
      phase
    }));
    for (const [i, a] of stars.entries()) {
      for (const b of stars.slice(i + 1)) {
        const dx = b.x - a.x, dy = b.y - a.y;
        const length = Math.hypot(dx * 0.52, dy);
        if (length >= 12) continue;
        const steps = Math.ceil(length);
        for (let k = 1; k < steps; k++) {
          const u = k / steps;
          const arc = Math.sin(u * Math.PI) * 0.12;
          put(Math.round(a.x + dx * u - dy * arc), Math.round(a.y + dy * u + dx * arc * 0.3),
            '·', (1 - length / 12) * 0.8);
        }
      }
    }
    for (const { x, y, phase } of stars) {
      put(x, y, phase < 2 ? '+' : '*', 0.78 + 0.22 * Math.sin(phase + t));
    }
  }
};
export const constellation = style.id as AsciiStyleId;
if (!ASCII_STYLES.some(s => s.id === constellation)) {
ASCII_STYLES.push({ ...style, id: constellation });
}

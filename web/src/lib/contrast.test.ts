import assert from 'node:assert/strict';
import { test } from 'node:test';
import { brightness, brightnessOf, pageVeil, veilFor } from './contrast.ts';

/** WCAG contrast of a grey against white or black text. */
function contrast(grey: number, text: 0 | 1): number {
  const lin = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
  const [a, b] = [lin(grey) + 0.05, text + 0.05];
  return Math.max(a, b) / Math.min(a, b);
}

test('text reads on every picture, however bright, and at every dimming', () => {
  for (let light = 0; light <= 1; light += 0.05) {
    for (const wish of [0, 0.3, 0.9]) {
      const veil = veilFor(0, light, wish, true);
      assert.ok(contrast(light * (1 - veil.alpha), 1) >= 4.5, `white on ${light}`);
      assert.ok(veil.alpha >= wish);
    }
  }
});

test('colours get the text that suits them', () => {
  for (const pair of [['#000000', '#000000'], ['#ffffff', '#ffffff'], ['#ffd166', '#ff9f43'], ['#1d3b53', '#7a4b63'], ['#000000', '#ffffff']]) {
    const [a, b] = pair.map(brightness) as [number, number];
    const veil = veilFor(Math.min(a, b), Math.max(a, b), 0);
    for (const c of [a, b]) {
      const ground = veil.isDark ? c * (1 - veil.alpha) : c + (1 - c) * veil.alpha;
      assert.ok(contrast(ground, veil.isDark ? 1 : 0) >= 4.5, `${pair}`);
    }
  }
});

test('a few bright pixels do not count', () => {
  const pixels = Array.from({ length: 100 }, (_, i) => (i < 95 ? [51, 51, 51, 255] : [255, 255, 255, 255])).flat();
  assert.ok(Math.abs(brightnessOf(pixels)[1] - 0.2) < 0.01);
  assert.deepEqual(brightnessOf([]), [0, 1]);
});

test('a picture behind the whole page leaves the quiet text readable too', () => {
  for (let v = 0; v <= 1; v += 0.1) {
    const dark = pageVeil(false, 0, v, 0);
    assert.ok(v * (1 - dark) + 0.05 * dark <= 0.2001);
    const light = pageVeil(true, v, 1, 0);
    assert.ok(v * (1 - light) + 0.94 * light >= 0.7999);
  }
  assert.equal(pageVeil(false, 0, 0.1, 0.4), 0.4);
});

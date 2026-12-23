import { ASCII_STYLES, type AsciiStyle, type AsciiStyleId } from '@aelytud/kronos-ui';

function register(style: AsciiStyle): AsciiStyleId {
  const id = style.id as AsciiStyleId;
  if (!ASCII_STYLES.some(s => s.id === id)) ASCII_STYLES.push({ ...style, id });
  return id;
}

export const horizon = register({
  id: 'portal-horizon', name: 'Horizon', idea: 'A drifting field of luminous particles in perspective.',
  frame(put, cols, rows, t) {
    for (let i = 0; i < 22; i++) {
      const z = ((i + t * 0.48) % 22) / 22;
      const span = 0.34 + z * 0.86;
      for (let j = -cols; j <= cols; j += 2) {
        const x = cols / 2 + j * span;
        const wave = Math.sin(j * 0.063 + t * 0.36 + z * 4) + Math.cos(j * 0.031 - z * 6);
        const y = rows * (0.19 + 0.88 * z * z + wave * 0.09);
        const light = (0.25 + z * 0.55) * Math.min(1, z * 8);
        put(x, y, j % 16 === 0 ? '+' : z > 0.7 ? ':' : '.', light);
      }
    }
  }
});

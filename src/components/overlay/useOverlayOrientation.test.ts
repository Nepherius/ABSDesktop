import { describe, expect, it } from 'vitest';
import { computeNextOverlayOrientation } from './useOverlayOrientation';

describe('computeNextOverlayOrientation', () => {
  it('defaults to horizontal strip for wide compact geometry', () => {
    expect(computeNextOverlayOrientation(420, 68, false)).toBe(false);
  });

  it('switches to vertical card when tall enough and aspect exceeds 1.15x', () => {
    expect(computeNextOverlayOrientation(190, 260, false)).toBe(true);
    // Below minimum vertical room (200px) stays horizontal
    expect(computeNextOverlayOrientation(140, 180, false)).toBe(false);
  });

  it('applies hysteresis band between 1.02x and 1.15x to prevent layout flicker', () => {
    // 200x215 is 1.075x height/width: stays horizontal if horizontal, stays vertical if vertical
    expect(computeNextOverlayOrientation(200, 215, false)).toBe(false);
    expect(computeNextOverlayOrientation(200, 215, true)).toBe(true);

    // Resized wider than height -> exits vertical cleanly
    expect(computeNextOverlayOrientation(260, 220, true)).toBe(false);
  });
});

/**
 * Pure vibrant palette extraction from raw RGB/RGBA pixel buffers.
 */

export function rgbToHex(r: number, g: number, b: number): string {
  const toHex = (n: number) =>
    Math.max(0, Math.min(255, Math.round(n)))
      .toString(16)
      .padStart(2, "0");
  return `#${toHex(r)}${toHex(g)}${toHex(b)}`;
}

export function vibrancyScore(r: number, g: number, b: number): number {
  const rn = r / 255;
  const gn = g / 255;
  const bn = b / 255;
  const max = Math.max(rn, gn, bn);
  const min = Math.min(rn, gn, bn);
  const delta = max - min;
  const saturation = max > 1e-5 ? delta / max : 0;

  // Filter out near-blacks, muddy grays, and washed-out whites
  if (max < 0.16 || saturation < 0.2 || (max > 0.94 && saturation < 0.28)) {
    return 0;
  }

  const lumWeight = 1 - Math.abs(max - 0.65) * 0.55;
  return saturation * Math.max(0.2, lumWeight);
}

interface ColorBucket {
  rSum: number;
  gSum: number;
  bSum: number;
  count: number;
}

export function extractVibrantColorsFromPixels(
  pixels: Uint8Array,
  channels: number,
  fallback: [string, string] = ["#38bdf8", "#a855f7"],
): [string, string] {
  if (channels < 3 || pixels.length < channels) {
    return fallback;
  }

  // Quantize into 5-bit per channel buckets (32x32x32) to group similar tones
  const buckets = new Map<number, ColorBucket>();
  const step = channels * 2; // Sample every 2nd pixel for speed

  for (let i = 0; i + 2 < pixels.length; i += step) {
    const r = pixels[i];
    const g = pixels[i + 1];
    const b = pixels[i + 2];

    if (channels === 4 && pixels[i + 3] < 128) continue;

    const key = ((r >> 3) << 10) | ((g >> 3) << 5) | (b >> 3);
    const existing = buckets.get(key);
    if (existing) {
      existing.rSum += r;
      existing.gSum += g;
      existing.bSum += b;
      existing.count += 1;
    } else {
      buckets.set(key, { rSum: r, gSum: g, bSum: b, count: 1 });
    }
  }

  if (buckets.size === 0) return fallback;

  const ranked = Array.from(buckets.values())
    .map((bucket) => {
      const r = bucket.rSum / bucket.count;
      const g = bucket.gSum / bucket.count;
      const b = bucket.bSum / bucket.count;
      const vib = vibrancyScore(r, g, b);
      // Combine vibrancy with population weight so tiny 1-pixel noise doesn't win
      const score = vib * Math.log2(bucket.count + 2);
      return { r, g, b, vib, score };
    })
    .sort((a, b) => b.score - a.score);

  const primary = ranked[0];
  if (!primary || primary.vib === 0) {
    return fallback;
  }

  // Pick a secondary color with noticeable perceptual distance from primary
  const secondary =
    ranked.slice(1).find((c) => {
      if (c.vib <= 0.05) return false;
      const dist =
        Math.abs(c.r - primary.r) +
        Math.abs(c.g - primary.g) +
        Math.abs(c.b - primary.b);
      return dist > 85;
    }) ?? ranked[1];

  const primaryHex = rgbToHex(primary.r, primary.g, primary.b);
  const secondaryHex = secondary
    ? rgbToHex(secondary.r, secondary.g, secondary.b)
    : rgbToHex(
        Math.min(255, primary.r * 0.7 + 55),
        Math.min(255, primary.g * 0.5 + 75),
        Math.min(255, primary.b * 0.9 + 25),
      );

  return [primaryHex, secondaryHex];
}

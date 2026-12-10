/**
 * Pure audio bass-extraction and envelope smoothing helpers.
 */

export function computeBassLevel(bars: readonly number[]): number {
  if (!bars || bars.length === 0) return 0;
  // Take the lowest ~25% of bars (corresponding to 20Hz - 150Hz sub-bass & bass)
  const bassCount = Math.max(1, Math.min(6, Math.ceil(bars.length * 0.25)));
  let sum = 0;
  let peak = 0;
  for (let i = 0; i < bassCount; i++) {
    const v = Math.max(0, Math.min(1, bars[i] ?? 0));
    sum += v;
    if (v > peak) peak = v;
  }
  const avg = sum / bassCount;
  // Blend average + peak for punchy yet calm atmospheric response
  return Math.min(1, avg * 0.65 + peak * 0.35);
}

export function stepBassEnvelope(current: number, target: number): number {
  const coeff = target > current ? 0.45 : 0.08;
  const next = current + (target - current) * coeff;
  return next < 0.002 ? 0 : Math.min(1, next);
}

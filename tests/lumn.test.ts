import assert from "node:assert/strict";
import test from "node:test";
import { computeBassLevel, stepBassEnvelope } from "../services/AudioEnvelope.ts";
import { extractVibrantColorsFromPixels, vibrancyScore } from "../services/ColorMath.ts";

test("vibrancyScore filters out darks, muddy grays, and washed-out whites", () => {
  assert.equal(vibrancyScore(12, 12, 12), 0);
  assert.equal(vibrancyScore(120, 120, 120), 0);
  assert.equal(vibrancyScore(250, 248, 249), 0);
  assert.ok(vibrancyScore(235, 64, 155) > 0.4);
});

test("extractVibrantColorsFromPixels picks two vibrant colors over gray background", () => {
  const pixels: number[] = [];
  // 40 muddy gray pixels
  for (let i = 0; i < 40; i++) pixels.push(90, 90, 90);
  // 16 vibrant cyan pixels
  for (let i = 0; i < 16; i++) pixels.push(30, 200, 245);
  // 16 vibrant magenta pixels
  for (let i = 0; i < 16; i++) pixels.push(235, 50, 175);

  const [primary, secondary] = extractVibrantColorsFromPixels(
    new Uint8Array(pixels),
    3,
  );
  assert.notEqual(primary, "#5a5a5a");
  assert.notEqual(secondary, "#5a5a5a");
  assert.notEqual(primary, secondary);
});

test("computeBassLevel isolates low-end bars and stepBassEnvelope decays to 0", () => {
  const bassBars = [0.8, 0.7, 0.6, 0.1, 0.0, 0.0, 0.0, 0.0];
  const level = computeBassLevel(bassBars);
  assert.ok(level > 0.5);

  let env = stepBassEnvelope(0, level);
  assert.ok(env > 0.2);

  for (let i = 0; i < 120; i++) {
    env = stepBassEnvelope(env, 0);
  }
  assert.equal(env, 0);
});

import assert from 'node:assert/strict';
import { mapPad, startGamepad } from '../src/lib/gamepad.js';

// Builds a standard-mapping pad: buttons is { index: true } for pressed ones.
const pad = (buttons = {}, axes = [0, 0]) => ({
  buttons: Array.from({ length: 16 }, (_, i) => ({ pressed: !!buttons[i] })),
  axes,
});

// Press edge: A fires Enter once, holding does not repeat it.
let r = mapPad(null, pad({ 0: true }));
assert.deepEqual(r.keys, ['Enter']);
r = mapPad(r, pad({ 0: true }));
assert.deepEqual(r.keys, []);
r = mapPad(r, pad({}));
r = mapPad(r, pad({ 0: true }));
assert.deepEqual(r.keys, ['Enter']);

// Left stick past the threshold gives ArrowLeft.
assert.deepEqual(mapPad(null, pad({}, [-0.9, 0])).keys, ['ArrowLeft']);

// Several buttons at once, in button index order.
assert.deepEqual(mapPad(null, pad({ 0: true, 1: true, 12: true })).keys, ['Enter', 'Escape', 'ArrowUp']);

// Y (3) is not a keyboard key any more: it yields the 'menu' pad event, once per press.
r = mapPad(null, pad({ 3: true }));
assert.deepEqual(r.keys, []);
assert.deepEqual(r.pads, ['menu']);
r = mapPad(r, pad({ 3: true }));
assert.deepEqual(r.pads, []);

// Start (9) and Select (8) give 'settings' and 'stats'; no letter keys.
assert.deepEqual(mapPad(null, pad({ 9: true })).pads, ['settings']);
assert.deepEqual(mapPad(null, pad({ 8: true })).pads, ['stats']);
assert.deepEqual(mapPad(null, pad({ 3: true, 9: true, 8: true })).keys, []);

// U8: an unfocused window gets no keys/pad events from the loop, but state is still tracked.
{
  let focus = false, cb, sent = [], p = pad({ 0: true });
  Object.defineProperty(globalThis, 'navigator', { value: { getGamepads: () => [p] }, configurable: true });
  globalThis.requestAnimationFrame = f => ((cb = f), 1);
  globalThis.cancelAnimationFrame = () => {};
  globalThis.KeyboardEvent = class { constructor(t, o) { this.key = o.key; } };
  globalThis.CustomEvent = class { constructor(t, o) { this.detail = o.detail; } };
  globalThis.window = { dispatchEvent: e => sent.push(e.key ?? e.detail) };
  globalThis.document = { hasFocus: () => focus, activeElement: null };
  const stop = startGamepad();
  cb(0); // A held while unfocused: nothing sent
  assert.deepEqual(sent, []);
  focus = true; cb(16); // still held, no new press edge
  assert.deepEqual(sent, []);
  p = pad(); cb(32); p = pad({ 0: true }); cb(48); // release, press with focus
  assert.deepEqual(sent, ['Enter']);
  stop();
}

console.log('gamepad tests ok');

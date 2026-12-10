// Gamepad input: maps "standard" Gamepad API pads to keyboard keys.

// Button index -> KeyboardEvent.key (standard mapping).
const BUTTONS = {
  0: 'Enter', // A
  1: 'Escape', // B
  12: 'ArrowUp',
  13: 'ArrowDown',
  14: 'ArrowLeft',
  15: 'ArrowRight',
};

// Button index -> app event name (CustomEvent 'pad', detail = name).
const PAD = { 3: 'menu', 9: 'settings', 8: 'stats' }; // Y, Start, Select

const DIRS = ['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'];

// Pure: returns { state, keys }. state = currently pressed keys,
// keys = keys to send on the press edge only (pressed now, not before).
// pads = app event names (PAD) on the press edge only.
export function mapPad(prev, pad) {
  const now = {};
  for (const [i, key] of Object.entries(BUTTONS)) {
    if (pad.buttons[i]?.pressed) now[key] = true;
  }
  for (const [i, name] of Object.entries(PAD)) {
    if (pad.buttons[i]?.pressed) now[`pad:${name}`] = true;
  }
  const [x = 0, y = 0] = pad.axes ?? [];
  if (x < -0.5) now.ArrowLeft = true;
  if (x > 0.5) now.ArrowRight = true;
  if (y < -0.5) now.ArrowUp = true;
  if (y > 0.5) now.ArrowDown = true;

  const before = prev?.state ?? {};
  const fresh = Object.keys(now).filter(k => !before[k]);
  const keys = fresh.filter(k => !k.startsWith('pad:'));
  const pads = fresh.filter(k => k.startsWith('pad:')).map(k => k.slice(4));
  return { state: now, keys, pads };
}

// Starts the polling loop. Returns a function that stops it.
export function startGamepad() {
  if (typeof navigator === 'undefined' || !navigator.getGamepads) return () => {};

  const prev = new Map(); // pad index -> last mapPad result
  const reps = new Map(); // pad index -> Map(direction -> { start, last })
  let raf = 0;
  let running = true;

  // U8: while the window is unfocused (e.g. a game is running) keep tracking state but send nothing.
  const fire = key =>
    document.hasFocus() && (document.activeElement ?? window).dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true }));
  const firePad = detail => document.hasFocus() && window.dispatchEvent(new CustomEvent('pad', { detail }));

  const frame = now => {
    navigator.getGamepads().forEach((pad, i) => {
      if (!pad) {
        prev.delete(i);
        reps.delete(i);
        return;
      }
      const r = mapPad(prev.get(i) ?? null, pad);
      prev.set(i, r);
      for (const key of r.keys) fire(key);
      for (const name of r.pads) firePad(name);

      // Hold-to-repeat for directions: first repeat after 400 ms, then every 120 ms.
      const rep = reps.get(i) ?? new Map();
      reps.set(i, rep);
      for (const key of DIRS) {
        if (!r.state[key]) {
          rep.delete(key);
          continue;
        }
        const e = rep.get(key);
        if (!e) {
          rep.set(key, { start: now, last: now });
        } else if (now - e.start >= 400 && now - e.last >= 120) {
          fire(key);
          e.last = now;
        }
      }
    });
    if (running) raf = requestAnimationFrame(frame);
  };

  raf = requestAnimationFrame(frame);
  return () => {
    running = false;
    cancelAnimationFrame(raf);
  };
}

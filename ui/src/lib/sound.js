// Synthesized UI sounds (Web Audio, no files). Off by default; the choice lives in localStorage.
let ctx, noise, verb;
let on = typeof localStorage !== 'undefined' && localStorage.sound === '1';
export const isOn = () => on;
export function setOn(v) { on = v; localStorage.sound = v ? '1' : '0'; if (v) open(); }

/** Runs fn(ctx, now) when sounds are on; no audio device = silence. */
function play(fn) {
  if (!on) return;
  try {
    ctx ??= new AudioContext();
    if (ctx.state === 'suspended') ctx.resume();
    fn(ctx, ctx.currentTime);
  } catch { /* no audio device: stay silent */ }
}

const noiseBuf = c => noise ??= (() => {
  const b = c.createBuffer(1, c.sampleRate, c.sampleRate), d = b.getChannelData(0);
  for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
  return b;
})();

/** Reverb impulse: ~1.5 s of noise with exponential decay. */
const reverb = c => verb ??= (() => {
  const n = Math.floor(c.sampleRate * 1.5), b = c.createBuffer(2, n, c.sampleRate);
  for (let ch = 0; ch < 2; ch++) { const d = b.getChannelData(ch); for (let i = 0; i < n; i++) d[i] = (Math.random() * 2 - 1) * Math.exp(-4.6 * i / n); }
  const v = c.createConvolver(); v.buffer = b; v.connect(c.destination);
  return v;
})();

/** Filtered noise burst: filter sweeps f0 -> f1 over `len` s, gain envelope peaks at `vol`. */
function burst(c, t, { type, f0, f1, len, vol, q = 1 }) {
  const s = c.createBufferSource(), f = c.createBiquadFilter(), g = c.createGain();
  s.buffer = noiseBuf(c); f.type = type; f.Q.value = q;
  f.frequency.setValueAtTime(f0, t); f.frequency.exponentialRampToValueAtTime(f1, t + len);
  g.gain.setValueAtTime(0.0001, t);
  g.gain.exponentialRampToValueAtTime(vol, t + len * 0.3);
  g.gain.exponentialRampToValueAtTime(0.0001, t + len);
  s.connect(f).connect(g).connect(c.destination);
  s.start(t); s.stop(t + len + 0.02);
}

/** One soft voice with slow attack; also feeds the reverb when `wet`. */
function voice(c, t, freq, type, { vol, atk, len, wet }) {
  const o = c.createOscillator(), g = c.createGain();
  o.type = type; o.frequency.value = freq;
  g.gain.setValueAtTime(0.0001, t);
  g.gain.exponentialRampToValueAtTime(vol, t + atk);
  g.gain.exponentialRampToValueAtTime(0.0001, t + len);
  o.connect(g); g.connect(c.destination); if (wet) g.connect(reverb(c));
  o.start(t); o.stop(t + len + 0.02);
}

export const move = () => play((c, t) => burst(c, t, { type: 'bandpass', f0: 2500, f1: 2500, len: 0.018, vol: 0.05, q: 2 }));
export const open = () => play((c, t) => burst(c, t, { type: 'bandpass', f0: 500, f1: 3000, len: 0.18, vol: 0.05 }));
export const close = () => play((c, t) => burst(c, t, { type: 'bandpass', f0: 3000, f1: 500, len: 0.18, vol: 0.05 }));
export const start = () => play((c, t) => [392, 494, 587].forEach((f, i) => {
  voice(c, t + i * 0.05, f, 'triangle', { vol: 0.03, atk: 0.25, len: 1.6, wet: true });
  voice(c, t + i * 0.05, f, 'sine', { vol: 0.025, atk: 0.25, len: 1.6, wet: true });
}));
export const stop = () => play((c, t) => [523, 392].forEach((f, i) => voice(c, t + i * 0.16, f, 'sine', { vol: 0.05, atk: 0.03, len: 0.5, wet: false })));

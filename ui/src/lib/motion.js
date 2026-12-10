// Motion helpers. Durations/easings come from design/tokens.css (--dur-1..4, --ease-*).
// Reduced motion = OS preference OR manual override (setReduced). The override also zeroes --dur-* on <html>,
// so pure-CSS transitions follow it too, and adds the `rm` class for keyframe animations.
let override = false;
const DEFAULT_MS = [0, 70, 120, 180, 260];

export function setReduced(v) {
  override = !!v;
  const r = document.documentElement;
  r.classList.toggle('rm', override);
  for (let n = 1; n <= 4; n++) override ? r.style.setProperty('--dur-' + n, '0ms') : r.style.removeProperty('--dur-' + n);
}
export const reduced = () => override || matchMedia('(prefers-reduced-motion: reduce)').matches;

export function dur(n) {
  if (reduced()) return 0;
  const v = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--dur-' + n));
  return Number.isFinite(v) ? v : DEFAULT_MS[n] ?? 0;
}
/** CSS easing string, e.g. ease('spring') -> "cubic-bezier(...)" (for WAAPI / CSS). */
export const ease = (name = 'out') => getComputedStyle(document.documentElement).getPropertyValue('--ease-' + name).trim() || 'ease';

/** Same easing as a JS function t -> t (svelte transitions/animate:flip want a function, not a string). */
export function easeFn(name = 'out') {
  const m = ease(name).match(/cubic-bezier\(([^)]+)\)/);
  if (!m) return t => t;
  const [x1, y1, x2, y2] = m[1].split(',').map(Number);
  const c = (a, b, t) => 3 * a * (1 - t) ** 2 * t + 3 * b * (1 - t) * t * t + t ** 3;
  return x => {
    if (x <= 0 || x >= 1) return x;
    let lo = 0, hi = 1, t = x;
    for (let i = 0; i < 24; i++) { const cx = c(x1, x2, t); if (Math.abs(cx - x) < 1e-5) break; cx < x ? (lo = t) : (hi = t); t = (lo + hi) / 2; }
    return c(y1, y2, t);
  };
}

export const buzz = p => { try { navigator.vibrate?.(p); } catch { /* unsupported */ } };

/** Svelte action: pointerdown ripple. The node needs position:relative + overflow:hidden. */
export function ripple(node) {
  const down = e => {
    if (reduced() || e.button) return;
    const r = node.getBoundingClientRect(), d = Math.max(r.width, r.height) * 2.2, s = document.createElement('span');
    const st = s.style;
    st.position = 'absolute'; st.borderRadius = '50%'; st.background = 'currentColor'; st.pointerEvents = 'none';
    st.width = st.height = d + 'px'; st.left = e.clientX - r.left - d / 2 + 'px'; st.top = e.clientY - r.top - d / 2 + 'px';
    node.append(s);
    s.animate([{ transform: 'scale(0)', opacity: .18 }, { transform: 'scale(1)', opacity: 0 }], { duration: dur(4), easing: ease('out'), fill: 'forwards' }).onfinish = () => s.remove();
  };
  node.addEventListener('pointerdown', down);
  return { destroy: () => node.removeEventListener('pointerdown', down) };
}

/** Restartable horizontal shake (no-op under reduced motion). */
export function shake(node) {
  if (!node || reduced()) return;
  const k = x => ({ transform: `translateX(${x}px)` });
  node.animate([k(0), k(-2), k(4), k(-8), k(8), k(-8), k(8), k(-8), k(4), k(-2), k(0)], { duration: 420, easing: 'cubic-bezier(.36,.07,.19,.97)' });
}

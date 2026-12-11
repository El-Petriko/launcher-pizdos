// Same-area logo sizing: a 3:1 logo at scale 1 is H tall (H = --lh in the caller's CSS); wider logos get shorter, squarer ones taller,
// so all logos weigh the same on screen. Sets --lf = sqrt(3 * w/h) (width in H units) and --ls = the per-game step.
// CSS: width: calc(var(--lh) * var(--lf, 3) * var(--ls, 1)); max-height: calc(var(--lh) * 1.25 * var(--ls, 1)).
export const STEPS = [[0.75, 'S'], [1, 'M'], [1.25, 'L'], [1.5, 'XL']];

export function logoFit(img, scale = 1) {
  const set = () => {
    img.style.setProperty('--ls', scale ?? 1);
    if (img.naturalWidth) img.style.setProperty('--lf', Math.sqrt((3 * img.naturalWidth) / img.naturalHeight));
  };
  img.addEventListener('load', set);
  set();
  return { update(s) { scale = s; set(); }, destroy() { img.removeEventListener('load', set); } };
}

// Cheap "blur": draw the art tiny on a <canvas>; CSS stretches it (object-fit: cover). No filter: blur() per frame.
// Svelte action: use:blurBg={{ src, w }}   (w = canvas width in px; ~48 strong blur, ~160 light)
export function blurBg(canvas, { src, w }) {
  let cur;
  const paint = (src, w) => {
    cur = src;
    const img = new Image();
    img.onload = () => {
      if (cur !== src) return;
      // .noblur (no GPU for blur): keep the sharp image, capped, only darkened
      const sharp = document.documentElement.classList.contains('noblur');
      const W = sharp ? Math.min(img.naturalWidth, 1280) : w;
      const H = Math.max(1, Math.round((W * img.naturalHeight) / img.naturalWidth));
      const ctx = canvas.getContext('2d');
      canvas.width = W; canvas.height = H;
      ctx.imageSmoothingQuality = 'high';
      if (sharp) ctx.drawImage(img, 0, 0, W, H);
      else { // two shrink passes: smoother than one big jump
        const mid = document.createElement('canvas');
        mid.width = W * 3; mid.height = H * 3;
        mid.getContext('2d').drawImage(img, 0, 0, W * 3, H * 3);
        ctx.drawImage(mid, 0, 0, W, H);
        ctx.globalAlpha = .3; ctx.globalCompositeOperation = 'saturation'; ctx.fillStyle = 'hsl(0 100% 50%)';
        ctx.fillRect(0, 0, W, H);
        ctx.globalAlpha = 1; ctx.globalCompositeOperation = 'source-over';
      }
      ctx.fillStyle = `rgb(0 0 0 / ${sharp ? .55 : w > 100 ? .45 : .5})`; // static darkening, not a filter
      ctx.fillRect(0, 0, W, H);
    };
    img.src = src;
  };
  paint(src, w);
  return { update: p => paint(p.src, p.w), destroy: () => (cur = null) };
}

// WCAG relative luminance of #rrggbb
export function luminance(hex) {
  const [r, g, b] = [1, 3, 5].map(i => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

// text color on top of an accent background
export const accentFg = hex => (luminance(hex) > 0.45 ? '#0c1016' : '#ffffff');

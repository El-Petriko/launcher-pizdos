<script>
  // Simple paint over the game's logo (phone-markup style): brush, eraser, colour, size, undo; Salvează writes it as the logo.
  // The canvas is the logo plus a margin, so strokes can go past its edges; the saved logo is trimmed (game::set_logo).
  // props: slug, name, accent (default brush colour), onsaved(), onclose().
  import { Brush, Eraser, Undo2, RotateCcw, LoaderCircle, TriangleAlert } from '@lucide/svelte';
  import * as api from '../api.js';
  import Dialog from './Dialog.svelte';

  let { slug, name, accent = '#ffffff', onsaved, onclose } = $props();
  let open = $state(true);
  let tool = $state('brush');
  let color = $state(accent);
  let size = $state(12);
  let busy = $state(false);
  let err = $state('');
  let undos = $state(0);
  let cv, base;
  let ctx = $state(null); // reactive: Salvează waits for the canvas // base = the canvas as loaded (Începe din nou)
  const stack = []; // ImageData snapshots before each stroke, max 30
  let last = null;

  async function init() {
    const url = await api.logoBlobUrl(slug);
    const img = url ? await new Promise((ok, no) => { const i = new Image(); i.onload = () => ok(i); i.onerror = no; i.src = url; }).catch(() => null) : null;
    const [w, h] = img ? [img.naturalWidth, img.naturalHeight] : [900, 300];
    const m = Math.round(Math.max(w, h) * 0.12); // room to draw around the logo
    cv.width = w + 2 * m; cv.height = h + 2 * m;
    ctx = cv.getContext('2d', { willReadFrequently: true });
    if (img) ctx.drawImage(img, m, m);
    if (url?.startsWith('blob:')) URL.revokeObjectURL(url);
    base = ctx.getImageData(0, 0, cv.width, cv.height);
  }
  $effect(() => { init().catch(e => (err = String(e))); });

  const at = e => { const r = cv.getBoundingClientRect(); return [(e.clientX - r.left) * cv.width / r.width, (e.clientY - r.top) * cv.height / r.height]; };
  // size is in screen pixels: the stroke looks the same however much the canvas is scaled down
  const lw = () => size * cv.width / cv.getBoundingClientRect().width;
  function line(a, b) {
    ctx.globalCompositeOperation = tool === 'eraser' ? 'destination-out' : 'source-over';
    ctx.strokeStyle = ctx.fillStyle = color; ctx.lineWidth = lw(); ctx.lineCap = ctx.lineJoin = 'round';
    ctx.beginPath();
    if (a === b) { ctx.arc(...a, ctx.lineWidth / 2, 0, 2 * Math.PI); ctx.fill(); } // a tap: dot (a zero-length line draws nothing)
    else { ctx.moveTo(...a); ctx.lineTo(...b); ctx.stroke(); }
  }
  function down(e) {
    if (!ctx || busy) return;
    try { cv.setPointerCapture(e.pointerId); } catch {} // strokes keep going outside the canvas
    stack.push(ctx.getImageData(0, 0, cv.width, cv.height)); if (stack.length > 30) stack.shift(); undos = stack.length;
    last = at(e); line(last, last);
  }
  function move(e) {
    if (!last) return;
    const ce = e.getCoalescedEvents?.();
    for (const p of ce?.length ? ce : [e]) { const q = at(p); line(last, q); last = q; }
  }
  const up = () => (last = null);
  function undo() { if (stack.length) { ctx.putImageData(stack.pop(), 0, 0); undos = stack.length; } }
  function reset() { stack.push(ctx.getImageData(0, 0, cv.width, cv.height)); undos = stack.length; ctx.putImageData(base, 0, 0); }
  async function save() {
    busy = true; err = '';
    try {
      const blob = await new Promise((ok, no) => cv.toBlob(b => (b ? ok(b) : no('nu pot exporta desenul')), 'image/png'));
      await api.saveLogoPng(slug, blob);
      await onsaved?.(); open = false;
    } catch (e) { err = String(e); } finally { busy = false; }
  }
  function key(e) {
    if (e.ctrlKey && e.key.toLowerCase() === 'z') { e.preventDefault(); undo(); }
  }
</script>

<svelte:window onkeydown={key} />

<Dialog bind:open wide locked={busy} title="Desenează pe logo · {name}" {onclose}>
  <div class="lp">
    <div class="bar">
      <button class="ch" class:on={tool === 'brush'} onclick={() => (tool = 'brush')} title="Pensulă"><Brush size={15} /> Pensulă</button>
      <button class="ch" class:on={tool === 'eraser'} onclick={() => (tool = 'eraser')} title="Radieră"><Eraser size={15} /> Radieră</button>
      <label class="col" title="Culoare"><input type="color" bind:value={color} onchange={() => (tool = 'brush')} aria-label="Culoare" /></label>
      <label class="sz">Mărime <input type="range" min="2" max="60" bind:value={size} aria-label="Mărime pensulă" /><span class="dot" style="--d:{size}px; --c:{tool === 'eraser' ? 'transparent' : color}"></span></label>
      <span class="sp"></span>
      <button class="ch" onclick={undo} disabled={!undos} title="Anulează (Ctrl+Z)"><Undo2 size={15} /></button>
      <button class="ch" onclick={reset} title="Începe din nou"><RotateCcw size={15} /></button>
    </div>
    <div class="board">
      <canvas bind:this={cv} class:er={tool === 'eraser'} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}></canvas>
    </div>
    {#if busy}<p class="st"><LoaderCircle size={16} class="spin" /> Se salvează…</p>{/if}
    {#if err}<p class="st err"><TriangleAlert size={15} /> {err}</p>{/if}
  </div>
  {#snippet actions()}
    <button class="btn" onclick={() => (open = false)} disabled={busy}>Renunță</button>
    <button class="btn primary" onclick={save} disabled={busy || !ctx}>Salvează ca logo</button>
  {/snippet}
</Dialog>

<style>
  :global(dialog.wide:has(.lp)) { width: min(900px, calc(100vw - 32px)) }
  :global(dialog:has(.lp)) { backdrop-filter: none; background: var(--surface) }
  .lp { display: flex; flex-direction: column; gap: var(--s-3) }
  .bar { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; color: var(--fg-2); font-size: 12px }
  .sp { flex: 1 }
  .ch { display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 12px; border: 0; border-radius: 999px; background: rgb(255 255 255 / .06); color: var(--fg-2); font-size: 12px; cursor: pointer }
  .ch:hover:not(:disabled) { background: rgb(255 255 255 / .14) }
  .ch:disabled { opacity: .4; cursor: default }
  .ch.on { color: var(--fg); background: color-mix(in srgb, var(--acc) 28%, transparent); box-shadow: 0 0 0 1px color-mix(in srgb, var(--acc) 60%, transparent) }
  .col input { width: 34px; height: 30px; padding: 0; border: 0; border-radius: 8px; background: none; cursor: pointer }
  .sz { display: flex; align-items: center; gap: 8px }
  .sz input { width: 110px; accent-color: var(--acc) }
  .dot { width: var(--d); height: var(--d); max-width: 30px; max-height: 30px; border-radius: 50%; background: var(--c); box-shadow: 0 0 0 1px var(--fg-2) }
  .board { display: grid; place-items: center; max-height: 60vh; padding: 8px; border-radius: var(--r-3); background: repeating-conic-gradient(#2a303a 0 25%, #1c2129 0 50%) 0 0 / 16px 16px }
  canvas { max-width: 100%; max-height: calc(60vh - 16px); touch-action: none; cursor: crosshair; outline: 1px dashed rgb(255 255 255 / .15) }
  canvas.er { cursor: cell }
  .st { display: flex; align-items: center; gap: 8px; margin: 0; font-size: 13px }
  .err { color: var(--danger) }
</style>

<script>
  // P3: end-of-session card (replaces the "Jucat ..." toast). Disappears after ~6 s or on click.
  import { onMount } from 'svelte';
  import { fly, fade } from 'svelte/transition';
  import * as api from '../api.js';
  import { fmtTime } from '../list.js';
  import { dur, easeFn } from '../motion.js';
  let { g, secs, artV = 0, onclose } = $props();
  onMount(() => { const t = setTimeout(onclose, 6000); return () => clearTimeout(t); });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="sc" onclick={onclose} in:fly|global={{ y: 24, duration: dur(4), easing: easeFn() }} out:fade|global={{ duration: dur(3) }} style="--c: {g.accent}">
  <div class="cv">
    {#if g.has_cover}<img src={api.art(g.slug, 'cover', artV)} alt="" />
    {:else}<span class="ph">{g.name.split(' ').map(w => w[0]).join('').slice(0, 2)}</span>{/if}
  </div>
  <div class="tx">
    <span class="nm">{g.name}</span>
    <b>Sesiune: {fmtTime(secs)}</b>
    <span class="tot">Total: {fmtTime(g.playtime_secs)}</span>
  </div>
</div>

<style>
  .sc { position: fixed; right: var(--s-5); bottom: 88px; z-index: 90; display: flex; align-items: center; gap: var(--s-4); max-width: min(420px, calc(100vw - 32px)); padding: var(--s-3) var(--s-5) var(--s-3) var(--s-3); border-radius: var(--r-4); cursor: pointer; background: var(--surface); border: 1px solid var(--line); border-left: 3px solid var(--acc, var(--accent)); color: var(--fg); box-shadow: 0 14px 40px rgb(0 0 0 / .4) }
  .cv { flex: none; width: 56px; aspect-ratio: 2 / 3; border-radius: var(--r-2, 6px); overflow: hidden; background: var(--surface-2, #222) }
  .cv img { width: 100%; height: 100%; object-fit: cover; display: block }
  .ph { display: grid; place-items: center; height: 100%; font: 700 18px var(--font-display); color: color-mix(in srgb, var(--c) 35%, white) }
  .tx { display: grid; gap: 2px; min-width: 0 }
  .nm { color: var(--fg-2); font-size: 13px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
  b { font: 700 24px var(--font-display) }
  .tot { color: var(--fg-2); font-size: 14px; font-variant-numeric: tabular-nums }
</style>

<script>
  // P1: the cover flies from its card to the screen center (FLIP via WAAPI), then the overlay fades out by itself.
  import { onMount } from 'svelte';
  import { fade } from 'svelte/transition';
  import * as api from '../api.js';
  import { reduced, dur, ease } from '../motion.js';
  import { logoFit } from '../logo.js';
  let { g, from, artV = 0, onclose } = $props();
  let bg, cov, msg;
  onMount(() => {
    const t = setTimeout(onclose, 2200);
    if (!reduced()) {
      bg.animate({ opacity: [0, 1] }, { duration: 300, fill: 'backwards' });
      const r = cov.getBoundingClientRect();
      if (from && r.width) cov.animate(
        { transform: [`translate(${from.left - r.left}px, ${from.top - r.top}px) scale(${from.width / r.width}, ${from.height / r.height})`, 'none'] },
        { duration: 520, easing: ease('out') });
      else cov.animate({ opacity: [0, 1] }, { duration: 300 });
      msg.animate({ opacity: [1, .35, 1] }, { duration: 1100, iterations: 2, delay: 400, fill: 'backwards' });
    }
    return () => clearTimeout(t);
  });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="lo" onclick={onclose} out:fade|global={{ duration: dur(3) || 1 }}>
  <div class="dim" bind:this={bg}></div>
  <div class="box">
    <div class="cov" bind:this={cov} style="--c: {g.accent}">
      {#if g.has_cover}<img src={api.art(g.slug, 'cover', artV)} alt="" />
      {:else}<span class="ph">{g.name.split(' ').map(w => w[0]).join('').slice(0, 3)}</span>{/if}
    </div>
    {#if g.has_logo}<img class="logo" src={api.art(g.slug, 'logo', artV)} alt={g.name} use:logoFit={g.logo_scale} />{:else}<h2>{g.name}</h2>{/if}
    <p bind:this={msg}>Se pornește…</p>
  </div>
</div>

<style>
  .lo { position: fixed; inset: 0; z-index: 60; display: grid; place-items: center; cursor: pointer }
  .dim { position: absolute; inset: 0; background: rgb(6 8 12 / .88) }
  .box { position: relative; display: grid; justify-items: center; gap: var(--s-4) }
  .cov { width: min(280px, 30vw); aspect-ratio: 2 / 3; transform-origin: 0 0; border-radius: var(--r-4); overflow: hidden; background: var(--surface); box-shadow: 0 24px 80px rgb(0 0 0 / .6), 0 0 80px color-mix(in srgb, var(--acc) 35%, transparent) }
  .cov img { width: 100%; height: 100%; object-fit: cover; display: block }
  .ph { display: grid; place-items: center; height: 100%; font: 700 64px var(--font-display); letter-spacing: .04em; color: color-mix(in srgb, var(--c) 35%, white) }
  .logo { --lh: 80px; width: calc(var(--lh) * var(--lf, 3) * var(--ls, 1)); max-width: 60vw; max-height: calc(var(--lh) * 1.25 * var(--ls, 1)); object-fit: contain }
  h2 { margin: 0; font: 700 32px var(--font-display); color: var(--fg); text-align: center }
  p { margin: 0; color: var(--fg-2); font-size: 15px; letter-spacing: .04em }
</style>

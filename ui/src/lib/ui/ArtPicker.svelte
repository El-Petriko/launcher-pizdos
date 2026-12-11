<script>
  // Cover/hero/logo picker: SteamGridDB game -> gallery -> select (preview only) -> Aplică saves.
  // props: kind 'cover'|'hero'|'logo', slug, name, sgdb (id or ''), current (url of the image now, or null), bg (url of the game's hero/cover, behind the logo preview),
  // scale (logo size step now), onsgdb(id) when the user picks a game, onapplied(scale) after a successful save, onclose().
  // Logos are previewed trimmed (api.logoPreview), exactly as they will be saved, at the chosen size step.
  import { Search, LoaderCircle, TriangleAlert, FileImage } from '@lucide/svelte';
  import * as api from '../api.js';
  import Dialog from './Dialog.svelte';
  import { logoFit, STEPS } from '../logo.js';

  let { kind, slug, name, sgdb = '', current = null, bg = null, scale = 1, onsgdb, onapplied, onclose } = $props();
  const logo = kind === 'logo';
  const hero = kind !== 'cover'; // hero and logo previews are a mini app screen
  let open = $state(true);
  let q = $state(name);
  let hits = $state([]);
  let gid = $state(+sgdb || null);
  let images = $state([]);
  let loading = $state(false);
  let err = $state('');
  let style = $state('');
  let sel = $state(null); // { url, src, width, height, file? }; nothing is saved before apply()
  let raw = $state(false); // hero preview without the app's effects
  let applying = $state(false);
  let sc = $state(scale); // logo size step being previewed
  const changed = $derived(!!sel || (logo && sc !== scale));
  let gal;
  let token = 0; // ignores stale responses

  const styles = $derived([...new Set(images.map(i => i.style).filter(Boolean))]);
  const shown = $derived(style ? images.filter(i => i.style === style) : images);
  const off = $derived(sel && kind === 'cover' && sel.width && Math.abs(sel.width / sel.height - 2 / 3) > 0.03);

  async function search() {
    const t = ++token; loading = true; err = '';
    try { const r = await api.sgdbSearch(q.trim()); if (t !== token) return; hits = r; if (!r.length) err = 'Niciun joc găsit.'; else if (gid === null) await load(r[0].id, t); }
    catch (e) { if (t === token) err = String(e); } finally { if (t === token) loading = false; }
  }
  async function load(id, t = ++token) {
    gid = id; loading = true; err = ''; images = []; style = '';
    try { const r = await api.sgdbImages(id, kind); if (t === token) images = r; }
    catch (e) { if (t === token) err = String(e); } finally { if (t === token) loading = false; }
  }
  function pickGame(h) { onsgdb?.(h.id); load(h.id); }
  let ptok = 0;
  /** Logo: swaps the selection's src for its trimmed local copy (what Aplică will save). */
  async function trimmed(s, url, path) {
    if (!logo) return;
    const t = ++ptok;
    try { const p = await api.logoPreview(slug, url, path); if (p && t === ptok && sel === s) { s.file = p; s.src = api.fileUrl(p); s.width = 0; } }
    catch (e) { if (t === ptok) err = String(e); }
  }
  const choose = i => { sel = { url: i.url, src: i.url, width: i.width, height: i.height }; trimmed(sel, i.url, null); };
  async function fromFile() {
    try { const p = await api.browse('image'); if (p) { sel = { file: p, src: api.fileUrl(p), width: 0, height: 0 }; trimmed(sel, null, p); } } catch (e) { err = String(e); }
  }
  async function apply() {
    if (!changed || applying) return;
    applying = true; err = '';
    try {
      if (sel) await (sel.file ? api.setArtFile(slug, kind, sel.file) : api.setArtUrl(slug, kind, sel.url));
      if (logo && sc !== scale) await api.setLogoScale(slug, sc);
      await onapplied?.(sc); open = false;
    } catch (e) { err = String(e); } finally { applying = false; }
  }

  // start: given id -> images straight away (search is still available); else search by name
  if (gid !== null) load(gid); else search();

  function key(e) {
    if (e.target instanceof HTMLInputElement) return;
    if (e.key === 'Enter') { if (!(e.target instanceof HTMLButtonElement) && changed) { e.preventDefault(); apply(); } return; }
    const c = getComputedStyle(gal).gridTemplateColumns.split(' ').length;
    const d = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: c, ArrowUp: -c }[e.key];
    if (d === undefined || !shown.length) return;
    e.preventDefault();
    const i = Math.min(shown.length - 1, Math.max(0, shown.findIndex(x => x.url === sel?.url) + d));
    choose(shown[i]);
    gal.children[i]?.scrollIntoView({ block: 'nearest' });
  }
  const dim = s => (s?.width ? `${s.width}×${s.height}` : '');
</script>

<svelte:window onkeydown={key} />

{#snippet shot(src, label, extra)}
  <figure>
    {#if hero}
      <div class="screen" class:raw={raw && !logo}>
        {#if logo ? bg : src}<img src={logo ? bg : src} alt="" />{/if}
        {#if !raw || logo}
          <div class="shade"></div>
          <div class="ov">
            {#if logo && src}<img class="lg" {src} alt={name} use:logoFit={extra ? sc : scale} onload={e => { if (extra && sel?.file && !sel.width) { sel.width = e.currentTarget.naturalWidth; sel.height = e.currentTarget.naturalHeight; } }} />{:else}<b>{name}</b>{/if}
            <span class="pl">▶ Joacă</span>
          </div>
        {/if}
      </div>
    {:else}
      <div class="card">{#if src}<img src={src} alt="" onload={e => { if (extra && sel?.file && !sel.width) { sel.width = e.currentTarget.naturalWidth; sel.height = e.currentTarget.naturalHeight; } }} />{:else}<span class="none">fără</span>{/if}</div>
    {/if}
    <figcaption>{label}{#if extra && sel}<span class="res"> · {dim(sel) || '…'}</span>{/if}</figcaption>
  </figure>
{/snippet}

<Dialog bind:open wide locked={applying} title={logo ? 'Alege logo' : hero ? 'Alege hero' : 'Alege copertă'} {onclose}>
  <div class="ap">
    <form class="srch" onsubmit={e => { e.preventDefault(); search(); }}>
      <Search size={15} /><input bind:value={q} placeholder="Caută jocul pe SteamGridDB…" spellcheck="false" aria-label="Caută jocul" />
      <button class="btn" type="submit" disabled={loading || !q.trim()}>Caută</button>
    </form>
    {#if hits.length}
      <div class="chips">
        {#each hits as h}<button class="ch" class:on={h.id === gid} onclick={() => pickGame(h)}>{h.name}{h.year ? ` (${h.year})` : ''}</button>{/each}
      </div>
    {/if}
    {#if styles.length > 1}
      <div class="chips">
        <button class="ch" class:on={!style} onclick={() => (style = '')}>Toate</button>
        {#each styles as s}<button class="ch" class:on={style === s} onclick={() => (style = s)}>{s}</button>{/each}
      </div>
    {/if}
    <div class="main">
      <div class="gwrap">
        <div class="gal" class:hero class:logo bind:this={gal}>
          {#each shown as i (i.url)}
            <button class="th" class:on={sel?.url === i.url} onclick={() => choose(i)} title="{i.style ?? ''} · {i.width}×{i.height} · scor {i.score}">
              <img src={i.thumb} alt="" loading="lazy" />
            </button>
          {/each}
        </div>
        {#if loading}<p class="st"><LoaderCircle size={16} class="spin" /> Se încarcă…</p>
        {:else if err}<p class="st err"><TriangleAlert size={15} /> {err}</p>
        {:else if gid === null}<p class="st">Alege un joc de mai sus.</p>
        {:else if !shown.length}<p class="st">Nicio imagine.</p>{/if}
      </div>
      <aside class="prev" class:hero>
        {#if sel || (logo && current)}
          <div class="pair">
            {@render shot(current, 'Acum')}
            {@render shot(sel?.src ?? current, 'Nou', !!sel)}
          </div>
          {#if logo}
            <div class="chips steps" role="group" aria-label="Mărime logo">
              <span>Mărime</span>{#each STEPS as [v, l]}<button class="ch" class:on={sc === v} onclick={() => (sc = v)}>{l}</button>{/each}
            </div>
          {/if}
          {#if kind === 'hero'}<label class="chk"><input type="checkbox" bind:checked={raw} /> Fără efecte</label>{/if}
          {#if off}<p class="warn"><TriangleAlert size={14} /> Nu e ~2:3 ({dim(sel)}): va fi decupată.</p>{/if}
        {:else}
          <p class="st">Alege o imagine ca să vezi cum arată. Nimic nu se schimbă până apeși „Aplică”.</p>
        {/if}
      </aside>
    </div>
    {#if applying}<p class="st"><LoaderCircle size={16} class="spin" /> Se aplică…</p>{/if}
  </div>
  {#snippet actions()}
    <button class="btn left" onclick={fromFile} disabled={applying}><FileImage size={15} /> Din fișier…</button>
    <button class="btn" onclick={() => (open = false)} disabled={applying}>Renunță</button>
    <button class="btn primary" onclick={apply} disabled={!changed || applying}>Aplică</button>
  {/snippet}
</Dialog>

<style>
  :global(dialog.wide:has(.ap)) { width: min(900px, calc(100vw - 32px)) }
  /* V11: on top of the settings dialog: scrim only, no second backdrop-filter */
  :global(dialog:has(.ap)) { backdrop-filter: none; background: var(--surface) }
  .ap { display: flex; flex-direction: column; gap: var(--s-3) }
  .srch { display: flex; align-items: center; gap: 8px; color: var(--fg-2) }
  .srch input { flex: 1; height: 34px; padding: 0 10px; border: 0; border-radius: var(--r-2, 8px); background: var(--surface-2); color: var(--fg); font: 13px var(--font-mono); outline: 0 }
  .srch input:focus { box-shadow: 0 0 0 2px var(--acc) }
  .chips { display: flex; flex-wrap: wrap; gap: 6px }
  .ch { height: 28px; padding: 0 12px; border: 0; border-radius: 999px; background: rgb(255 255 255 / .06); color: var(--fg-2); font-size: 12px; cursor: pointer }
  .ch:hover { background: rgb(255 255 255 / .14) }
  .ch.on { color: var(--fg); background: color-mix(in srgb, var(--acc) 28%, transparent); box-shadow: 0 0 0 1px color-mix(in srgb, var(--acc) 60%, transparent) }
  .main { display: flex; gap: var(--s-4); align-items: flex-start }
  .gwrap { flex: 1; min-width: 0; max-height: 400px; overflow-y: auto }
  .gal { display: grid; grid-template-columns: repeat(auto-fill, minmax(96px, 1fr)); gap: 8px; padding: 3px }
  .gal.hero { grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)) }
  .th { padding: 0; border: 0; border-radius: var(--r-3); overflow: hidden; cursor: pointer; background: var(--surface-2); aspect-ratio: 2 / 3 }
  .hero .th { aspect-ratio: 16 / 9 }
  .logo .th { background: repeating-conic-gradient(#2a303a 0 25%, #1c2129 0 50%) 0 0 / 16px 16px }
  .logo .th img { object-fit: contain }
  .th img { width: 100%; height: 100%; object-fit: cover; display: block }
  .th:hover { filter: brightness(1.15) }
  .th.on { box-shadow: 0 0 0 3px var(--acc) }
  .prev { flex: none; width: 340px; display: flex; flex-direction: column; gap: var(--s-2) }
  .prev.hero { width: 360px }
  .pair { display: flex; gap: var(--s-3); justify-content: center }
  .prev.hero .pair { flex-direction: column }
  figure { margin: 0; text-align: center; font-size: 12px }
  figcaption { margin-top: 4px }
  .res { font-family: var(--font-mono) }
  .card { width: 150px; aspect-ratio: 2 / 3; border-radius: var(--r-4); overflow: hidden; background: var(--surface-2); box-shadow: 0 10px 28px -10px rgb(0 0 0 / .7) }
  .card img { width: 100%; height: 100%; object-fit: cover; display: block }
  .none { display: grid; place-items: center; height: 100%; color: var(--fg-2) }
  /* mini app screen: same recipe as .bg in App.svelte, scaled from a 1280 px wide window */
  .screen { --k: calc(100cqw / 1280); container-type: inline-size; position: relative; aspect-ratio: 16 / 9; overflow: hidden; border-radius: var(--r-3); background: var(--bg) }
  .screen > img { position: absolute; inset: calc(-60 * var(--k)); width: calc(100% + 120 * var(--k)); height: calc(100% + 120 * var(--k)); object-fit: cover; filter: blur(calc(6 * var(--k))) brightness(.55) }
  .screen.raw > img { inset: 0; width: 100%; height: 100%; filter: none }
  .shade { position: absolute; inset: 0; background: linear-gradient(90deg, rgb(12 16 22 / .85), rgb(12 16 22 / .2) 60%), linear-gradient(0deg, rgb(12 16 22 / .9), transparent 45%) }
  .ov { position: absolute; left: 7%; bottom: 12%; display: flex; flex-direction: column; align-items: flex-start; gap: calc(20 * var(--k)); text-align: left }
  .ov b { font-size: calc(60 * var(--k)); line-height: 1; font-weight: 600; letter-spacing: -.03em; color: var(--fg) }
  .lg { --lh: calc(100.8 * var(--k)); width: calc(var(--lh) * var(--lf, 3) * var(--ls, 1)); max-width: calc(1100 * var(--k)); max-height: calc(var(--lh) * 1.25 * var(--ls, 1)); object-fit: contain; object-position: left bottom; filter: drop-shadow(0 4px 12px rgb(0 0 0 / .5)) }
  .pl { padding: calc(10 * var(--k)) calc(30 * var(--k)); border-radius: 999px; background: var(--acc); color: #0c1016; font-weight: 600; font-size: calc(17 * var(--k)) }
  .steps { justify-content: center; align-items: center; font-size: 12px; color: var(--fg-2) }
  .steps .ch { min-width: 40px }
  .chk { display: flex; gap: 8px; align-items: center; font-size: 13px; justify-content: center; color: var(--fg) }
  .warn, .st { display: flex; align-items: center; gap: 8px; margin: 6px 0 0; font-size: 13px }
  .warn, .err { color: var(--warn, #f2a33a) }
  .err { color: var(--danger) }
  .st :global(svg) { flex: none }
  :global(.spin) { animation: spin 1s linear infinite }
  .left { margin-right: auto }
  @keyframes spin { to { transform: rotate(1turn) } }
</style>

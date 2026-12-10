<script>
  // props: x, y (viewport px, clamped inside), items, onclose.
  // item = { label, icon, run, checked (shows a tick), danger, sepBefore, disabled, title, sub: [item] } — a `sub` item expands in place (Prefix ›).
  // Keys (capture phase, so the page's own handler never sees them): Up/Down move, Enter runs, Right/Left expand/collapse, Escape closes.
  import { tick } from 'svelte';
  import { ChevronRight, Check } from '@lucide/svelte';
  let { x, y, items, onclose } = $props();
  let el = $state();
  let open = $state(null); // label of the expanded group
  let act = $state(0);
  let pos = $state({ left: x, top: y });

  const rows = $derived(items.flatMap(it => (it.sub && open === it.label ? [it, ...it.sub.map(s => ({ ...s, indent: true }))] : [it])));

  $effect(() => { // clamp inside the viewport; re-run when a group opens and the menu grows
    rows.length;
    if (!el) return;
    const w = el.offsetWidth, h = el.offsetHeight;
    pos = { left: Math.max(8, Math.min(x, innerWidth - w - 8)), top: Math.max(8, Math.min(y, innerHeight - h - 8)) };
  });
  $effect(() => { act; tick().then(() => el?.querySelectorAll('[role^=menuitem]')[act]?.focus({ preventScroll: true })); });

  function go(it) {
    if (it.disabled) return;
    if (it.sub) { open = open === it.label ? null : it.label; return; }
    onclose();
    it.run();
  }

  function onkey(e) {
    const k = e.key;
    if (!['ArrowDown', 'ArrowUp', 'ArrowRight', 'ArrowLeft', 'Enter', 'Escape'].includes(k)) return;
    e.preventDefault(); e.stopImmediatePropagation();
    const n = rows.length, it = rows[act];
    if (k === 'Escape') onclose();
    else if (k === 'ArrowDown') act = (act + 1) % n;
    else if (k === 'ArrowUp') act = (act - 1 + n) % n;
    else if (k === 'Enter') go(it);
    else if (k === 'ArrowRight' && it.sub && open !== it.label) open = it.label;
    else if (k === 'ArrowLeft' && open) { act = items.findIndex(i => i.label === open); open = null; }
  }
  $effect(() => { addEventListener('keydown', onkey, true); return () => removeEventListener('keydown', onkey, true); });
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="scrim" onclick={onclose} oncontextmenu={e => { e.preventDefault(); onclose(); }}></div>
<div class="cm" role="menu" bind:this={el} style="left:{pos.left}px; top:{pos.top}px">
  {#each rows as it, i}
    {#if it.sepBefore}<div class="sep" role="separator"></div>{/if}
    <button role={it.checked === undefined ? 'menuitem' : 'menuitemcheckbox'} aria-checked={it.checked} class:danger={it.danger} class:indent={it.indent} class:off={it.disabled} aria-disabled={it.disabled} title={it.title} tabindex={i === act ? 0 : -1}
      aria-haspopup={it.sub ? 'menu' : undefined} aria-expanded={it.sub ? open === it.label : undefined}
      onclick={() => go(it)} onmouseenter={() => (act = i)}>
      <it.icon size={16} /> <span>{it.label}</span>
      {#if it.checked}<Check size={15} />{/if}
      {#if it.sub}<ChevronRight size={15} class="chev {open === it.label ? 'o' : ''}" />{/if}
    </button>
  {/each}
</div>

<style>
  .scrim { position: fixed; inset: 0; z-index: 40 }
  .cm { position: fixed; z-index: 41; min-width: 230px; padding: 6px; border-radius: var(--r-4); background: rgb(19 25 34 / .88); backdrop-filter: blur(20px) saturate(1.4); box-shadow: var(--sh-3); animation: cm-in var(--dur-3) var(--ease-out) }
  button { display: flex; width: 100%; align-items: center; gap: 12px; padding: 9px 12px; border: 0; border-radius: var(--r-3); background: none; color: var(--fg); cursor: pointer; text-align: left; font: inherit; outline: 0 }
  button:hover, button:focus-visible { background: rgb(255 255 255 / .1) }
  button.indent { padding-left: 34px; font-size: 13px }
  button.off { opacity: .45; cursor: default }
  button.danger { color: var(--danger) }
  span { flex: 1 }
  .cm :global(.chev) { transition: transform var(--dur-2) }
  .cm :global(.chev.o) { transform: rotate(90deg) }
  .sep { height: 1px; margin: 5px 8px; background: rgb(255 255 255 / .1) }
  @keyframes cm-in { from { opacity: 0; transform: scale(.96) } }
</style>

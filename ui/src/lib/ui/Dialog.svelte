<script>
  // props: open (bindable), title, children (body snippet), actions (snippet with buttons), onclose,
  // wide (forms), locked (Esc and backdrop do nothing, e.g. while an install runs).
  // Native <dialog> + showModal(): Esc closes, click on the backdrop closes, scale-in on open.
  let { open = $bindable(false), title, children, actions, onclose, wide = false, locked = false } = $props();
  const uid = $props.id();
  let el;
  $effect(() => {
    if (open && !el.open) el.showModal();
    else if (!open && el.open) el.close();
  });
</script>

<!-- Esc is handled natively by <dialog>; the click handler only serves pointer users (backdrop = the dialog element itself). -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog bind:this={el} class:wide aria-labelledby="{uid}-t" oncancel={e => locked && e.preventDefault()} onclose={() => { open = false; onclose?.(); }} onclick={e => { if (e.target === el && !locked) open = false; }}>
  <div class="box">
    <h2 id="{uid}-t">{title}</h2>
    <div class="body">{@render children?.()}</div>
    {#if actions}<div class="actions">{@render actions()}</div>{/if}
  </div>
</dialog>

<style>
  dialog { padding: 0; border: 1px solid var(--line); border-radius: var(--r-4); background: var(--glass); backdrop-filter: blur(18px) saturate(1.2); color: var(--fg); box-shadow: inset 0 1px 0 var(--hi), 0 24px 60px -12px rgb(0 0 0 / .6); overflow: hidden; width: min(420px, calc(100vw - 32px)) }
  dialog.wide { width: min(600px, calc(100vw - 32px)) }
  dialog[open] { animation: dlg-in var(--dur-4) var(--ease-spring) }
  dialog::backdrop { background: rgb(4 6 10 / .6) }
  dialog[open]::backdrop { animation: bd-in var(--dur-4) var(--ease-out) }
  :global(html.noglass) dialog { background: var(--surface); backdrop-filter: none }
  .box { position: relative; padding: var(--s-5); display: flex; flex-direction: column; gap: var(--s-3) }
  .box::before { content: ""; position: absolute; inset: 0 0 auto 0; height: 2px; background: linear-gradient(90deg, var(--acc, var(--accent)), transparent) }
  h2 { margin: 0; font: 600 22px/1.25 var(--font-display); letter-spacing: .02em }
  .body { color: var(--fg-2); font-size: 14px }
  .actions { display: flex; justify-content: flex-end; gap: var(--s-2); margin-top: var(--s-2); flex-wrap: wrap }
  @keyframes dlg-in { from { opacity: 0; transform: scale(.94) translateY(8px) } }
  @keyframes bd-in { from { opacity: 0 } }
</style>

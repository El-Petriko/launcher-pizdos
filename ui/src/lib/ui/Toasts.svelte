<script>
  // Host: render once (App.svelte). Bottom center on narrow screens, bottom right at >=900px.
  import { fly } from 'svelte/transition';
  import { toasts, dismiss } from './toast.svelte.js';
  import { dur, easeFn } from '../motion.js';

  // Popover (top layer) so toasts show above modal <dialog>s; re-shown on a new toast to stay on top of a dialog opened later.
  let el = $state();
  $effect(() => {
    if (!el?.showPopover) return; // old WebKit: no popover, toasts stay in the page as before
    const top = toasts.list.at(-1)?.id;
    if (el.matches(':popover-open')) {
      if (top && document.querySelector('dialog[open]')) { el.hidePopover(); el.showPopover(); }
    } else el.showPopover();
  });
</script>

<div class="toasts" aria-live="polite" popover="manual" bind:this={el}>
  {#each toasts.list as t (t.id)}
    {@const Icon = t.icon}
    <div class="toast" role="status" out:fly={{ y: 8, duration: dur(2), easing: easeFn('io') }}>
      <span class="ok"><Icon size={17} strokeWidth={1.9} /></span>
      <span class="msg">{t.msg}</span>
      {#if t.action}
        <button type="button" onclick={() => { t.onAction?.(); dismiss(t.id); }}>{t.action}</button>
      {/if}
    </div>
  {/each}
</div>

<style>
  .toasts { position: fixed; top: auto; left: 0; right: 0; width: auto; height: auto; margin: 0; border: 0; background: none; color: inherit; overflow: visible; bottom: calc(var(--s-5) + env(safe-area-inset-bottom, 0px)); z-index: 100; display: flex; flex-direction: column-reverse; align-items: center; gap: var(--s-2); pointer-events: none; padding: 0 var(--s-4) }
  .toast { pointer-events: auto; display: flex; align-items: center; gap: var(--s-3); max-width: 100%; padding: 10px 10px 10px 14px; border-radius: var(--r-3); position: relative; overflow: hidden; background: var(--surface); border: 1px solid var(--line); color: var(--fg); box-shadow: 0 10px 30px rgb(var(--sh-c) / .3); font-size: 14px; font-weight: 500; animation: tin var(--dur-3) var(--ease-spring) }
  .toast::before { content: ""; position: absolute; inset: 0 auto 0 0; width: 3px; background: var(--acc, var(--accent)) }
  .ok { display: grid; color: var(--acc, var(--accent)) }
  .msg { min-width: 0 }
  button { border: 0; cursor: pointer; padding: 6px 10px; border-radius: var(--r-btn); color: var(--acc, var(--accent)); font-weight: 700; background: transparent }
  button:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px }
  @keyframes tin { from { opacity: 0; transform: translateY(16px) scale(.96) } }
  @media (min-width: 900px) { .toasts { left: auto; right: var(--s-5); align-items: flex-end; width: 360px; padding: 0 } }
</style>

<script>
  // Text input + native browse button(s). kinds: browse kinds, one button each ('file' | 'dir' | 'exe' | 'image').
  import { File, FolderOpen } from '@lucide/svelte';
  import * as api from '../api.js';
  import { toast } from './toast.svelte.js';
  // value: no fallback, optional TOML fields (cwd) arrive undefined
  let { value = $bindable(), kinds = ['dir'], placeholder = '', disabled = false } = $props();
  const both = $derived(kinds.length > 1);
  async function pick(kind) {
    try { const p = await api.browse(kind, value || null); if (p) value = p; } catch (e) { toast(String(e)); }
  }
</script>

<div class="pi">
  <input bind:value {placeholder} {disabled} spellcheck="false" />
  {#each kinds as k}
    {@const Icon = k === 'file' || k === 'exe' ? File : FolderOpen}
    {@const tip = !both ? 'Alege…' : k === 'dir' ? 'Folder…' : 'Fișier…'}
    <button type="button" title={tip} aria-label={tip} {disabled} onclick={() => pick(k)}><Icon size={15} /></button>
  {/each}
</div>

<style>
  .pi { display: flex; gap: 4px }
  input { flex: 1; min-width: 0; height: 34px; padding: 0 10px; border: 0; border-radius: var(--r-2, 8px); background: var(--surface-2); color: var(--fg); font: 13px var(--font-mono); outline: 0 }
  input:focus { box-shadow: 0 0 0 2px var(--acc) }
  button { flex: none; display: grid; place-items: center; width: 34px; height: 34px; padding: 0; border: 0; border-radius: var(--r-2, 8px); background: var(--surface-2); color: var(--fg-2); cursor: pointer }
  button:hover:not(:disabled) { color: var(--fg); filter: brightness(1.2) }
  button:disabled { opacity: .5; cursor: default }
</style>

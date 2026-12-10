<script>
  // props: columns = heatColumns() result (53 x 7, null = outside the range). Intensity = --acc at 4 levels.
  import { fmtTime } from '../list.js';
  let { columns } = $props();
</script>

<div class="heat" role="img" aria-label="Calendar de activitate, ultimele 365 de zile">
  {#each columns.flat() as c}
    <i class="l{c?.level ?? 'x'}" title={c ? `${c.date} · ${fmtTime(c.secs)}` : undefined}></i>
  {/each}
</div>

<style>
  .heat { display: grid; grid-auto-flow: column; grid-template-rows: repeat(7, 1fr); grid-template-columns: repeat(53, 1fr); gap: 2px; margin-top: 12px }
  i { aspect-ratio: 1; border-radius: 2px; background: rgb(255 255 255 / .06) }
  .lx { background: none }
  .l1 { background: color-mix(in srgb, var(--acc) 30%, transparent) }
  .l2 { background: color-mix(in srgb, var(--acc) 55%, transparent) }
  .l3 { background: color-mix(in srgb, var(--acc) 80%, transparent) }
  .l4 { background: var(--acc) }
</style>

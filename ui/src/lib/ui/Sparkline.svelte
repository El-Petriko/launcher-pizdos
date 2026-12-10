<script>
  // Tiny area chart (SVG). data: numbers, left = oldest. Colour: --acc.
  let { data, w = 84, h = 26 } = $props();
  const id = $props.id();
  const pts = $derived.by(() => {
    const m = Math.max(1, ...data), n = Math.max(1, data.length - 1);
    return data.map((v, i) => [(i / n) * w, h - 2 - (v / m) * (h - 5)]);
  });
  const line = $derived(pts.map(([x, y], i) => (i ? 'L' : 'M') + x.toFixed(1) + ' ' + y.toFixed(1)).join(''));
</script>

<svg class="spark" width={w} height={h} viewBox="0 0 {w} {h}" aria-hidden="true">
  <defs>
    <linearGradient id="{id}-g" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="var(--acc)" stop-opacity=".45" />
      <stop offset="1" stop-color="var(--acc)" stop-opacity="0" />
    </linearGradient>
  </defs>
  <path d="{line}L{w} {h}L0 {h}Z" fill="url(#{id}-g)" />
  <path d={line} fill="none" stroke="var(--acc)" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />
</svg>

<style>
  .spark { display: block; overflow: visible }
</style>

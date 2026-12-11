<script>
  import { onMount, tick, untrack } from 'svelte';
  import { fade, fly } from 'svelte/transition';
  import { Play, Star, Search, ArrowDownUp, LayoutGrid, GalleryHorizontal, ChartColumn, TriangleAlert, Gamepad2, Plus, SlidersHorizontal, ImageDown, LoaderCircle, Square, Settings, Wrench, FolderOpen, Ellipsis, Trash, FileText, Upload, RefreshCw, Volume2, VolumeX, Clock, Ban, CalendarDays } from '@lucide/svelte';
  import * as api from './lib/api.js';
  import { view, SORTS, FILTERS, fmtTime, fmtAgo, fmtSize, guessName, clock, slugify, parseEnv, envText, sumHistory, heatColumns, weekTotals, swapExe } from './lib/list.js';
  import { dur, easeFn, reduced } from './lib/motion.js';
  import { startGamepad } from './lib/gamepad.js';
  import * as sound from './lib/sound.js';
  import { blurBg, accentFg } from './lib/bg.js';
  import { logoFit } from './lib/logo.js';
  import Sparkline from './lib/ui/Sparkline.svelte';
  import Heatmap from './lib/ui/Heatmap.svelte';
  import Dialog from './lib/ui/Dialog.svelte';
  import PathInput from './lib/ui/PathInput.svelte';
  import ArtPicker from './lib/ui/ArtPicker.svelte';
  import LogoPaint from './lib/ui/LogoPaint.svelte';
  import ContextMenu from './lib/ui/ContextMenu.svelte';
  import Toasts from './lib/ui/Toasts.svelte';
  import LaunchOverlay from './lib/ui/LaunchOverlay.svelte';
  import SessionCard from './lib/ui/SessionCard.svelte';
  import { toast } from './lib/ui/toast.svelte.js';

  let all = $state([]);
  let sort = $state(+(localStorage.sort ?? 0));
  let grid = $state(localStorage.grid === '1');
  let tw = $state(+(localStorage.tw ?? 170)); // tile width in grid view
  let q = $state('');
  let filters = $state([]); // keys of FILTERS, AND-combined
  let selSlug = $state(null);
  let cmenu = $state(null); // { x, y, g } context menu, or { x, y, filt: true } for the Filtre menu
  let dlg = $state(null); // 'stats' | 'install' | 'entry' | 'remove' | null
  let ask = $state(false); // exit dialog: its own flag so a close request does not drop an open form
  let run = $state({}); // running games: slug -> start (ms), started here or adopted
  let stopping = $state({}); // slug -> true while stop() is pending
  let logTail = $state(null); // log dialog text
  let lastLog = $state(null); // { slug, text } of the last short/failed run
  let nowT = $state(Date.now());
  let dragging = $state(false);
  let searchEl;
  let paint = $state(false); // logo paint dialog on top of the settings dialog
  let picker = $state(null); // 'cover' | 'hero' | 'logo': art picker on top of the settings dialog
  let snd = $state(sound.isOn()); // UI sounds on/off
  let alt = $state(null); // log dialog, "Încearcă alt exe": { slug, g, alts, busy, err }
  let launch = $state(null); // P1: { g, from } while the start overlay shows
  let sess = $state(null); // P3: { slug, secs } end-of-session card
  let fast = $state(false); // V3: selection moved again within 150 ms (key repeat): no --acc transition
  let lastSel = 0;
  let artV = $state(0); // bumped after SteamGridDB so covers refetch

  // install / add: form -> busy -> (pick the exe) -> done
  const blankInst = () => ({ name: '', src: '', dest: '', busy: false, route: '', line: '', pending: null, pick: 0, err: '' });
  let inst = $state(blankInst());
  const instSlug = $derived(slugify(inst.name || guessName(inst.src)));
  // settings = the whole TOML entry
  let ent = $state(null); // { slug, g, args, env, dll, sgdb, protons, err }
  let tab = $state('general');
  let tabsEl = $state();
  let ind = $state({ x: 0, w: 0 }); // sliding tab indicator, measured from the active button
  const measureTab = () => { const b = tabsEl?.querySelector('.on'); if (b) ind = { x: b.offsetLeft, w: b.offsetWidth }; };
  $effect(() => { tab; tabsEl; tick().then(measureTab); });
  $effect(() => { if (!tabsEl) return; const ro = new ResizeObserver(measureTab); ro.observe(tabsEl); return () => ro.disconnect(); }); // dialog opens: display:none -> real size
  const TABS = [['general', 'General'], ['launch', 'Lansare'], ['prefix', 'Prefix'], ['art', 'Artă']];
  // remove dialog
  let rm = $state(null); // { g, sizes, prefix, folder, busy, err }

  const hhmm = $derived(new Date(nowT).toTimeString().slice(0, 5));
  const nRun = $derived(Object.keys(run).length);
  const list = $derived(view(all.map(g => ({ ...g, running: g.slug in run })), sort, q, filters));
  const sel = $derived(Math.max(0, list.findIndex(g => g.slug === selSlug)));
  const cur = $derived(list[sel]);
  const sum = (a, b) => a.map((x, i) => x + (b[i] ?? 0));
  const days = $derived(all.reduce((a, g) => sum(a, g.days), Array(7).fill(0)));
  const weeks = $derived(all.reduce((a, g) => sum(a, g.weeks), Array(4).fill(0)));

  const total = $derived(all.reduce((a, g) => a + g.playtime_secs, 0));
  const heat = $derived(heatColumns(sumHistory(all)));
  const gWeeks = $derived(weekTotals(cur?.history ?? Array(365).fill(0)));
  const last = $derived(all.reduce((b, g) => (g.last_played > (b?.last_played ?? 0) ? g : b), null));
  const entGame = $derived(all.find(g => g.slug === ent?.slug));

  $effect(() => document.documentElement.style.setProperty('--acc', cur?.accent ?? '#6f8dff')); // dialogs live outside .app
  const fg = $derived(accentFg(cur?.accent ?? '#6f8dff'));
  $effect(() => document.documentElement.style.setProperty('--acc-fg', fg));
  let focused = $state(document.hasFocus());
  const playing = $derived(nRun > 0 || !focused);
  $effect(() => document.documentElement.classList.toggle('playing', playing));
  const anyDlg = $derived(!!dlg || ask || logTail !== null);
  let wasDlg = false;
  $effect(() => { if (anyDlg) sound.open(); else if (wasDlg) sound.close(); wasDlg = anyDlg; });
  $effect(() => { if (logTail === null) alt = null; });
  $effect(() => { localStorage.sort = sort; localStorage.grid = grid ? '1' : '0'; localStorage.tw = tw; });

  // U4: a missing art file falls back to the no-art look (placeholder / title text) until the next reload
  const miss = (slug, k) => (all = all.map(x => (x.slug === slug && x['has_' + k] ? { ...x, ['has_' + k]: false } : x)));
  const fail = (e, ms = 5000) => toast(e?.message ?? String(e), { icon: TriangleAlert, ms });
  const shown = new Set(); // problems already toasted this run
  const reload = () => {
    api.running().then(r => (run = Object.fromEntries(r.map(x => [x.slug, x.start * 1000]))), () => {});
    return api.games().then(g => { all = g; selSlug ??= view(g, sort, '')[0]?.slug; })
      .then(api.problems).then(ps => ps.filter(m => !shown.has(m)).forEach(m => { shown.add(m); fail(m, 10000); }))
      .catch(fail);
  };
  // P1: gamepad loop and clock tick only while a game is not running and the window is visible
  let hidden = $state(document.hidden);
  const live = $derived(!playing && !hidden);
  $effect(() => { if (live) return startGamepad(); });
  $effect(() => { if (!live) return; nowT = Date.now(); const t = setInterval(() => (nowT = Date.now()), 1000); return () => clearInterval(t); });
  $effect(() => { if (!nRun && filters.includes('run')) filters = filters.filter(f => f !== 'run'); });

  onMount(() => {
    reload();
    const offPlayed = api.onPlayed(r => {
      delete run[r.slug]; delete stopping[r.slug]; sound.stop();
      if (r.log_tail) { logTail = r.log_tail; lastLog = { slug: r.slug, text: r.log_tail }; }
      if (r.error) toast(r.error, { icon: TriangleAlert, ms: 5000 });
      reload().then(() => { if (!r.error) { if (all.some(g => g.slug === r.slug)) sess = { slug: r.slug, secs: r.secs }; else toast(`Jucat ${fmtTime(r.secs)}`); } });
    });
    const offClose = api.onCloseRequested(() => (ask = true));
    const offDrop = api.onFileDrop(v => (dragging = v), onDrop);
    const onVis = () => (hidden = document.hidden);
    document.addEventListener('visibilitychange', onVis);
    let lastFocus = 0; // reload when the window regains focus, at most every 2 s
    const onFocus = () => { if (Date.now() - lastFocus > 2000) { lastFocus = Date.now(); reload(); } };
    const onBlur = () => (focused = false), onFocus2 = () => (focused = true);
    addEventListener('focus', onFocus); addEventListener('focus', onFocus2); addEventListener('blur', onBlur);
    // fps probe (T0): reported to stderr in the app
    // P1: the rAF loop runs only when the probe (LPZ_T0) is set
    let frames = 0, t0 = performance.now(), raf;
    const fr = t => { frames++; if (t - t0 >= 2000) { api.fps(Math.round((frames * 1000) / (t - t0))); frames = 0; t0 = t; } raf = requestAnimationFrame(fr); };
    api.probe().then(f => { if (!f) return; f.split(',').forEach(c => document.documentElement.classList.add(c)); t0 = performance.now(); raf = requestAnimationFrame(fr); }, () => {});
    return () => { offPlayed(); offClose(); offDrop(); document.removeEventListener('visibilitychange', onVis); removeEventListener('focus', onFocus); removeEventListener('focus', onFocus2); removeEventListener('blur', onBlur); cancelAnimationFrame(raf); };
  });

  // keep the selected tile in view
  $effect(() => {
    const s = cur?.slug;
    tick().then(() => document.querySelector(`[data-slug="${s}"]`)?.scrollIntoView({ block: 'nearest', inline: 'center', behavior: dur(3) ? 'smooth' : 'auto' }));
  });

  function select(i) { if (list[i] && list[i].slug !== selSlug) { const t = performance.now(); fast = t - lastSel < 150; lastSel = t; selSlug = list[i].slug; sound.move(); } }
  async function start(g = cur) {
    if (!g || g.slug in run) return;
    selSlug = g.slug;
    run[g.slug] = Date.now(); // mark first: a double click must not start it twice
    sound.start();
    if (!document.documentElement.classList.contains('nofx')) // P1
      launch = { g: all.find(x => x.slug === g.slug) ?? g, from: document.querySelector(`[data-slug="${g.slug}"] .card`)?.getBoundingClientRect() };
    try { await api.play(g.slug); } catch (e) { delete run[g.slug]; launch = null; toast(String(e), { icon: TriangleAlert, ms: 5000 }); }
  }
  async function stop(g = cur) {
    if (!g) return;
    stopping[g.slug] = true;
    try { await api.stop(g.slug); } catch (e) { delete stopping[g.slug]; toast(String(e), { icon: TriangleAlert, ms: 5000 }); }
  }
  const tool = (t, g = cur) => g && api.prefixTool(g.slug, t).catch(e => toast(String(e), { icon: TriangleAlert, ms: 5000 }));
  const tools = [['winecfg', Settings, 'winecfg'], ['winetricks', Wrench, 'winetricks'], ['Deschide folderul jocului', FolderOpen, 'folder']];
  async function fav(g = cur) {
    if (!g) return;
    let v;
    try { v = await api.toggleFavorite(g.slug); } catch (e) { return fail(e); }
    all = all.map(x => (x.slug === g.slug ? { ...x, favorite: v } : x));
    if (v) popStar(g.slug);
    toast(v ? `${g.name}: favorit` : `${g.name}: scos de la favorite`, { icon: Star });
  }
  // I2: star pop + 6 sparks flying radially
  function popStar(slug) {
    if (reduced() || document.documentElement.classList.contains('nofx')) return;
    const b = document.querySelector(`[data-slug="${slug}"] .tb.star`);
    if (!b) return;
    b.animate({ transform: ['scale(1)', 'scale(1.4)', 'scale(1)'] }, { duration: 350, easing: 'ease-out' });
    for (let i = 0; i < 6; i++) {
      const s = document.createElement('span'), a = (i / 6) * 2 * Math.PI;
      s.style.cssText = `position:absolute;left:${b.offsetLeft + b.offsetWidth / 2 - 2}px;top:${b.offsetTop + b.offsetHeight / 2 - 2}px;width:4px;height:4px;border-radius:50%;background:var(--warn);pointer-events:none`;
      b.parentElement.append(s);
      s.animate({ transform: ['translate(0,0)', `translate(${Math.cos(a) * 26}px, ${Math.sin(a) * 26}px)`], opacity: [1, 0] }, { duration: 450, easing: 'ease-out' }).onfinish = () => s.remove();
    }
  }
  const nFilt = $derived(filters.filter(f => FILTERS.some(([k]) => k === f)).length);
  const toggleFilter = k => (filters = filters.includes(k) ? filters.filter(f => f !== k) : [...filters, k]);

  // --- context menu ---
  const menuItems = g => [
    g.slug in run ? { label: stopping[g.slug] ? 'Se oprește…' : 'Oprește', icon: Square, disabled: !!stopping[g.slug], run: () => stop(g) } : { label: 'Joacă', icon: Play, run: () => start(g) },
    { label: 'Setări', icon: Settings, run: () => openEntry(g) },
    { label: g.favorite ? 'Scoate de la favorite' : 'Favorit', icon: Star, run: () => fav(g) },
    { label: 'Coperți (SteamGridDB)', icon: ImageDown, run: () => art(g) },
    { label: 'Prefix', icon: Wrench, sub: tools.map(([label, icon, t]) => ({ label, icon, run: () => tool(t, g) })) },
    ...(lastLog?.slug === g.slug ? [{ label: 'Ultimul log', icon: FileText, run: () => (logTail = lastLog.text) }] : []),
    { label: 'Elimină…', icon: Trash, danger: true, sepBefore: true, disabled: g.slug in run, title: g.slug in run ? 'Oprește jocul înainte să-l elimini' : undefined, run: () => openRemove(g) },
  ];
  function openMenu(g, x, y) { selSlug = g.slug; cmenu = { x, y, g }; }
  function menuAt(g, e) { // under a button
    const r = e.currentTarget.getBoundingClientRect();
    openMenu(g, r.left, r.bottom + 4);
  }
  // V5: sort + filters live in one menu; checked items show a tick
  const filterItems = () => [
    ...SORTS.map((s, i) => ({ label: `Sortare: ${s}`, icon: ArrowDownUp, checked: sort === i, run: () => (sort = i) })),
    ...FILTERS.map(([k, label], i) => ({ label, icon: { fav: Star, recent: Clock, miss: TriangleAlert }[k], checked: filters.includes(k), sepBefore: !i, run: () => toggleFilter(k) })),
  ];
  function filtMenu(e) { const r = e.currentTarget.getBoundingClientRect(); cmenu = { x: r.left, y: r.bottom + 4, filt: true }; }
  function menuCur() { // menu of the selected game, centred on its card (gamepad Y, ContextMenu key, Shift+F10)
    if (!cur) return;
    const r = document.querySelector(`[data-slug="${cur.slug}"] .card`)?.getBoundingClientRect();
    openMenu(cur, r ? r.left + r.width / 2 : innerWidth / 2, r ? r.top + r.height / 2 : innerHeight / 2);
  }
  function menuRight(g, e) { e.preventDefault(); openMenu(g, e.clientX, e.clientY); }
  const idle = () => !dlg && !ask && logTail === null && !cmenu;
  function onPad(e) { // gamepad: Y = menu, Start = settings, Select = stats
    if (!idle()) return;
    if (e.detail === 'menu') menuCur();
    else if (e.detail === 'settings') openEntry();
    else if (e.detail === 'stats') dlg = 'stats';
  }

  // --- install ---
  function openInstall() { inst = blankInst(); dlg = 'install'; }
  function onDrop(paths) {
    if (ask || inst.busy || (dlg === 'entry' || dlg === 'remove')) return;
    cmenu = null;
    inst = { ...blankInst(), src: paths[0], name: guessName(paths[0]) };
    dlg = 'install';
  }
  async function runInstall() {
    if (!instSlug || !inst.src.trim()) return (inst.err = 'Dă un nume și o sursă.');
    inst.busy = true; inst.err = ''; inst.route = ''; inst.line = '';
    const slug = instSlug, off = api.onInstallProgress(p => { if (p.slug === slug) inst.line = p.line; });
    api.installRoute(inst.src.trim()).then(r => { if (inst.busy) inst.route = r; }, () => {});
    try {
      const p = await api.install(instSlug, inst.src.trim(), inst.dest.trim() || `~/Games/${instSlug}`, inst.name);
      if (!p) return done(`Instalat: ${inst.name || instSlug}`);
      if (!p.exes.length) throw 'niciun .exe găsit în sursă';
      inst.pending = p; inst.pick = 0;
    } catch (e) {
      if (String(e) === 'Instalare anulată') toast('Instalare anulată', { icon: Ban, ms: 3000 });
      else inst.err = String(e);
    } finally { off(); inst.busy = false; }
  }
  const cancelInst = () => api.cancelInstall(instSlug).catch(() => {});
  async function pickExe() {
    const p = inst.pending;
    inst.busy = true; inst.err = '';
    try { const art = await api.create(instSlug, p.name, p.prefix, p.proton, p.exes[inst.pick]); await done(`Adăugat: ${p.name} · ${art}`); }
    catch (e) { inst.err = String(e); } finally { inst.busy = false; }
  }
  async function done(msg) { dlg = null; artV++; await reload(); selSlug = instSlug; toast(msg, { icon: Plus, ms: 4000 }); }

  // --- log dialog: try another exe ---
  async function openAlt() {
    const slug = lastLog.slug;
    alt = { slug, g: null, alts: [], busy: true, err: '' };
    try {
      const g = await api.entry(slug);
      const alts = g.exe_alts?.length ? g.exe_alts : await api.rescanExes(slug);
      alt = { slug, g: { ...g, exe_alts: alts }, alts, busy: false, err: alts.length ? '' : 'Nu am găsit alt exe în folderul jocului.' };
    } catch (e) { alt.err = String(e); alt.busy = false; }
  }
  async function useAlt(p) {
    alt.busy = true; alt.err = '';
    const { slug } = alt;
    try {
      await api.saveEntry(slug, { ...alt.g, ...swapExe(alt.g, p) });
      logTail = null; await reload(); start({ slug }); // start() = same path as the Joacă button
    } catch (e) { alt.err = String(e); alt.busy = false; }
  }

  // --- settings ---
  async function openEntry(g = cur) {
    if (!g) return;
    let e, ps;
    try { [e, ps] = await Promise.all([api.entry(g.slug), api.protons()]); } catch (err) { return fail(err); }
    ent = { slug: g.slug, g: e, args: e.args.join(' '), env: envText(e.env), dll: e.dll_overrides ?? '', sgdb: e.sgdb_id ?? '', scanning: false, protons: ps.includes(e.proton) ? ps : [e.proton, ...ps], err: '' };
    tab = 'general';
    dlg = 'entry';
  }
  const pickAlt = p => Object.assign(ent.g, swapExe(ent.g, p));
  async function rescan() {
    ent.scanning = true; ent.err = '';
    try { const l = await api.rescanExes(ent.slug); ent.g.exe_alts = l.filter(x => x !== ent.g.exe); }
    catch (e) { ent.err = String(e); } finally { ent.scanning = false; }
  }
  async function saveEnt() {
    try {
      const g = { ...ent.g, args: ent.args.split(/\s+/).filter(Boolean), env: parseEnv(ent.env) };
      g.cwd ||= undefined; // empty = next to the exe
      g.dll_overrides = ent.dll.trim() || undefined;
      g.sgdb_id = ent.sgdb === '' ? undefined : +ent.sgdb;
      if (Number.isNaN(g.sgdb_id)) throw 'sgdb_id trebuie să fie un număr';
      await api.saveEntry(ent.slug, g);
      dlg = null; await reload(); toast(`Salvat: ${g.name}`, { icon: SlidersHorizontal });
    } catch (e) { ent.err = e.message ?? String(e); tab = /sgdb/.test(ent.err) ? 'art' : /variabil/.test(ent.err) ? 'launch' : tab; }
  }

  async function art(g = cur) {
    if (!g) return;
    toast(`Caut coperți pentru ${g.name}…`, { icon: ImageDown });
    try { const r = await api.fetchArt(g.slug); artV++; await reload(); toast(`${g.name}: ${r}`, { icon: ImageDown }); }
    catch (e) { toast(String(e), { icon: TriangleAlert, ms: 6000 }); }
  }

  // --- remove ---
  function openRemove(g) {
    rm = { g, sizes: null, prefix: false, folder: false, busy: false, err: '' };
    dlg = 'remove';
    api.gameSizes(g.slug).then(s => (rm.sizes = s), e => (rm.err = String(e)));
  }
  async function runRemove() {
    rm.busy = true; rm.err = '';
    try {
      await api.removeGame(rm.g.slug, rm.prefix, rm.folder);
      const name = rm.g.name;
      dlg = null; selSlug = null; await reload(); toast(`Eliminat: ${name}`, { icon: Trash });
    } catch (e) { rm.err = String(e); } finally { rm.busy = false; }
  }

  function cols() {
    const t = document.querySelector('.tile');
    if (!grid || !t) return 1;
    return Math.max(1, Math.floor((t.parentElement.clientWidth + 18) / (t.offsetWidth + 18)));
  }

  function key(e) {
    if (launch && e.key === 'Escape') { launch = null; e.preventDefault(); e.stopImmediatePropagation(); return; } // P1: closes only the overlay
    if (e.key === 'Escape' && dlg === 'install' && inst.busy && !inst.pending) { cancelInst(); e.preventDefault(); return; } // same as the Anulează button
    if (cmenu) return; // the context menu handles its own keys
    if (picker) { if (e.key === 'Escape' && !e.isTrusted) picker = null; return; } // a real Escape closes the picker's own <dialog>; never also the settings under it
    if (dlg || ask || logTail !== null) { // synthetic (gamepad) Escape does not close a native <dialog>
      if (e.key === 'Escape' && !inst.busy && !rm?.busy) { dlg = null; ask = false; logTail = null; }
      return;
    }
    if (e.target === searchEl) {
      if (e.key === 'Escape') { q = ''; searchEl.blur(); e.preventDefault(); }
      else if (e.key === 'Enter') { searchEl.blur(); start(); e.preventDefault(); }
      else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') searchEl.blur();
      return;
    }
    if (e.key === 'ContextMenu' || (e.key === 'F10' && e.shiftKey)) { menuCur(); e.preventDefault(); return; } // U6: no letter shortcuts, the menu has Setări
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    if (e.isTrusted && ['SELECT', 'INPUT'].includes(e.target.tagName)) return; // sort / slider keep their own arrows
    if (e.key === 'Escape') { if (q) q = ''; return; }
    if (e.key === 'Enter') { if (!(e.isTrusted && e.target instanceof HTMLButtonElement)) { start(); e.preventDefault(); } return; } // a focused button handles its own Enter
    const c = cols();
    const nav = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: c, ArrowUp: -c }[e.key];
    if (nav !== undefined) { select(Math.min(list.length - 1, Math.max(0, sel + nav))); e.preventDefault(); }
  }

  const max = a => Math.max(1, ...a);
  const dayName = i => ['du', 'lu', 'ma', 'mi', 'jo', 'vi', 'sâ'][new Date(Date.now() - (6 - i) * 86400e3).getDay()];
  // Title longer than its row: measure the overflow so CSS can scroll it (selected or hovered tile).
  function fit(node) {
    const measure = () => {
      const o = node.scrollWidth - node.parentElement.clientWidth;
      node.classList.toggle('cut', o > 1);
      node.style.setProperty('--d', 3 + Math.max(0, o) / 25 + 's');
    };
    measure();
    const ro = new ResizeObserver(measure); // slider, window size, late font load
    ro.observe(node.parentElement);
    return { update: measure, destroy: () => ro.disconnect() };
  }
  // C3: mouse tilt (max 8deg) on the card under the cursor; the tile (hit area) stays still
  function tilt(e) {
    if (e.pointerType !== 'mouse' || reduced() || document.documentElement.classList.contains('nofx')) return;
    const t = e.currentTarget, r = t.getBoundingClientRect(), s = t.firstElementChild.style;
    s.setProperty('--ry', ((e.clientX - r.left) / r.width - .5) * 16 + 'deg');
    s.setProperty('--rx', -((e.clientY - r.top) / r.height - .5) * 16 + 'deg');
  }
  function untilt(e) { const s = e.currentTarget.firstElementChild.style; s.removeProperty('--rx'); s.removeProperty('--ry'); }
  const stop1 = f => e => { e.stopPropagation(); f(e); };
</script>

<svelte:window onkeydown={key} onpad={onPad} />

{#snippet acts()}
  <div class="acts">
    {#if cur.slug in run}
      <span class="live"><i class="dot"></i> Rulează · {clock(Math.max(0, nowT - run[cur.slug]) / 1000)}</span>
      <button class="stopb" onclick={() => stop()} disabled={!!stopping[cur.slug]}><Square size={15} strokeWidth={1.75} fill="currentColor" /> {stopping[cur.slug] ? 'Se oprește…' : 'Oprește'}</button>
    {:else}
      <button class="play" onclick={() => start()}><span class="pi"><Play size={20} strokeWidth={1.75} fill="currentColor" /></span> Joacă</button>
    {/if}
    <button class="icon" onclick={() => openEntry()} title="Setări joc" aria-label="Setări joc"><Settings size={19} strokeWidth={1.75} /></button>
    <button class="icon" onclick={e => menuAt(cur, e)} title="Mai multe" aria-label="Mai multe acțiuni" aria-haspopup="menu"><Ellipsis size={19} strokeWidth={1.75} /></button>
  </div>
{/snippet}

<div class="app" class:fast style="--acc: {cur?.accent ?? '#6f8dff'}; --acc-fg: {fg}">
  <div class="bg" aria-hidden="true">
    {#key cur?.slug}
      {#if cur?.has_hero}
        <div class="hw" transition:fade={{ duration: playing ? 0 : 500 }}><img src={api.art(cur.slug, 'hero', artV)} alt="" onerror={() => miss(cur.slug, 'hero')} /></div>
      {:else if cur?.has_cover}
        <canvas use:blurBg={{ src: api.art(cur.slug, 'cover', artV), w: 48 }} transition:fade={{ duration: playing ? 0 : 500 }}></canvas>
      {/if}
    {/key}
    <div class="shade" class:hero={cur?.has_hero}></div>
    <div class="grain" style="background-image: url(grain.svg)"></div>
  </div>

  <header>
    <label class="search">
      <Search size={16} strokeWidth={1.75} />
      <input bind:this={searchEl} bind:value={q} placeholder="Caută…" aria-label="Caută" spellcheck="false" />
      {#if q}<span class="n">{list.length}</span>{/if}
    </label>
    <button class="chip tog" class:on={nFilt > 0} onclick={filtMenu} aria-haspopup="menu" title="Sortare și filtre"><SlidersHorizontal size={15} strokeWidth={1.75} /> Filtre{#if nFilt} · {nFilt}{/if}</button>
    {#if last && !q && !(last.slug in run) && !filters.length}
      <button class="chip cont" onclick={() => start(last)} title="Pornește ultimul joc"><Play size={14} strokeWidth={1.75} fill="currentColor" /> Continuă: {last.name}</button>
    {/if}
    <span class="grow"></span>
    {#if grid}
      <input class="zoom" type="range" min="130" max="260" step="10" bind:value={tw} onchange={e => e.currentTarget.blur()} aria-label="Mărimea copertelor" title="Mărimea copertelor" />
    {/if}
    <button class="icon" onclick={() => (grid = !grid)} title="Grilă / carusel" aria-label="Schimbă vederea">
      {#if grid}<GalleryHorizontal size={19} strokeWidth={1.75} />{:else}<LayoutGrid size={19} strokeWidth={1.75} />{/if}
    </button>
    <button class="icon" onclick={() => sound.setOn((snd = !snd))} title={snd ? 'Sunete pornite' : 'Sunete oprite'} aria-label="Sunete" aria-pressed={snd}>
      {#if snd}<Volume2 size={19} strokeWidth={1.75} />{:else}<VolumeX size={19} strokeWidth={1.75} />{/if}
    </button>
    <button class="icon" onclick={() => (dlg = 'stats')} title="Statistici" aria-label="Statistici"><ChartColumn size={19} strokeWidth={1.75} /></button>
    <button class="chip add" onclick={openInstall}><Plus size={15} strokeWidth={1.75} /> Adaugă</button>
    {#if nRun}
      <button class="chip tog run" class:on={filters.includes('run')} aria-pressed={filters.includes('run')} onclick={() => toggleFilter('run')}><i class="dot"></i> {nRun} rulează</button>
    {/if}
    <span class="clk">{hhmm}</span>
  </header>

  {#if !all.length}
    <div class="empty"><Gamepad2 size={48} strokeWidth={1.75} /><p>Niciun joc încă.</p><p class="hint">Trage aici un .exe, un folder sau un .iso — sau apasă + Adaugă</p><button class="btn primary" onclick={openInstall}><Plus size={16} strokeWidth={1.75} /> Adaugă un joc</button></div>
  {:else if !list.length}
    <div class="empty"><Search size={40} strokeWidth={1.75} /><p>Nimic de arătat{q ? ` pentru „${q}”` : ''}.</p></div>
  {:else}
    <main class:grid style="--tw:{tw}px">
      {#if !grid && cur}
        <section class="info">
          {#key cur.slug}
            {@const d = dur(4) ? Math.round(dur(4) * 1.25) : 0}
            <div in:fly={{ y: 14, duration: d, easing: easeFn() }}>
              {#if cur.has_logo}<img class="logo" src={api.art(cur.slug, 'logo', artV)} alt={cur.name} use:logoFit={cur.logo_scale} onerror={() => miss(cur.slug, 'logo')} />{:else}<h1><span class="nm" use:fit={cur.slug}>{cur.name}</span></h1>{/if}
            </div>
            <div in:fly={{ y: 14, duration: d, delay: d ? 60 : 0, easing: easeFn() }}>
              <p class="meta">
                <span class="c"><Clock size={14} strokeWidth={1.75} /><button class="lnk" onclick={() => (dlg = 'stats')} title="Statistici"><span class="label">Jucat</span> {fmtTime(cur.playtime_secs)}</button></span>
                <button class="spk" onclick={() => (dlg = 'stats')} title="Ultimele 12 săptămâni" aria-label="Ultimele 12 săptămâni"><Sparkline data={gWeeks} /></button>
                <span class="c"><CalendarDays size={14} strokeWidth={1.75} />{#if cur.last_played}<span class="label">Ultima dată</span> {fmtAgo(cur.last_played)}{:else}nejucat încă{/if}</span>
                {#if cur.favorite}<span class="c fav"><Star size={14} strokeWidth={1.75} fill="currentColor" /> Favorit</span>{/if}
              </p>
              {#if cur.exe_missing}<button class="warn" onclick={() => openEntry()}><TriangleAlert size={15} strokeWidth={1.75} /> exe-ul lipsește: repară în Setări joc</button>{/if}
            </div>
          {/key}
          {@render acts()}
        </section>
      {/if}

      <div class="strip" role="listbox" aria-label="Jocuri">
        {#each list as g, i (g.slug)}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <div class="tile" class:sel={i === sel} class:run={g.slug in run} data-slug={g.slug} style="--i:{i}; --c:{g.accent}" role="option" tabindex="-1" aria-selected={i === sel}
            onclick={() => select(i)} ondblclick={() => start(g)} oncontextmenu={e => menuRight(g, e)} onpointermove={tilt} onpointerleave={untilt}>
            <span class="card">
              {#if g.has_cover}<img src={api.art(g.slug, 'cover', artV)} alt="" loading="lazy" onerror={() => miss(g.slug, 'cover')} />
              {:else}<span class="ph">{g.name.split(' ').map(w => w[0]).join('').slice(0, 3)}</span>{/if}
              <span class="shine"></span>
              {#if g.slug in run}<span class="ring"></span>{/if}
              <button class="tb l" tabindex={i === sel ? 0 : -1} aria-label="Setări {g.name}" title="Setări joc" onclick={stop1(() => openEntry(g))} ondblclick={e => e.stopPropagation()}><Settings size={14} strokeWidth={1.75} /></button>
              <button class="tb r" tabindex={i === sel ? 0 : -1} aria-label="Mai multe acțiuni pentru {g.name}" title="Mai multe" aria-haspopup="menu" onclick={stop1(e => menuAt(g, e))} ondblclick={e => e.stopPropagation()}><Ellipsis size={15} strokeWidth={1.75} /></button>
              <button class="tb star" tabindex={i === sel ? 0 : -1} class:on={g.favorite} aria-label={g.favorite ? 'Scoate de la favorite' : 'Adaugă la favorite'} aria-pressed={g.favorite} title="Favorit" onclick={stop1(() => fav(g))} ondblclick={e => e.stopPropagation()}><Star size={14} strokeWidth={1.75} fill={g.favorite ? 'currentColor' : 'none'} /></button>
              {#if g.slug in run}<span class="rbadge"><i class="dot"></i> Rulează</span>{/if}
              {#if g.exe_missing}<span class="miss" title="exe lipsă"><TriangleAlert size={13} strokeWidth={1.75} /></span>{/if}
            </span>
            {#if grid}<span class="name"><span class="nm" use:fit={i === sel}>{g.name}</span></span>{/if}
          </div>
        {/each}
        <button class="tile addt" onclick={openInstall} aria-label="Adaugă un joc" title="Adaugă un joc" style="--i:{list.length}">
          <span class="card"><Plus size={34} strokeWidth={1.75} /></span>
          {#if grid}<span class="name">Adaugă</span>{/if}
        </button>
      </div>
    </main>
    {#if grid && cur}
      <footer class="gbar">
        <b class="gt">{cur.name}</b>
        <span class="c"><Clock size={14} strokeWidth={1.75} /><span class="label">Jucat</span> {fmtTime(cur.playtime_secs)}</span>
        {@render acts()}
      </footer>
    {/if}
  {/if}

  {#if dragging}
    <div class="drop" transition:fade={{ duration: dur(3) }}><Upload size={44} strokeWidth={1.75} /><p>Lasă aici ca să adaugi jocul</p></div>
  {/if}
</div>

{#if launch}<LaunchOverlay g={launch.g} from={launch.from} {artV} onclose={() => (launch = null)} />{/if}
{#if sess}{@const sg = all.find(x => x.slug === sess.slug)}{#if sg}<SessionCard g={sg} secs={sess.secs} {artV} onclose={() => (sess = null)} />{/if}{/if}

{#if cmenu}<ContextMenu x={cmenu.x} y={cmenu.y} items={cmenu.filt ? filterItems() : menuItems(cmenu.g)} onclose={() => (cmenu = null)} />{/if}

<Dialog open={ask} title="Ieși din launcher?" onclose={() => (ask = false)}>
  {#if nRun}Rulează: {all.filter(g => g.slug in run).map(g => g.name).join(', ')}. Jocurile rămân pornite și le preia launcher-ul la următoarea pornire.
    <div class="xrun">
      {#each all.filter(g => g.slug in run) as g (g.slug)}
        <figure>
          {#if g.has_cover}<img src={api.art(g.slug, 'cover', artV)} alt="" onerror={() => miss(g.slug, 'cover')} />{:else}<span class="ph">{g.name.split(' ').map(w => w[0]).join('').slice(0, 2)}</span>{/if}
          <figcaption>{g.name}</figcaption>
        </figure>
      {/each}
    </div>
  {:else}Fereastra se închide.{/if}
  {#snippet actions()}
    <button class="btn" onclick={() => (ask = false)}>Rămân</button>
    <button class="btn primary" onclick={() => api.quit()}>Ieși</button>
  {/snippet}
</Dialog>

<Dialog open={logTail !== null} wide title="Ultimele linii din log" onclose={() => (logTail = null)}>
  {#if alt}
    <p class="sub">Alege exe-ul cu care încerc din nou (îl salvez și pornesc jocul):</p>
    <div class="exes">
      {#each alt.alts as x}<button class="btn alt" onclick={() => useAlt(x)} disabled={alt.busy}><code>{x}</code></button>{/each}
    </div>
    {#if alt.busy}<p class="busy"><LoaderCircle size={16} strokeWidth={1.75} /> Lucrez…</p>{/if}
    {#if alt.err}<p class="err"><TriangleAlert size={15} strokeWidth={1.75} /> {alt.err}</p>{/if}
  {:else}
    <pre class="log">{logTail}</pre>
  {/if}
  {#snippet actions()}
    {#if lastLog && !alt && !(lastLog.slug in run)}<button class="btn" onclick={openAlt}>Încearcă alt exe</button>{/if}
    <button class="btn" onclick={() => (logTail = null)}>Închide</button>
  {/snippet}
</Dialog>

<Dialog open={dlg === 'stats'} wide title="Statistici" onclose={() => (dlg = null)}>
  <p class="tot">Total: <b>{fmtTime(total)}</b> · săptămâna asta <b>{fmtTime(weeks[3])}</b>{#if cur} · {cur.name}: <b>{fmtTime(cur.playtime_secs)}</b>{/if}</p>
  <p class="sub">Ultimele 365 de zile (toate jocurile)</p>
  <Heatmap columns={heat} />
  <div class="bars">
    {#each days as s, i}<div class="bar" title={fmtTime(s)}><i style="height:{(s / max(days)) * 100}%"></i><span>{dayName(i)}</span></div>{/each}
  </div>
  <p class="sub">Ultimele 4 săptămâni</p>
  <div class="bars w">
    {#each weeks as s, i}<div class="bar" title={fmtTime(s)}><i style="height:{(s / max(weeks)) * 100}%"></i><span>{i === 3 ? 'acum' : `-${3 - i}`}</span></div>{/each}
  </div>
  {#if cur}
    <p class="sub">{cur.name}: ultimele 12 săptămâni</p>
    <div class="bars w">
      {#each gWeeks as s, i}<div class="bar" title={fmtTime(s)}><i style="height:{(s / max(gWeeks)) * 100}%"></i><span>{i === 11 ? 'acum' : `-${11 - i}`}</span></div>{/each}
    </div>
  {/if}
  {#snippet actions()}<button class="btn" onclick={() => (dlg = null)}>Închide</button>{/snippet}
</Dialog>

<Dialog open={dlg === 'install'} wide locked={inst.busy} title={inst.pending ? 'Care e jocul?' : 'Adaugă / instalează joc'} onclose={() => (dlg = null)}>
  {#if !inst.pending}
    <div class="form">
      <label>Nume<input bind:value={inst.name} placeholder="Grand Theft Auto III" disabled={inst.busy} /></label>
      <label>Sursă<PathInput bind:value={inst.src} kinds={['file', 'dir']} placeholder="~/Downloads/Joc/setup.exe sau un folder" disabled={inst.busy} /></label>
      <label>Destinație<PathInput bind:value={inst.dest} placeholder={`~/Games/${instSlug || 'joc'}`} disabled={inst.busy} /></label>
    </div>
    <p class="sub">setup.exe Inno / GOG → extras direct, fără Wine · FitGirl / .msi / alt installer → rulează sub Proton · folder cu jocul instalat → îl adaugă · repack DODI, zip/7z/rar (și pe părți), .iso → extrase în destinație. Poți și trage sursa direct pe fereastră. {#if instSlug}Fișier: <code>{instSlug}.toml</code>{/if}</p>
  {:else}
    <div class="exes" role="radiogroup">
      {#each inst.pending.exes as x, i}
        <label class:on={inst.pick === i}><input type="radio" name="exe" value={i} bind:group={inst.pick} disabled={inst.busy} /><code>{x}</code></label>
      {/each}
    </div>
  {/if}
  {#if inst.busy}<p class="busy"><LoaderCircle size={16} strokeWidth={1.75} /> {inst.pending ? 'Salvez și caut coperți…' : !inst.route ? 'Lucrez…' : inst.route.includes('Proton') ? `${inst.route} Treci prin installer (calea implicită C:\\…).` : inst.route}</p>
    {#if inst.line && !inst.pending}<p class="line" title={inst.line}>{inst.line}</p>{/if}{/if}
  {#if inst.err}<p class="err"><TriangleAlert size={15} strokeWidth={1.75} /> {inst.err}</p>{/if}
  {#snippet actions()}
    {#if inst.busy && !inst.pending}<button class="btn" onclick={cancelInst}>Anulează</button>
    {:else}<button class="btn" onclick={() => (dlg = null)} disabled={inst.busy}>Renunță</button>{/if}
    {#if inst.pending}<button class="btn primary" onclick={pickExe} disabled={inst.busy}>Adaugă</button>
    {:else}<button class="btn primary" onclick={runInstall} disabled={inst.busy || !instSlug || !inst.src.trim()}>Pornește</button>{/if}
  {/snippet}
</Dialog>

<Dialog open={dlg === 'entry'} wide title={ent ? `Setări: ${ent.g.name}` : ''} onclose={() => (dlg = null)}>
  {#if ent}
    <div class="tabs" role="tablist" bind:this={tabsEl}>
      {#each TABS as [k, label]}
        <button role="tab" class:on={tab === k} aria-selected={tab === k} onclick={() => (tab = k)}>{label}</button>
      {/each}
      <i class="ind" style="transform: translateX({ind.x}px) scaleX({ind.w})"></i>
    </div>
    <div class="pane" role="tabpanel">
      {#if tab === 'general'}
        <div class="form">
          <label>Nume<input bind:value={ent.g.name} /></label>
          <label>Exe<PathInput bind:value={ent.g.exe} kinds={['exe']} /></label>
          <label>Folder de lucru<PathInput bind:value={ent.g.cwd} placeholder="lângă exe" /></label>
        </div>
        <p class="sub">Alte exe-uri detectate <button class="btn small" onclick={rescan} disabled={ent.scanning}>{#if ent.scanning}<LoaderCircle size={13} strokeWidth={1.75} />{:else}<RefreshCw size={13} strokeWidth={1.75} />{/if} Caută din nou</button></p>
        <div class="exes">
          {#each ent.g.exe_alts ?? [] as x}<button class="btn alt" onclick={() => pickAlt(x)} title="Folosește acest exe"><code>{x}</code></button>{:else}<span class="sub">Niciunul. Apasă „Caută din nou”.</span>{/each}
        </div>
        <p class="sub">Se salvează în <code>~/.config/launcher-pizdos/games/{ent.slug}.toml</code>.</p>
      {:else if tab === 'launch'}
        <div class="form">
          <label>Proton<select bind:value={ent.g.proton}>{#each ent.protons as p}<option>{p}</option>{/each}</select></label>
          <label>Argumente<input bind:value={ent.args} placeholder="-windowed" spellcheck="false" /></label>
          <label>Variabile<input bind:value={ent.env} placeholder="DXVK_HUD=fps PROTON_ENABLE_NVAPI=1" spellcheck="false" /></label>
          <label>DLL overrides<input bind:value={ent.dll} placeholder="dinput8=n,b" spellcheck="false" /></label>
          <label class="check"><input type="checkbox" bind:checked={ent.g.prime} /> Placa NVIDIA (prime-run)</label>
          <label class="check"><input type="checkbox" bind:checked={ent.g.mangohud} /> MangoHud (overlay fps)</label>
          <label class="check"><input type="checkbox" bind:checked={ent.g.gamemode} /> GameMode</label>
        </div>
      {:else if tab === 'prefix'}
        <div class="form">
          <label>Prefix<PathInput bind:value={ent.g.prefix} /></label>
        </div>
        <div class="row">
          {#each tools as [label, Icon, t]}
            <button class="btn" onclick={() => tool(t, { slug: ent.slug })}><Icon size={15} strokeWidth={1.75} /> {label}</button>
          {/each}
        </div>
        <p class="sub">winecfg și winetricks lucrează pe prefixul salvat; salvează întâi dacă l-ai schimbat.</p>
      {:else}
        <div class="artprev">
          <figure>
            {#if entGame?.has_cover}<img src={api.art(ent.slug, 'cover', artV)} alt="Copertă" onerror={() => miss(ent.slug, 'cover')} />{:else}<span class="noimg">fără copertă</span>{/if}
            <figcaption>Copertă</figcaption>
            <button class="btn" onclick={() => (picker = 'cover')}>Alege…</button>
          </figure>
          <figure class="hero">
            {#if entGame?.has_hero}<img src={api.art(ent.slug, 'hero', artV)} alt="Hero" onerror={() => miss(ent.slug, 'hero')} />{:else}<span class="noimg">fără hero</span>{/if}
            <figcaption>Hero</figcaption>
            <button class="btn" onclick={() => (picker = 'hero')}>Alege…</button>
          </figure>
          <figure class="hero lg">
            {#if entGame?.has_logo}<img src={api.art(ent.slug, 'logo', artV)} alt="Logo" onerror={() => miss(ent.slug, 'logo')} />{:else}<span class="noimg">fără logo</span>{/if}
            <figcaption>Logo</figcaption>
            <div class="two"><button class="btn" onclick={() => (picker = 'logo')}>Alege…</button><button class="btn" onclick={() => (paint = true)}>Desenează…</button></div>
          </figure>
        </div>
        <div class="form">
          <label>SteamGridDB id<input bind:value={ent.sgdb} inputmode="numeric" placeholder="automat după nume" /></label>
        </div>
        <div class="row"><button class="btn" onclick={() => art(entGame)} disabled={!entGame}><ImageDown size={15} strokeWidth={1.75} /> Caută pe SteamGridDB</button></div>
      {/if}
    </div>
    {#if ent.err}<p class="err"><TriangleAlert size={15} strokeWidth={1.75} /> {ent.err}</p>{/if}
  {/if}
  {#snippet actions()}
    <button class="btn" onclick={() => (dlg = null)}>Renunță</button>
    <button class="btn primary" onclick={saveEnt}>Salvează</button>
  {/snippet}
</Dialog>

{#if picker && ent}
  <ArtPicker kind={picker} slug={ent.slug} name={ent.g.name} sgdb={ent.sgdb} onsgdb={id => (ent.sgdb = id)}
    current={entGame?.['has_' + picker] ? api.art(ent.slug, picker, artV) : null}
    bg={entGame?.has_hero ? api.art(ent.slug, 'hero', artV) : entGame?.has_cover ? api.art(ent.slug, 'cover', artV) : null}
    scale={entGame?.logo_scale ?? 1}
    onapplied={async sc => { if (picker === 'logo') ent.g.logo_scale = sc; artV++; await reload(); toast(`${ent.g.name}: ${{ cover: 'copertă aplicată', hero: 'hero aplicat', logo: 'logo aplicat' }[picker]}`, { icon: ImageDown }); }}
    onclose={() => (picker = null)} />
{/if}

{#if paint && ent}
  <LogoPaint slug={ent.slug} name={ent.g.name} accent={entGame?.accent}
    onsaved={async () => { artV++; await reload(); toast(`${ent.g.name}: logo desenat salvat`, { icon: ImageDown }); }}
    onclose={() => (paint = false)} />
{/if}

<Dialog open={dlg === 'remove'} locked={rm?.busy} title={rm ? `Elimină ${rm.g.name}?` : ''} onclose={() => (dlg = null)}>
  {#if rm}
    <p class="rmq">Jocul dispare din bibliotecă (intrarea, copertele, statisticile și logurile lui). Fișierele rămân pe disc, dacă nu bifezi mai jos.</p>
    {#each [['prefix', 'prefixul'], ['folder', 'folderul jocului']] as [k, what]}
      {@const p = rm.sizes?.[k]}
      <label class="check rmc" class:off={!p}>
        <input type="checkbox" bind:checked={rm[k]} disabled={!p || rm.busy} />
        <span>
          Șterge și {what}
          {#if !rm.sizes}<em>(se calculează…)</em>
          {:else if p}<em>({fmtSize(rm.sizes[k + '_bytes'])})</em><code class="rmp">{p}</code>
          {:else}<em class="rmp">Nu se poate: {rm.sizes[k + '_why']}</em>{/if}
        </span>
      </label>
    {/each}
    {#if rm.busy}<p class="busy"><LoaderCircle size={16} strokeWidth={1.75} /> Elimin…</p>{/if}
    {#if rm.err}<p class="err"><TriangleAlert size={15} strokeWidth={1.75} /> {rm.err}</p>{/if}
  {/if}
  {#snippet actions()}
    <button class="btn" onclick={() => (dlg = null)} disabled={rm?.busy}>Renunță</button>
    <button class="btn danger" onclick={runRemove} disabled={rm?.busy}>Elimină</button>
  {/snippet}
</Dialog>

<Toasts />

<style>
  @property --acc { syntax: '<color>'; inherits: true; initial-value: #6f8dff }
  .app { --accent: var(--acc); --accent-fg: var(--acc-fg); height: 100%; display: flex; flex-direction: column; transition: --acc 250ms var(--ease-io) }
  .app.fast { transition: none }

  .bg { position: fixed; inset: 0; z-index: 0; overflow: hidden; background: var(--bg) }
  /* tiny canvas stretched = blur for free (see lib/bg.js); darkening is baked in */
  .bg canvas { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover }
  /* F2: hero full-screen, sharp; the wrapper takes the fade transition so the Ken Burns animation on the img is not overridden */
  .hw { position: absolute; inset: 0; overflow: hidden }
  .hw img { width: 100%; height: 100%; object-fit: cover; display: block; will-change: transform }
  .shade.hero { background: linear-gradient(180deg, rgb(12 16 22 / .55), transparent 20%), linear-gradient(90deg, rgb(12 16 22 / .92), rgb(12 16 22 / .45) 40%, transparent 75%), linear-gradient(0deg, rgb(12 16 22 / .96), rgb(12 16 22 / .5) 38%, transparent 70%) }
  .grain { position: absolute; inset: 0; opacity: .05; pointer-events: none; background-size: 200px }
  /* F3: Ken Burns (fixed values only) */
  @media (prefers-reduced-motion: no-preference) { .hw img { animation: kb 30s ease-in-out infinite alternate } }
  @keyframes kb { from { transform: scale(1) translate(0, 0) } to { transform: scale(1.08) translate(-1.2%, -1%) } }
  .shade { position: absolute; inset: 0; background: linear-gradient(90deg, rgb(12 16 22 / .85), rgb(12 16 22 / .2) 60%), linear-gradient(0deg, rgb(12 16 22 / .9), transparent 45%), radial-gradient(ellipse at 20% 0, color-mix(in srgb, var(--acc) 22%, transparent), transparent 60%) }

  header { position: relative; z-index: 3; display: flex; flex-wrap: wrap; align-items: center; gap: var(--s-2); padding: var(--s-4) var(--s-6) }
  .grow { flex: 1 }
  .icon, .chip { display: inline-flex; align-items: center; gap: 6px; border: 0; cursor: pointer; color: var(--fg); background: rgb(255 255 255 / .07); transition: background var(--dur-2), transform var(--dur-1) }
  .icon { width: 38px; height: 38px; justify-content: center; border-radius: 999px }
  .chip { height: 34px; padding: 0 14px; border-radius: 999px; font-size: 13px; color: var(--fg-2) }
  .icon:hover, .chip:hover { background: rgb(255 255 255 / .14) }
  .icon:active, .chip:active { transform: scale(.94) }
  .search { flex: none; display: flex; align-items: center; gap: 8px; height: 38px; padding: 0 14px; border-radius: 999px; background: rgb(255 255 255 / .08); box-shadow: 0 0 0 1px var(--line); color: var(--fg-2); transition: box-shadow var(--dur-2) }
  .search:focus-within { box-shadow: 0 0 0 2px var(--acc); color: var(--fg) }
  .search input { width: 200px; border: 0; outline: 0; background: none; color: var(--fg); transition: width var(--dur-3) var(--ease-out) }
  .search:focus-within input { width: 280px }
  .search .n { font: 12px var(--font-mono) }
  .clk { margin-left: var(--s-2); font: 600 20px var(--font-display); letter-spacing: .06em; font-variant-numeric: tabular-nums; text-shadow: 0 2px 12px rgb(0 0 0 / .5) }


  main { position: relative; z-index: 1; flex: 1; min-height: 0; display: flex; flex-direction: column; justify-content: flex-end; padding: 0 0 var(--s-6) }
  /* carousel: the strip owns the bottom row, the info block grows upward only, so the strip never moves */
  main:not(.grid) { display: grid; grid-template-rows: minmax(0, 1fr) auto; justify-content: stretch }
  .info { padding: 0 var(--s-7) var(--s-6); max-width: 900px; align-self: end; min-height: 0; overflow: hidden }
  h1 { white-space: nowrap; overflow: hidden; margin: 0; font: 700 clamp(40px, 6vw, 76px) / 1.18 var(--font-display); letter-spacing: -.035em; text-shadow: 0 4px 28px rgb(0 0 0 / .45) }
  .meta { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin: 12px 0 0 }
  .c { display: inline-flex; align-items: center; gap: 6px; height: 30px; padding: 0 12px; border-radius: 999px; background: rgb(255 255 255 / .09); color: var(--fg); font-size: 13px; font-variant-numeric: tabular-nums }
  .c :global(svg) { flex: none; color: var(--fg-2) }
  .c .label { margin-right: 4px; font-size: 10px }
  .c.fav, .c.fav :global(svg) { color: var(--warn) }
  .spk { padding: 0; border: 0; background: none; cursor: pointer; margin: 0 6px 0 -2px }
  .warn { border: 0; background: none; padding: 0; cursor: pointer; display: flex; align-items: center; gap: 6px; margin: 8px 0 0; color: var(--warn); font-size: 13px }
  .play {
    position: relative; isolation: isolate; display: inline-flex; align-items: center; gap: 12px; margin-top: var(--s-5); padding: 8px 36px 8px 8px; border: 0; border-radius: 999px; cursor: pointer;
    background: var(--acc); color: var(--acc-fg); font: 700 19px var(--font-display); letter-spacing: .04em; box-shadow: 0 10px 40px -10px var(--acc);
    transition: transform var(--dur-2) var(--ease-out), filter var(--dur-2);
  }
  .pi { display: grid; place-items: center; width: 44px; height: 44px; border-radius: 50%; background: color-mix(in srgb, var(--acc-fg) 18%, transparent) }
  /* D2: breathing glow = opacity of a pseudo-element only */
  .play::after { content: ""; position: absolute; inset: 0; z-index: -1; border-radius: inherit; box-shadow: 0 0 44px 8px var(--acc); opacity: .35 }
  @media (prefers-reduced-motion: no-preference) { .play::after { animation: breathe 3s ease-in-out infinite alternate } }
  @keyframes breathe { from { opacity: .25 } to { opacity: .75 } }
  .play:hover { transform: scale(1.04); filter: brightness(1.1) }
  .play:active { transform: scale(.97) }
  .play:disabled { opacity: .6; cursor: default; transform: none }

  .strip { display: flex; gap: 18px; overflow-x: auto; padding: 52px var(--s-7) 12px; scrollbar-width: none; scroll-padding: 0 var(--s-7) }
  .strip::-webkit-scrollbar { display: none }
  /* C5: fade at both ends (carousel only) */
  main:not(.grid) .strip { -webkit-mask-image: linear-gradient(90deg, transparent, #000 32px, #000 calc(100% - 32px), transparent); mask-image: linear-gradient(90deg, transparent, #000 32px, #000 calc(100% - 32px), transparent) }
  :global(.nofx) main:not(.grid) .strip { -webkit-mask-image: none; mask-image: none }
  /* The button is the static hit area; only .card moves (a moving hit area slips from under the cursor = flicker). */
  .tile { position: relative; flex: none; width: 150px; padding: 0; border: 0; background: none; color: inherit; cursor: pointer; perspective: 700px; transition: opacity var(--dur-3); animation: rise var(--dur-4) var(--ease-out) backwards; animation-delay: calc(min(var(--i), 12) * 30ms) }
  main:not(.grid) .tile:not(.sel, :hover) { opacity: .7 }
  .card { --ty: 0px; --sc: 1; position: relative; display: block; aspect-ratio: 2 / 3; border-radius: var(--r-4); background: var(--surface); will-change: transform; transform-origin: bottom center; transform: translateY(var(--ty)) scale(var(--sc)) rotateX(var(--rx, 0deg)) rotateY(var(--ry, 0deg)); box-shadow: 0 10px 28px -10px rgb(0 0 0 / .7); transition: transform var(--dur-3) var(--ease-out), box-shadow var(--dur-3) }
  .card img { width: 100%; height: 100%; object-fit: cover; display: block; border-radius: inherit }
  /* C7: placeholder = accent gradient + diagonal pattern + big monogram */
  .ph { display: grid; place-items: center; height: 100%; border-radius: inherit; font: 700 44px var(--font-display); letter-spacing: .04em; color: color-mix(in srgb, var(--c) 35%, white); text-shadow: 0 2px 16px rgb(0 0 0 / .35);
    background: repeating-linear-gradient(135deg, rgb(255 255 255 / .06) 0 2px, transparent 2px 16px), linear-gradient(160deg, color-mix(in srgb, var(--c) 60%, #0c1016), color-mix(in srgb, var(--c) 14%, var(--surface))) }
  .tile:hover .card { --ty: -5px }
  .tile.sel .card { --ty: 0px; --sc: 1.14; box-shadow: 0 0 0 2px var(--acc), 0 18px 36px -12px rgb(0 0 0 / .8) }
  main.grid .tile.sel .card { --ty: -8px; --sc: 1.06 }
  /* C1: soft accent glow, only its opacity changes */
  .card::after { content: ""; position: absolute; inset: 0; z-index: -1; border-radius: inherit; pointer-events: none; opacity: 0; box-shadow: 0 0 56px 10px color-mix(in srgb, var(--acc) 60%, transparent); transition: opacity var(--dur-3) }
  .tile.sel .card::after { opacity: 1 }
  /* C2: one light sweep per selection */
  .shine { position: absolute; inset: 0; border-radius: inherit; overflow: hidden; pointer-events: none }
  .shine::after { content: ""; position: absolute; inset: 0; transform: translateX(-120%); background: linear-gradient(105deg, transparent 35%, rgb(255 255 255 / .22) 50%, transparent 65%) }
  @media (prefers-reduced-motion: no-preference) { .tile.sel .shine::after { animation: shine 700ms var(--ease-out) } }
  @keyframes shine { from { transform: translateX(-120%) } to { transform: translateX(120%) } }
  /* C6: running game = rotating conic ring (a big square turning inside a clipped frame) */
  .ring { position: absolute; inset: -3px; z-index: -1; border-radius: calc(var(--r-4) + 3px); overflow: hidden; pointer-events: none }
  .ring::before { content: ""; position: absolute; left: 50%; top: 50%; width: 200%; aspect-ratio: 1; transform: translate(-50%, -50%); background: conic-gradient(var(--c), transparent 30%, var(--c) 55%, transparent 80%, var(--c)) }
  @media (prefers-reduced-motion: no-preference) { .ring::before { animation: ring 3s linear infinite } }
  @keyframes ring { from { transform: translate(-50%, -50%) rotate(0deg) } to { transform: translate(-50%, -50%) rotate(360deg) } }
  .tile:focus-visible { outline: none }
  .tile:focus-visible .card { box-shadow: 0 0 0 3px var(--fg) }
  .tb, .miss { position: absolute; display: grid; place-items: center; width: 26px; height: 26px; padding: 0; border: 0; border-radius: 999px; background: rgb(0 0 0 / .6); color: var(--fg) }
  .tb { cursor: pointer; opacity: 0; transform: translateY(4px); transition: opacity var(--dur-2), background var(--dur-2), transform var(--dur-2) var(--ease-out) }
  .tb:hover { background: rgb(0 0 0 / .85) }
  .tb.l { top: 8px; left: 8px }
  .tb.r { top: 8px; right: 8px }
  .tb.star { bottom: 8px; right: 8px }
  .tb.star.on { color: var(--warn) }
  .tile:hover .tb, .tile.sel .tb, .tb:focus-visible, .tb.star.on { opacity: 1; transform: none }
  .tile .tb:active { transform: scale(.9) }
  .miss { bottom: 8px; left: 8px; color: var(--danger) }
  .addt .card { display: grid; place-items: center; color: var(--fg-2); background: rgb(255 255 255 / .04); box-shadow: inset 0 0 0 2px rgb(255 255 255 / .18) }
  .addt:hover .card { color: var(--fg); box-shadow: inset 0 0 0 2px var(--acc) }
  @keyframes rise { from { opacity: 0; transform: translateY(16px) } }

  main.grid { justify-content: flex-start; overflow-y: auto }
  main.grid .strip { flex-wrap: wrap; overflow: visible; justify-content: center; padding-top: 16px }
  main.grid .tile { width: var(--tw, 170px) }
  .name { display: block; height: 20px; margin-top: 10px; font-size: 14px; line-height: 20px; color: var(--fg-2); text-align: center; white-space: nowrap; overflow: hidden }
  .nm { display: inline-block; max-width: 100%; vertical-align: top; overflow: hidden; text-overflow: ellipsis }
  /* selected/hovered and cut: show the whole title, sliding left-right with a pause at both ends */
  @media (prefers-reduced-motion: no-preference) {
    :is(.tile:is(.sel, :hover), h1) .nm:global(.cut) { position: relative; max-width: none; overflow: visible; text-overflow: clip; animation: slide var(--d) ease-in-out infinite alternate }
  }
  /* left:100% + translateX(-100%) = row width - title width: no var() in keyframes (WebKitGTK froze the measured offset at animation start) */
  @keyframes slide { 0%, 15% { left: 0; transform: none } 85%, 100% { left: 100%; transform: translateX(-100%) } }
  .logo { --lh: clamp(70px, 14vh, 150px); display: block; width: calc(var(--lh) * var(--lf, 3) * var(--ls, 1)); max-width: 100%; max-height: calc(var(--lh) * 1.25 * var(--ls, 1)); object-fit: contain; object-position: left bottom; filter: drop-shadow(0 4px 24px rgb(0 0 0 / .5)) }
  .gbar { position: relative; z-index: 2; display: flex; align-items: center; gap: var(--s-3); padding: var(--s-3) var(--s-6); background: rgb(12 16 22 / .88); border-top: 1px solid var(--line) }
  .gt { flex: 1; min-width: 0; font: 700 22px/1.2 var(--font-display); letter-spacing: -.01em; white-space: nowrap; overflow: hidden; text-overflow: ellipsis }
  .gbar .acts { margin: 0 }
  .gbar .play { font-size: 16px; padding: 5px 26px 5px 5px; gap: 10px }
  .gbar .pi { width: 34px; height: 34px }
  .gbar .live { font-size: 14px }
  .gbar .stopb { padding: 8px 18px }
  .hint { margin: 0 0 8px }
  .btn.alt { display: block; width: 100%; text-align: left; padding: 8px 10px; font-size: 12px }
  .btn.alt code { word-break: break-all }
  .artprev figure.lg :is(img) { object-fit: contain }
  .tile.sel .name { color: var(--fg) }

  .empty { position: relative; z-index: 1; flex: 1; display: grid; place-content: center; justify-items: center; gap: 8px; color: var(--fg-2); text-align: center }

  .dot { display: inline-block; width: 8px; height: 8px; border-radius: 50%; background: var(--acc); animation: pulse 1.6s ease-in-out infinite }
  @keyframes pulse { 50% { opacity: .35 } }
  @media (prefers-reduced-motion: reduce) { .dot { animation: none } }
  :global(.rm) .dot { animation: none }
  /* Perf switches. New decorative effects in later waves must respect .nofx / .noglass / .playing too. */
  :global(.noglass) .drop { backdrop-filter: none }
  :global(.nofx) .dot, :global(.nofx) .tile { animation: none }
  :global(.rm) .hw img, :global(.nofx) .hw img, :global(.rm) .play::after, :global(.nofx) .play::after, :global(.rm) .ring::before, :global(.nofx) .ring::before, :global(.rm) .tile.sel .shine::after, :global(.nofx) .tile.sel .shine::after { animation: none }
  :global(.playing) .hw img, :global(.playing) .play::after, :global(.playing) .ring::before { animation-play-state: paused }
  :global(.playing) .dot, :global(.playing) .nm:global(.cut) { animation-play-state: paused }
  .live { display: inline-flex; align-items: center; gap: 10px; margin: var(--s-5) var(--s-2) 0 0; font: 500 17px var(--font-mono); font-variant-numeric: tabular-nums }
  .stopb { display: inline-flex; align-items: center; gap: 8px; margin-top: var(--s-5); margin-right: var(--s-2); padding: 12px 22px; border: 0; border-radius: 999px; cursor: pointer; color: var(--fg); background: rgb(255 255 255 / .12); font-weight: 600 }
  .stopb:hover { background: rgb(255 255 255 / .2) }
  .stopb:disabled { opacity: .6; cursor: default }
  .rbadge { position: absolute; bottom: 8px; left: 50%; transform: translateX(-50%); display: inline-flex; align-items: center; gap: 5px; padding: 3px 8px; border-radius: 999px; background: rgb(0 0 0 / .7); color: var(--fg); font-size: 11px; font-weight: 600; white-space: nowrap }
  .rbadge .dot { width: 6px; height: 6px; background: var(--c) }

  .tot { margin: 0 }
  .sub { margin: 14px 0 6px; font-size: 12px }
  .bars { display: flex; gap: 8px; height: 120px; align-items: flex-end; margin-top: 12px }
  .bar { flex: 1; height: 100%; display: flex; flex-direction: column; justify-content: flex-end; align-items: center; gap: 4px }
  .bar i { width: 100%; min-height: 2px; border-radius: 3px 3px 0 0; background: var(--acc); transition: height var(--dur-4) var(--ease-out) }
  .bar span { font: 11px var(--font-mono) }
  .bars.w { height: 70px }
  .form { display: grid; grid-template-columns: max-content 1fr; gap: 8px 14px; align-items: center }
  .form label { display: contents; color: var(--fg-2); font-size: 13px }
  .form label.check { display: flex; grid-column: 2; align-items: center; gap: 8px; color: var(--fg) }
  .form input:not([type]), .form select { width: 100%; height: 34px; padding: 0 10px; border: 0; border-radius: var(--r-2, 8px); background: var(--surface-2); color: var(--fg); font: 13px var(--font-mono); outline: 0 }
  .form input:focus, .form select:focus { box-shadow: 0 0 0 2px var(--acc) }
  .exes { display: flex; flex-direction: column; gap: 4px; max-height: 300px; overflow-y: auto }
  .exes label { display: flex; align-items: center; gap: 10px; padding: 8px 10px; border-radius: var(--r-3); cursor: pointer; font-size: 12px }
  .exes label.on { background: color-mix(in srgb, var(--acc) 18%, transparent) }
  .exes code { word-break: break-all; color: var(--fg) }
  .busy, .err { display: flex; align-items: center; gap: 8px; margin: 10px 0 0 }
  .busy { color: var(--fg) }
  .line { margin: 4px 0 0 24px; font: 11px var(--font-mono); color: var(--fg-dim, var(--fg)); opacity: .7; white-space: nowrap; overflow: hidden; text-overflow: ellipsis }
  .busy :global(svg) { animation: spin 1s linear infinite }
  .err { color: var(--danger) }
  @keyframes spin { to { transform: rotate(1turn) } }
  .empty .btn { margin-top: 8px }
  .cont { color: var(--fg); box-shadow: 0 0 0 1px color-mix(in srgb, var(--acc) 60%, transparent); max-width: 220px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis }
  .log { margin: 0; max-height: 50vh; overflow: auto; padding: 10px; border-radius: var(--r-2, 8px); background: var(--bg); color: var(--fg); font: 12px/1.5 var(--font-mono); white-space: pre-wrap; word-break: break-all }

  .chip.tog.on { color: var(--fg); background: color-mix(in srgb, var(--acc) 28%, transparent); box-shadow: 0 0 0 1px color-mix(in srgb, var(--acc) 60%, transparent) }
  .chip.add { color: var(--fg); background: var(--acc); color: var(--acc-fg); font-weight: 600 }
  .chip.add:hover { background: var(--acc); filter: brightness(1.1) }
  .zoom { width: 110px; accent-color: var(--acc); cursor: pointer }
  .acts { display: flex; align-items: center; gap: var(--s-2); margin-top: var(--s-5) }
  .acts .play, .acts .live, .acts .stopb { margin-top: 0 }
  .acts .play { margin-right: var(--s-2) }
  .lnk { padding: 0; border: 0; background: none; color: inherit; font: inherit; cursor: pointer }
  .lnk:hover { color: var(--fg); text-decoration: underline }
  .xrun { display: flex; flex-wrap: wrap; gap: var(--s-3); margin-top: var(--s-4) }
  .xrun figure { margin: 0; width: 48px; text-align: center }
  .xrun img, .xrun .ph { display: grid; width: 48px; aspect-ratio: 2 / 3; object-fit: cover; border-radius: var(--r-2, 6px); font-size: 16px; background: var(--surface-2, #222); --c: var(--acc) }
  .xrun figcaption { margin-top: 4px; font-size: 11px; color: var(--fg-2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap }
  .drop { position: fixed; inset: 0; z-index: 30; display: grid; place-content: center; justify-items: center; gap: 12px; pointer-events: none; font-size: 22px; font-weight: 600; background: rgb(12 16 22 / .75); backdrop-filter: blur(8px); outline: 3px dashed var(--acc); outline-offset: -24px; color: var(--fg) }
  .drop p { margin: 0 }
  .tabs { position: relative; display: flex; gap: 4px; margin-bottom: var(--s-3); border-bottom: 1px solid rgb(255 255 255 / .08) }
  .tabs button { padding: 8px 14px; border: 0; border-bottom: 2px solid transparent; background: none; color: var(--fg-2); cursor: pointer; font: inherit }
  .tabs button:hover { color: var(--fg) }
  .tabs button.on { color: var(--fg) }
  .ind { position: absolute; left: 0; bottom: -1px; width: 1px; height: 2px; transform-origin: 0 0; background: var(--acc); transition: transform var(--dur-3) var(--ease-out) }
  .pane { min-height: 250px }
  .row { display: flex; flex-wrap: wrap; gap: var(--s-2); margin-top: var(--s-3) }
  .artprev { display: flex; gap: var(--s-3); align-items: flex-start; margin-bottom: var(--s-3) }
  .artprev figure { flex: none; width: 110px; margin: 0; text-align: center; font-size: 12px }
  .artprev figure.hero { flex: 1; width: auto }
  .artprev img, .noimg { display: grid; place-items: center; width: 100%; border-radius: var(--r-3); background: var(--surface-2); color: var(--fg-2) }
  .artprev figure:not(.hero) :is(img, .noimg) { aspect-ratio: 2 / 3; object-fit: cover }
  .artprev figure.hero :is(img, .noimg) { aspect-ratio: 16 / 9; object-fit: cover }
  .artprev figcaption { margin: 4px 0 6px }
  .artprev .two { display: flex; gap: 6px; justify-content: center }
  .rmq { margin: 0 0 var(--s-2) }
  .rmc { display: flex; align-items: flex-start; gap: 10px; margin-top: 8px; color: var(--fg) }
  .rmc.off { color: var(--fg-2) }
  .rmc em { color: var(--fg-2); font-style: normal; font-size: 12px; word-break: break-all }
  .rmc .rmp { display: block; margin-top: 3px; font-size: 12px; color: var(--fg-2); word-break: break-all }
  .rmc code.rmp { font-family: ui-monospace, monospace; color: var(--fg) }
</style>

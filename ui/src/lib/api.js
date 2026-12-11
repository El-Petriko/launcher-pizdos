// Backend: Tauri commands in the app, a fake JS backend over the dummy games in the browser (Vite preview).
// Both expose the same functions; src/gui.rs is the source of truth for the shapes.
export const tauri = '__TAURI_INTERNALS__' in window;

const inv = async (cmd, args) => (await import('@tauri-apps/api/core')).invoke(cmd, args);

const DAY = 86400, now = () => Math.floor(Date.now() / 1000);
const COLORS = ['#ff3b6b', '#f2a33a', '#3ec46d', '#3aa0ff', '#9b6bff', '#c4623e', '#7fe0f0', '#e0d86b'];
const fake = ['Cyber Drift', 'Iron Lantern', 'Moss Kingdom', 'Neon Tide', 'Hollow Signal', 'Rust Prairie', 'Frost Engine', 'Paper Wolves', 'The Extraordinarily Long Chronicles of the Forgotten Kingdom']
  .map((name, i) => {
    const n = i + 1, played = i < 6, long = i === 8;
    return {
      slug: 'dummy-' + name.toLowerCase().replaceAll(' ', '-'), name,
      playtime_secs: played ? n * 5400 + 600 : 0, last_played: played ? now() - n * DAY : 0,
      favorite: played && i % 2 === 0, has_cover: !long, has_hero: false, has_logo: i % 3 === 0, logo_scale: 1, exe_missing: true, accent: COLORS[i % 8], // has_logo: cyber-drift, neon-tide, frost-engine
      days: Array.from({ length: 7 }, (_, d) => (played && 6 - d === n ? 3600 : 0)),
      weeks: [0, 0, 0, played ? 3600 + n * 1800 : 0],
      history: Array.from({ length: 365 }, (_, d) => (played && (d * 7 + n * 3) % 11 === 0 ? 900 * ((d + n) % 6 + 1) : 0)),
    };
  })
  .sort((a, b) => a.name.localeCompare(b.name));
const listeners = new Set();

export const games = () => (tauri ? inv('games') : Promise.resolve(location.search.includes('empty') ? [] : structuredClone(fake))) // ?empty = empty library in the browser;

export const problems = () => (tauri ? inv('problems') : Promise.resolve([]));

export const toggleFavorite = slug => {
  if (tauri) return inv('toggle_favorite', { slug });
  const g = fake.find(g => g.slug === slug);
  return Promise.resolve((g.favorite = !g.favorite));
};

// Fake running games: slug -> { t: crash timer | null, start: unix s }. neon-tide is "adopted" at load; iron-lantern and moss-kingdom share a prefix.
const fakeRun = { 'dummy-neon-tide': { t: null, start: now() - 25 * 60 } };
const sharedPrefix = ['dummy-iron-lantern', 'dummy-moss-kingdom'];
const fakeName = slug => fake.find(g => g.slug === slug)?.name ?? slug;
const endFake = (slug, r) => { clearTimeout(fakeRun[slug]?.t); delete fakeRun[slug]; listeners.forEach(f => f({ slug, secs: 0, error: null, log_tail: null, ...r })); };

/** Every game running now (started here or adopted from a previous launcher): [{slug, start}], start = unix seconds. */
export const running = () => (tauri ? inv('running') : Promise.resolve(Object.entries(fakeRun).map(([slug, r]) => ({ slug, start: r.start }))));

/** Starts a game; the end arrives through onPlayed. Rejects at once (nothing started) if it already runs or shares a prefix with a running game: "rulează deja <Nume> (prefix comun)".
 *  Browser: cyber-drift ends after 2 s with a short log, like a crash; the others run until stop(). */
export const play = slug => {
  if (tauri) return inv('play', { slug });
  if (fakeRun[slug]) return Promise.reject(`rulează deja ${fakeName(slug)}`);
  const other = sharedPrefix.includes(slug) && sharedPrefix.find(s => fakeRun[s]);
  if (other) return Promise.reject(`rulează deja ${fakeName(other)} (prefix comun)`);
  fakeRun[slug] = { t: null, start: now() };
  if (slug === 'dummy-cyber-drift') fakeRun[slug].t = setTimeout(() => endFake(slug, { secs: 3, log_tail: 'wine: loading dxvk\nfixme: ntdll: stub\nerr:module: cannot load game.dll\nProcess exited with code 1' }), 2000);
  return Promise.resolve();
};

/** Stops a running game, adopted included (wineserver -k); onPlayed follows. */
export const stop = slug => {
  if (tauri) return inv('stop', { slug });
  if (!fakeRun[slug]) return Promise.reject('jocul nu rulează');
  const secs = now() - fakeRun[slug].start;
  setTimeout(() => endFake(slug, { secs }), 600);
  return Promise.resolve();
};

/** tool = 'winecfg' | 'winetricks' | 'folder'. */
export const prefixTool = (slug, tool) => (tauri ? inv('prefix_tool', { slug, tool }) : Promise.resolve());

/** f({slug, secs, error, log_tail}) when a game exits (also an adopted one, with error/log_tail null); returns an unsubscribe function. */
export function onPlayed(f) {
  if (!tauri) return listeners.add(f), () => listeners.delete(f);
  const un = import('@tauri-apps/api/event').then(m => m.listen('played', e => f(e.payload)));
  return () => un.then(u => u());
}

/** f() on Alt+F4 / X / taskbar close (the window stays open until quit()). In the browser: never. */
export function onCloseRequested(f) {
  if (!tauri) return () => {};
  const un = import('@tauri-apps/api/event').then(m => m.listen('close-requested', () => f()));
  return () => un.then(u => u());
}
export const quit = () => (tauri ? inv('quit') : Promise.resolve(void (document.body.dataset.quit = '1')));

/** Fake logo: wide transparent SVG with the name, in the game's accent (or a given colour). */
// Tight width (text length): fake logos get different aspect ratios, like real ones, so same-area sizing shows.
const fakeLogo = (text, color, n = Math.min(14, text.length)) => 'data:image/svg+xml,' + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="${n * 40 + 20}" height="90"><text x="${n * 20 + 10}" y="68" font-family="sans-serif" font-size="64" font-weight="800" text-anchor="middle" fill="${color}" stroke="#000" stroke-width="2">${text.replace(/&/g, '&amp;').replace(/</g, '&lt;').slice(0, 14)}</text></svg>`);
/** Image URL for a cover (kind = 'cover' | 'hero' | 'logo'); v changes after new artwork so the webview refetches. */
export const art = (slug, kind = 'cover', v = 0) => {
  if (tauri) return `cover://localhost/${slug}?v=${v}${kind === 'hero' ? '&hero' : kind === 'logo' ? '&logo' : ''}`;
  if (kind === 'logo') { const g = fake.find(g => g.slug === slug); return fakeLogo(g?.name ?? slug, g?.accent ?? '#fff'); }
  return `/@fs${__DEV_COVERS__}/${slug}${kind === 'hero' ? '-hero' : ''}.png?v=${v}`;
};

// --- T3: entry editor, install, SteamGridDB. The fake backend keeps entries in memory. ---
const entries = {};
const fakeEntry = g => (entries[g.slug] ??= {
  name: g.name, exe: `/home/x/Games/${g.slug}/game.exe`, prefix: `/home/x/Games/prefixes/${g.slug}`, proton: 'GE-Proton10-25',
  game_id: 'umu-0', args: [], env: {}, prime: true, mangohud: false, gamemode: false,
  exe_alts: g.slug.endsWith('lantern') ? [] : altExes(g.slug), // iron-lantern starts empty: tests "Caută din nou"
});
const altExes = slug => ['game-dx12.exe', 'Launcher.exe', 'bin/game64.exe'].map(x => `/home/x/Games/${slug}/${x}`);
const wait = ms => new Promise(r => setTimeout(r, ms));

/** The game's full TOML entry (src/game.rs Game). */
export const entry = slug => (tauri ? inv('entry', { slug }) : Promise.resolve(structuredClone(fakeEntry(fake.find(g => g.slug === slug)))));
export const saveEntry = (slug, game) => {
  if (tauri) return inv('save_entry', { slug, game });
  entries[slug] = game;
  fake.find(g => g.slug === slug).name = game.name;
  return Promise.resolve();
};
/** Re-detects the other exes of a game, saves them in its entry and returns them (absolute paths, without the current exe). */
export const rescanExes = slug => {
  if (tauri) return inv('rescan_exes', { slug });
  const e = fakeEntry(fake.find(g => g.slug === slug));
  return wait(500).then(() => (e.exe_alts = [...altExes(slug), `/home/x/Games/${slug}/tools/config.exe`].filter(x => x !== e.exe)));
};
export const protons = () => (tauri ? inv('protons') : Promise.resolve(['GE-Proton10-25', 'GE-Proton9-27']));
/** Cover + hero from SteamGridDB; resolves to a summary, rejects with the reason (e.g. no API key). */
export const fetchArt = slug => (tauri ? inv('fetch_art', { slug }) : wait(800).then(() => Promise.reject('lipsește cheia SteamGridDB: pune-o în ~/.config/launcher-pizdos/steamgriddb.key')));

/** Installs/adds from any source. null = done; {name, prefix, proton, exes} = pick the exe, then create(). Rejects "Instalare anulată" after cancelInstall. */
const fakeInst = {}; // slug -> cancel fn (browser)
export const install = (slug, src, dest, name) => {
  if (tauri) return inv('install', { slug, src, dest, name });
  if (fake.some(g => g.slug === slug)) return Promise.reject(`jocul '${slug}' există deja`);
  return new Promise((ok, no) => {
    const steps = ['Citesc sursa…', 'Extrag fișierele (12%)…', 'Extrag fișierele (58%)…', 'Extrag fișierele (97%)…', 'Caut executabile…'];
    steps.forEach((line, i) => setTimeout(() => fakeInst[slug] && progress.forEach(f => f({ slug, line })), i * 300));
    const t = setTimeout(() => { delete fakeInst[slug]; ok({ name: name || slug, prefix: `/home/x/Games/prefixes/${slug}`, proton: 'GE-Proton10-25', exes: [`${src}/Game.exe`, `${src}/bin/Game-dx12.exe`] }); }, 1500);
    fakeInst[slug] = () => { clearTimeout(t); delete fakeInst[slug]; no('Instalare anulată'); };
  });
};
const progress = new Set();
/** Cancels the running install of slug; install() then rejects with "Instalare anulată". */
export const cancelInstall = slug => {
  if (tauri) return inv('cancel_install', { slug });
  fakeInst[slug]?.();
  return Promise.resolve();
};
/** f({slug, line}) with the text of the current install step; returns an unsubscribe function. */
export function onInstallProgress(f) {
  if (!tauri) return progress.add(f), () => progress.delete(f);
  const un = import('@tauri-apps/api/event').then(m => m.listen('install-progress', e => f(e.payload)));
  return () => un.then(u => u());
}
/** Spinner text for the route install() will take for this source. */
export const installRoute = src => (tauri ? inv('install_route', { src }) : Promise.resolve(/\.iso$/i.test(src) ? 'Extrag imaginea ISO…' : 'Extrag cu innoextract…'));
export const create = (slug, name, prefix, proton, exe) => {
  if (tauri) return inv('create', { slug, name, prefix, proton, exe });
  entries[slug] = { name, exe, prefix, proton, game_id: 'umu-0', args: [], env: {}, prime: true, mangohud: false, gamemode: false };
  fake.push({ slug, name, playtime_secs: 0, last_played: 0, favorite: false, has_cover: false, has_hero: false, has_logo: false, logo_scale: 1, exe_missing: true, accent: '#6f8dff', days: Array(7).fill(0), weeks: Array(4).fill(0), history: Array(365).fill(0) });
  return Promise.resolve('coperți: lipsește cheia SteamGridDB');
};

/** T0 probe: average fps reported to the Rust side (stderr), so a WebKitGTK run can be measured from the terminal. */
export const fps = n => (tauri ? inv('fps', { n }) : Promise.resolve());
export const probe = () => (tauri ? inv('probe') : Promise.resolve(location.hash.slice(1)));

// --- Etapa 4: remove + drag & drop ---
/** {prefix, prefix_bytes, prefix_why, folder, folder_bytes, folder_why}; prefix/folder = path the checkbox deletes, null = not safe (*_why says why). */
export const gameSizes = slug => {
  if (tauri) return inv('game_sizes', { slug });
  const n = slug.length;
  return wait(300).then(() => ({
    prefix: n % 3 ? `/home/x/Games/prefixes/${slug}` : null, prefix_bytes: (n % 5 + 1) * 1.3e9,
    prefix_why: n % 3 ? null : `/home/x/Games/prefixes/${slug} e folosit și de Iron Lantern`,
    folder: n % 2 ? null : `/home/x/Games/${slug}`, folder_bytes: n * 210e6 + 4e5,
    folder_why: n % 2 ? `exe-ul lipsește: /home/x/Games/${slug}/game.exe` : null,
  }));
};
/** Deletes the entry (+ covers, state, logs) and optionally the prefix and the game folder. */
export const removeGame = (slug, prefix, folder) => {
  if (tauri) return inv('remove_game', { slug, prefix, folder });
  fake.splice(fake.findIndex(g => g.slug === slug), 1);
  delete entries[slug];
  return Promise.resolve();
};

/** Files dragged over the window: over(bool) while hovering, drop(paths) on release. Browser: HTML5 events, the file name stands in for the path. Returns unsubscribe. */
export function onFileDrop(over, drop) {
  if (tauri) {
    const un = import('@tauri-apps/api/webview').then(m => m.getCurrentWebview().onDragDropEvent(e => {
      const p = e.payload;
      if (p.type === 'enter' || p.type === 'over') over(true);
      else if (p.type === 'drop') { over(false); if (p.paths.length) drop(p.paths); }
      else over(false);
    }));
    return () => un.then(u => u());
  }
  const files = e => e.dataTransfer?.types.includes('Files');
  const on = {
    dragenter: e => files(e) && over(true),
    dragover: e => files(e) && e.preventDefault(),
    dragleave: e => !e.relatedTarget && over(false),
    drop: e => { if (!files(e)) return; e.preventDefault(); over(false); const f = [...e.dataTransfer.files].map(f => f.name); if (f.length) drop(f); },
  };
  for (const k in on) window.addEventListener(k, on[k]);
  return () => { for (const k in on) window.removeEventListener(k, on[k]); };
}

// --- Etapa 5: browse + SteamGridDB picker ---
/** Native file dialog. kind = 'file' | 'dir' | 'exe' | 'image'; start = path the dialog opens in. null = cancelled. */
export const browse = (kind, start) => (tauri ? inv('browse', { kind, start: start || null }) : wait(300).then(() => ({ file: '/home/x/Downloads/setup.exe', dir: '/home/x/Games', exe: '/home/x/Games/Joc/game.exe', image: '/home/x/Pictures/poster.png' })[kind]));
/** [{id, name, year}]; rejects with the reason (e.g. no API key). */
export const sgdbSearch = query => (tauri ? inv('sgdb_search', { query }) : wait(400).then(() => [
  { id: 1001, name: query || 'Cyber Drift', year: 2019 }, { id: 1002, name: (query || 'Cyber Drift') + ' 2', year: 2023 },
  { id: 1003, name: (query || 'Cyber Drift') + ': Remastered', year: 2022 }, { id: 1004, name: (query || 'Cyber Drift') + ' (demo)', year: null },
]));
/** [{url, thumb, width, height, style, score}] sorted by score; kind = 'cover' | 'hero' | 'logo'. */
export const sgdbImages = (id, kind) => (tauri ? inv('sgdb_images', { id, kind }) : wait(600).then(() => {
  const styles = ['alternate', 'blurred', 'white_logo', 'material', 'no_logo'];
  return Array.from({ length: 10 }, (_, i) => {
    const f = fake[i % fake.length];
    const src = kind === 'logo' ? `${fakeLogo(f.name, f.accent)}#${i}` :`/@fs${__DEV_COVERS__}/${f.slug}.png?i=${i}`;
    const [width, height] = kind === 'logo' ? [[600, 200], [800, 310], [500, 500]][i % 3] : kind === 'hero' ? [[1920, 620], [3840, 1240], [1600, 650]][i % 3] : [[600, 900], [342, 482], [660, 930], [512, 512]][i % 4];
    return { url: src, thumb: src, width, height, style: styles[i % styles.length], score: 40 - i * 3 };
  });
}));
const fakeSet = (slug, kind) => wait(500).then(() => { if (kind === 'logo') fake.find(g => g.slug === slug).has_logo = true; });
export const setArtUrl = (slug, kind, url) => (tauri ? inv('set_art_url', { slug, kind, url }) : fakeSet(slug, kind));
export const setArtFile = (slug, kind, path) => (tauri ? inv('set_art_file', { slug, kind, path }) : fakeSet(slug, kind));
/** webview URL of a local image file. */
/** Local trimmed copy of a logo for the picker preview (path), or null without Tauri. One of url / path. */
export const logoPreview = (slug, url, path) => (tauri ? inv('logo_preview', { slug, url, path }) : Promise.resolve(null));
export const setLogoScale = (slug, scale) => (tauri ? inv('set_logo_scale', { slug, scale }) : wait(200).then(() => { fake.find(g => g.slug === slug).logo_scale = scale; }));
/** Logo as an object URL safe to draw on a canvas (bytes over IPC, not cover://); null when the game has none. */
export const logoBlobUrl = async slug => {
  if (!tauri) { const g = fake.find(g => g.slug === slug); return g?.has_logo ? fakeLogo(g.name, g.accent) : null; }
  const b = await inv('logo_bytes', { slug }).catch(() => null);
  return b ? URL.createObjectURL(new Blob([b], { type: 'image/png' })) : null;
};
/** Saves a canvas-drawn PNG (Blob) as the game's logo. */
export const saveLogoPng = async (slug, blob) => {
  if (!tauri) { await wait(300); fake.find(g => g.slug === slug).has_logo = true; return; }
  return inv('save_logo_png', { slug, png: Array.from(new Uint8Array(await blob.arrayBuffer())) });
};
export const fileUrl = path => (tauri ? `cover://localhost/_file?path=${encodeURIComponent(path)}` : `/@fs${__DEV_COVERS__}/${fake[0].slug}.png`);

// Pure list helpers (no DOM), tested by ui/test/list.test.mjs.

/** Fuzzy subsequence score of query q in s (higher = better), -1 = no match. Word starts and runs score more. */
export function fuzzy(q, s) {
  q = q.toLowerCase().replace(/\s+/g, '');
  s = s.toLowerCase();
  if (!q) return 0;
  let score = 0, j = 0, run = 0;
  for (let i = 0; i < s.length && j < q.length; i++) {
    if (s[i] !== q[j]) { run = 0; continue; }
    run++;
    score += 1 + run + (i === 0 || s[i - 1] === ' ' ? 3 : 0);
    j++;
  }
  return j === q.length ? score : -1;
}

export const SORTS = ['Nume', 'Timp jucat', 'Ultima dată'];

/** Favorites first, then by mode (index into SORTS); ties by name. Returns a new array. */
export function sortGames(list, mode) {
  const key = [g => 0, g => -g.playtime_secs, g => -g.last_played][mode] ?? (() => 0);
  return [...list].sort((a, b) => (b.favorite - a.favorite) || (key(a) - key(b)) || a.name.localeCompare(b.name));
}

export const FILTERS = [['fav', 'Favorite'], ['recent', 'Jucate recent'], ['miss', 'Exe lipsă']];

/** Active filters (keys of FILTERS, plus "run" = g.running, set by the app) combine with AND. "recent" = played in the last 14 days. */
export function filterGames(list, active, now = Date.now() / 1000) {
  const ok = {
    fav: g => g.favorite,
    recent: g => g.last_played > 0 && now - g.last_played <= 14 * 86400,
    miss: g => g.exe_missing,
    run: g => !!g.running,
  };
  return list.filter(g => active.every(k => ok[k]?.(g) ?? true));
}

/** Filters first; then search wins over sort: matches ordered by score. */
export function view(list, mode, q, active = []) {
  list = filterGames(list, active);
  if (!q.trim()) return sortGames(list, mode);
  return list.map(g => [fuzzy(q, g.name), g]).filter(([s]) => s >= 0).sort((a, b) => b[0] - a[0]).map(([, g]) => g);
}

/** Dropped path -> game name: "/x/Joc [DODI Repack]/setup.exe" -> "Joc". Falls back to the parent folder when the file name says nothing. */
export function guessName(path) {
  const clean = s => s.replace(/\.(exe|msi|zip|7z|rar|iso|tar\.\w+|tgz)$/i, '').replace(/[\[(][^\])]*[\])]/g, ' ').replace(/_+/g, ' ').replace(/\bsetup\b/gi, ' ').replace(/\s+/g, ' ').replace(/^[\s\-–]+|[\s\-–]+$/g, '');
  const parts = path.split(/[\\/]/).filter(Boolean);
  return clean(parts.pop() ?? '') || clean(parts.pop() ?? '');
}

/** Bytes -> "1.4 GB" / "320 MB" / "12 KB". */
export function fmtSize(b) {
  if (b >= 1e9) return (b / 1e9).toFixed(1) + ' GB';
  if (b >= 1e6) return Math.round(b / 1e6) + ' MB';
  return Math.max(0, Math.round(b / 1e3)) + ' KB';
}

export function fmtTime(secs) {
  if (secs < 60) return secs ? '<1 min' : '0 min';
  const h = Math.floor(secs / 3600), m = Math.floor((secs % 3600) / 60);
  return h ? `${h} h ${m} min` : `${m} min`;
}

export function fmtAgo(ts, now = Date.now() / 1000) {
  if (!ts) return 'niciodată';
  const d = Math.floor((now - ts) / 86400);
  if (d < 1) return 'azi';
  if (d === 1) return 'ieri';
  if (d < 30) return `acum ${d} zile`;
  const mo = Math.floor(d / 30);
  return mo === 1 ? 'acum o lună' : mo < 12 ? `acum ${mo} luni` : 'acum peste un an';
}

/** mm:ss or h:mm:ss for the in-game timer. */
export function clock(secs) {
  const h = Math.floor(secs / 3600), m = Math.floor((secs % 3600) / 60), s = Math.floor(secs % 60);
  const p = n => String(n).padStart(2, '0');
  return h ? `${h}:${p(m)}:${p(s)}` : `${p(m)}:${p(s)}`;
}

/** Game name -> file-safe slug ("Grand Theft Auto: III" -> "grand-theft-auto-iii"); src/gui.rs check_slug accepts it. */
export const slugify = s => s.normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');

/** "A=1 B=2" <-> {A: '1', B: '2'} (whitespace-separated KEY=value). Throws on a bad word. */
export function parseEnv(s) {
  const o = {};
  for (const w of s.split(/\s+/).filter(Boolean)) {
    const i = w.indexOf('=');
    if (i < 1) throw new Error(`variabilă invalidă: „${w}” (CHEIE=valoare)`);
    o[w.slice(0, i)] = w.slice(i + 1);
  }
  return o;
}
export const envText = o => Object.entries(o ?? {}).map(([k, v]) => `${k}=${v}`).join(' ');

/** Element-wise sum of the games' history arrays (365 numbers each, oldest first). */
export const sumHistory = games => games.reduce((a, g) => (g.history ?? []).map((x, i) => x + (a[i] ?? 0)), Array(365).fill(0));

/** Heatmap intensity: 0 = nothing, 1..4 by seconds played that day. */
export const level = s => (s <= 0 ? 0 : s < 1800 ? 1 : s < 3600 ? 2 : s < 7200 ? 3 : 4);

const ymd = d => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;

/** History (last element = today) -> 53 columns x 7 rows (Sunday first, GitHub style); cells outside the range are null. */
export function heatColumns(hist, now = new Date()) {
  const lead = now.getDay(); // empty cells before the oldest day
  const cols = Array.from({ length: 53 }, () => Array(7).fill(null));
  hist.forEach((secs, d) => {
    const i = lead + d, day = new Date(now.getFullYear(), now.getMonth(), now.getDate() - (hist.length - 1 - d));
    cols[Math.floor(i / 7)][i % 7] = { secs, date: ymd(day), level: level(secs) };
  });
  return cols;
}

/** Last n weeks (7-day blocks ending today), oldest first. */
export const weekTotals = (hist, n = 12) =>
  Array.from({ length: n }, (_, k) => hist.slice(Math.max(0, hist.length - 7 * (n - k)), hist.length - 7 * (n - k - 1)).reduce((a, b) => a + b, 0));

/** Makes `pick` (one of g.exe_alts) the game's exe: the old exe joins the alternatives. Returns {exe, exe_alts}; g is untouched. */
export function swapExe(g, pick) {
  const alts = (g.exe_alts ?? []).filter(x => x !== pick);
  return { exe: pick, exe_alts: g.exe && g.exe !== pick ? [...alts, g.exe] : alts };
}

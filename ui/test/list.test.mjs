import assert from 'node:assert/strict';
import { fuzzy, sortGames, view, fmtTime, fmtAgo, clock, swapExe } from '../src/lib/list.js';

assert.equal(fuzzy('nt', 'Neon Tide') > 0, true);
assert.equal(fuzzy('xyz', 'Neon Tide'), -1);
assert.ok(fuzzy('neon', 'Neon Tide') > fuzzy('neon', 'Nine Eons'));
assert.equal(fuzzy('', 'a'), 0);

const g = (name, o = {}) => ({ name, favorite: false, playtime_secs: 0, last_played: 0, ...o });
const L = [g('B', { playtime_secs: 9 }), g('A', { last_played: 5 }), g('C', { favorite: true })];
assert.deepEqual(sortGames(L, 0).map(x => x.name), ['C', 'A', 'B']);
assert.deepEqual(sortGames(L, 1).map(x => x.name), ['C', 'B', 'A']);
assert.deepEqual(sortGames(L, 2).map(x => x.name), ['C', 'A', 'B']);
assert.deepEqual(view(L, 0, 'b').map(x => x.name), ['B']);

assert.equal(fmtTime(0), '0 min');
assert.equal(fmtTime(5400 + 120), '1 h 32 min');
assert.equal(fmtAgo(0), 'niciodată');
assert.equal(fmtAgo(1000, 1000 + 2 * 86400), 'acum 2 zile');
assert.equal(clock(3725), '1:02:05');
assert.equal(clock(65), '01:05');
console.log('list ok');

import { slugify, parseEnv, envText } from '../src/lib/list.js';
assert.equal(slugify('Grand Theft Auto: III'), 'grand-theft-auto-iii');
assert.equal(slugify('  Ștefan cel Mare!  '), 'stefan-cel-mare');
assert.deepEqual(parseEnv(' DXVK_HUD=fps  A=b=c '), { DXVK_HUD: 'fps', A: 'b=c' });
assert.throws(() => parseEnv('=x'));
assert.throws(() => parseEnv('NOEQ'));
assert.equal(envText(parseEnv('A=1 B=2')), 'A=1 B=2');
console.log('list ok (T3)');

import { sumHistory, level, heatColumns, weekTotals } from '../src/lib/list.js';
const h = Array(365).fill(0); h[364] = 100; h[0] = 4000; h[357] = 60;
assert.equal(sumHistory([{ history: h }, { history: h }])[364], 200);
assert.deepEqual([0, 1, 1800, 3600, 7200].map(level), [0, 1, 2, 3, 4]);
const wed = new Date(2026, 11, 9); // Wednesday, getDay() = 3
const cols = heatColumns(h, wed);
assert.equal(cols.length, 53);
assert.ok(cols.every(c => c.length === 7));
assert.equal(cols[0][2], null);
assert.equal(cols[0][3].date, '2025-12-10'); // 364 days before today
assert.equal(cols[0][3].level, 3);
assert.equal(cols[52][3].date, '2026-12-09');
assert.equal(cols[52][3].secs, 100);
assert.equal(cols[52][4], null);
assert.equal(cols.flat().filter(Boolean).length, 365);
const wk = weekTotals(h);
assert.equal(wk.length, 12);
assert.deepEqual(wk.slice(10), [60, 100]); // index 357 is 7 days back: previous week

import { filterGames, guessName, fmtSize } from '../src/lib/list.js';
{
  const n = 1e6, f = (name, o) => ({ name, favorite: false, last_played: 0, exe_missing: false, playtime_secs: 0, ...o });
  const L2 = [f('A', { favorite: true, last_played: n - 86400 }), f('B', { last_played: n - 20 * 86400, exe_missing: true }), f('C', { favorite: true, exe_missing: true })];
  const names = a => a.map(x => x.name);
  assert.deepEqual(names(filterGames(L2, [], n)), ['A', 'B', 'C']);
  assert.deepEqual(names(filterGames(L2, ['fav'], n)), ['A', 'C']);
  assert.deepEqual(names(filterGames(L2, ['recent'], n)), ['A']);
  assert.deepEqual(names(filterGames(L2, ['fav', 'miss'], n)), ['C']);
  assert.deepEqual(names(view(L2, 0, '', ['miss'])), ['C', 'B']);
  assert.deepEqual(names(filterGames([...L2, f('D', { running: true })], ['run'], n)), ['D']);
}
assert.equal(guessName('/home/x/Downloads/Cyber Drift [DODI Repack]'), 'Cyber Drift');
assert.equal(guessName('/d/Game_Name_setup.exe'), 'Game Name');
assert.equal(guessName('C:\\d\\Foo Bar (v1.2)\\setup.exe'), 'Foo Bar');
assert.equal(guessName('/d/Joc.7z'), 'Joc');
assert.equal(fmtSize(1.5e9), '1.5 GB');
assert.equal(fmtSize(320e6), '320 MB');
console.log('list ok (etapa 4)');

assert.deepEqual(swapExe({ exe: 'a', exe_alts: ['b', 'c'] }, 'b'), { exe: 'b', exe_alts: ['c', 'a'] });
assert.deepEqual(swapExe({ exe: 'a' }, 'b'), { exe: 'b', exe_alts: ['a'] });
assert.deepEqual(swapExe({ exe: 'a', exe_alts: ['a', 'b'] }, 'a'), { exe: 'a', exe_alts: ['b'] });

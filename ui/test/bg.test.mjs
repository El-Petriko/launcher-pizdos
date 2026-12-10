import assert from 'node:assert/strict';
import { accentFg } from '../src/lib/bg.js';

assert.equal(accentFg('#ffffff'), '#0c1016');
assert.equal(accentFg('#000000'), '#ffffff');
assert.equal(accentFg('#6f8dff'), '#ffffff'); // L ~ 0.30
console.log('bg ok');

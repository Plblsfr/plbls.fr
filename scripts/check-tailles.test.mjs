import assert from 'node:assert/strict';
import { test } from 'node:test';
import { ignore, tropPetites } from './check-tailles.mjs';

const refusees = (texte) => tropPetites(texte).map((t) => t.regle);

test('refuse un texte sous 12 px, dans toutes les écritures', () => {
  assert.deepEqual(refusees('.a { font-size: 11.5px; color: red; }'), ['font-size: 11.5px']);
  assert.equal(refusees('.a { font: 700 11px/20px var(--f-texte); }').length, 1);
  assert.equal(refusees('.a { font-size: 0.7rem; }\n.b { font-size: 8pt; }').length, 2);
  assert.equal(refusees('.a { font-size: clamp(10px, 2vw, 20px); }').length, 1);
  assert.equal(refusees('<p style:font-size="10px">').length, 1);
  assert.equal(refusees("el.style.fontSize = '9px'").length, 1);
  assert.deepEqual(tropPetites('.a { color: red; }\n.b { font-size: 9px; }').map((t) => t.ligne), [2]);
});

test('accepte 12 px et plus, la taille minimale et les tailles relatives', () => {
  for (const css of ['.a { font-size: 12px; padding: 2px; }', '.a { font-size: var(--t-min); height: 4px; }', '.a { font: 600 12px/10px var(--f); }', '.a { font-size: max(var(--t-min), 0.72em); }', '.a { font-size: 0; }', '.a { font-size: 0.75rem; }', '.a { font-weight: 600; width: 3px; }'])
    assert.deepEqual(refusees(css), [], css);
});

test('laisse de côté les copies, les fichiers tiers et Virage', () => {
  assert.ok(ignore('web/estompe/src/vendor/plbls-ui/plbls-ui.min.css'));
  assert.ok(ignore('apps/virage/android/a.html'));
  assert.ok(!ignore('web/estompe/src/app.css'));
});

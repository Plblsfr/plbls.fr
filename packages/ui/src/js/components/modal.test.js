import { afterEach, beforeAll, expect, test } from 'vitest';
import './modal.js';

beforeAll(() => Object.defineProperty(HTMLElement.prototype, 'offsetParent', { configurable: true, get() { return this.closest('[hidden]') ? null : document.body; } }));
afterEach(() => {
  document.body.replaceChildren();
  delete globalThis.matchMedia;
});

const ouvrir = async (html) => {
  const el = document.createElement('plbls-modal');
  el.setAttribute('title', 'Essai');
  el.innerHTML = html;
  el.open = true;
  document.body.append(el);
  await Promise.resolve();
  return el;
};
const echap = (cible = document.body) => {
  const e = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
  cible.dispatchEvent(e);
};
const PIED = '<button class="plbls-button plbls-button--contour">Annuler</button><button class="plbls-button">Créer</button>';

test('le curseur va sur ce que la page désigne, sinon le premier champ, sinon le bouton principal, sinon « Fermer »', async () => {
  await ouvrir(`<select></select><input id="nom" autofocus>${PIED}`);
  expect(document.activeElement.id).toBe('nom');
  await ouvrir(`<input type="checkbox"><input id="premier">${PIED}`);
  expect(document.activeElement.id).toBe('premier');
  await ouvrir(PIED);
  expect(document.activeElement.textContent).toBe('Créer');
  await ouvrir('<p>Texte</p><button class="plbls-button plbls-button--danger">Supprimer</button>');
  expect(document.activeElement.getAttribute('aria-label')).toBe('Fermer');
});

test('au doigt, un champ que la page ne désigne pas ne lève pas le clavier', async () => {
  globalThis.matchMedia = () => ({ matches: true });
  await ouvrir(`<input>${PIED}`);
  expect(document.activeElement.textContent).toBe('Créer');
});

test('Échap ferme la dernière modale ouverte, même quand le curseur est revenu à la page', async () => {
  const a = await ouvrir(PIED);
  const b = await ouvrir(PIED);
  document.activeElement.blur();
  echap();
  expect([a.open, b.open]).toEqual([true, false]);
  echap();
  expect(a.open).toBe(false);
});

test('Échap ne ferme rien quand la touche est déjà traitée ou part d’une autre surcouche', async () => {
  const a = await ouvrir(PIED);
  const menu = document.createElement('div');
  menu.setAttribute('role', 'menu');
  document.body.append(menu);
  echap(menu);
  expect(a.open).toBe(true);
  document.body.addEventListener('keydown', (e) => e.preventDefault(), { once: true });
  echap();
  expect(a.open).toBe(true);
});

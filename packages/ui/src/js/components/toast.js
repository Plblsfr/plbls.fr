import { define, h } from '../util.js';

class Minuterie {
  constructor(fin, ms) {
    this.fin = fin;
    this.reste = ms;
    this.reprendre();
  }

  reprendre() {
    clearTimeout(this.id);
    this.debut = Date.now();
    this.id = setTimeout(this.fin, this.reste);
  }

  suspendre() {
    clearTimeout(this.id);
    this.reste = Math.max(1000, this.reste - (Date.now() - this.debut));
  }
}

/**
 * <plbls-toast-container></plbls-toast-container>   (à poser une fois ; créé tout seul sinon)
 *
 * import { toast } from '@plbls/ui'   |   window.plbls.toast.success('Enregistré')
 */
export class PlblsToastContainer extends HTMLElement {
  #timers = new Map();
  #fermetures = new Map();
  #seq = 0;

  connectedCallback() {
    this.classList.add('plbls-toast-pile');
  }

  disconnectedCallback() {
    this.clear();
  }

  show(text, type = 'info', durationMs = 4000, { action, onclose } = {}) {
    const id = ++this.#seq;
    const error = type === 'erreur';
    const close = h('button', { type: 'button', class: 'plbls-toast__fermer', 'aria-label': 'Fermer' }, h('span', { 'aria-hidden': 'true' }, '✕'));
    const el = h(
      'div',
      { class: `plbls-toast${type === 'info' ? '' : ` plbls-toast--${type}`}`, role: error ? 'alert' : 'status', 'aria-live': error ? 'assertive' : 'polite', 'data-id': id },
      h('span', {}, text),
    );
    if (action) {
      const bouton = h('button', { type: 'button', class: 'plbls-toast__action' }, action.label);
      bouton.addEventListener('click', () => {
        this.dismiss(id);
        action.run();
      });
      el.append(bouton);
    }
    el.append(close);
    close.addEventListener('click', () => this.dismiss(id));
    if (onclose) this.#fermetures.set(id, onclose);
    this.append(el);
    if (durationMs > 0) {
      const minuterie = new Minuterie(() => this.dismiss(id), durationMs);
      this.#timers.set(id, minuterie);
      for (const e of ['pointerenter', 'focusin']) el.addEventListener(e, () => minuterie.suspendre());
      for (const e of ['pointerleave', 'focusout']) el.addEventListener(e, () => this.#timers.has(id) && minuterie.reprendre());
    }
    return id;
  }

  dismiss(id) {
    clearTimeout(this.#timers.get(id)?.id);
    this.#timers.delete(id);
    this.querySelector(`[data-id="${id}"]`)?.remove();
    const onclose = this.#fermetures.get(id);
    this.#fermetures.delete(id);
    onclose?.();
  }

  clear() {
    this.#timers.forEach((m) => clearTimeout(m.id));
    this.#timers.clear();
    this.#fermetures.clear();
    this.replaceChildren();
  }
}

define('plbls-toast-container', PlblsToastContainer);

function container() {
  let el = document.querySelector('plbls-toast-container');
  if (!el) {
    el = document.createElement('plbls-toast-container');
    document.body.append(el);
  }
  return el;
}

export const toast = {
  /**
   * @param {'info'|'succes'|'erreur'} [type]
   * @param {number} [durationMs] 0 : reste jusqu'à ce qu'on le ferme ; le survol et le focus suspendent le délai
   * @param {{ action?: { label: string; run: () => void }; onclose?: () => void }} [options]
   */
  show: (text, type = 'info', durationMs = 4000, options = {}) => container().show(text, type, durationMs, options),
  success: (text) => toast.show(text, 'succes'),
  error: (text) => toast.show(text, 'erreur'),
  info: (text) => toast.show(text, 'info'),
  remove: (id) => container().dismiss(id),
  clear: () => container().clear(),
};

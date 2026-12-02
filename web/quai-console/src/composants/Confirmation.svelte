<script lang="ts">
  import { tick } from 'svelte'
  import Icone from './Icone.svelte'
  import { confirmation, peutValider } from '../lib/confirmation.svelte'

  const d = $derived(confirmation.en)
  let valeur = $state('')
  let coche = $state(false)
  let boite = $state<HTMLElement>()
  let precedent: Element | null = null

  $effect(() => {
    if (!d) return
    valeur = d.saisie?.valeur ?? ''
    coche = false
    precedent = document.activeElement
    void tick().then(() => {
      const cible = d.destructif ? boite?.querySelector<HTMLElement>('[data-annuler]') : (boite?.querySelector<HTMLElement>('input') ?? boite?.querySelector<HTMLElement>('[data-ok]'))
      cible?.focus()
    })
    return () => (precedent as HTMLElement | null)?.focus?.()
  })

  const valide = $derived(d ? peutValider(d, valeur, coche) : false)
  const fermer = (ok: boolean) => d?.resoudre({ ok, valeur })
  const valider = () => valide && fermer(true)

  function touche(e: KeyboardEvent) {
    if (!d || !boite) return
    if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); return fermer(false) }
    if (e.key === 'Enter' && !d.destructif && !(e.target instanceof HTMLButtonElement)) { e.preventDefault(); return valider() }
    if (e.key !== 'Tab') return
    const f = [...boite.querySelectorAll<HTMLElement>('input:not([disabled]), button:not([disabled])')]
    const i = f.indexOf(document.activeElement as HTMLElement)
    e.preventDefault()
    f[e.shiftKey ? (i <= 0 ? f.length - 1 : i - 1) : i === f.length - 1 ? 0 : i + 1]?.focus()
  }
</script>

<svelte:window onkeydowncapture={touche} />

{#if d}
  <div class="cf-fond" role="presentation" onpointerdown={(e) => { if (e.target === e.currentTarget) fermer(false) }}>
    <div class="cf" class:cf--destructif={d.destructif} bind:this={boite} role={d.destructif ? 'alertdialog' : 'dialog'} aria-modal="true" aria-labelledby="cf-titre" aria-describedby={d.message ? 'cf-message' : undefined}>
      <div class="cf-tete">
        <span class="cf-icone" aria-hidden="true"><Icone name={d.destructif ? 'alerte' : 'info'} size={22} /></span>
        <div class="cf-texte">
          <h3 id="cf-titre">{d.titre}</h3>
          {#if d.message}<p id="cf-message">{d.message}</p>{/if}
        </div>
      </div>
      {#if d.saisie || d.case}
        <div class="cf-corps">
          {#if d.saisie}
            <div class="plbls-field">
              <label class="plbls-field__label" for="cf-saisie">{d.saisie.label}</label>
              <input id="cf-saisie" class="plbls-input" bind:value={valeur} autocomplete="off" />
            </div>
          {/if}
          {#if d.case}<label class="cf-case"><input type="checkbox" bind:checked={coche} /><span>{d.case}</span></label>{/if}
        </div>
      {/if}
      <div class="cf-actions">
        <button class="plbls-button plbls-button--contour" data-annuler onclick={() => fermer(false)}>Annuler</button>
        <button class="plbls-button" class:plbls-button--danger={d.destructif} data-ok disabled={!valide} onclick={valider}>{d.action ?? 'Confirmer'}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .cf-fond { position: fixed; inset: 0; z-index: 250; display: grid; place-items: center; padding: 16px; background: color-mix(in srgb, var(--encre) 30%, transparent); backdrop-filter: blur(6px); }
  .cf { display: flex; flex-direction: column; width: min(460px, 100%); max-height: 100%; overflow-y: auto; border-radius: var(--r-xl); background: var(--surface); box-shadow: var(--o3); }
  .cf-tete { display: flex; align-items: flex-start; gap: 14px; padding: 24px 28px 16px; }
  .cf-icone { display: grid; place-items: center; flex: none; width: 44px; height: 44px; border-radius: 14px; background: var(--attention-fond); color: var(--attention); }
  .cf--destructif .cf-icone { background: var(--danger-fond); color: var(--danger); }
  .cf-texte { display: grid; gap: 4px; min-width: 0; }
  h3 { margin: 0; font-family: var(--f-titre); font-size: 20px; font-weight: 700; }
  p { margin: 0; color: var(--gris); overflow-wrap: anywhere; }
  .cf-corps { display: grid; gap: 12px; padding: 0 28px 20px; }
  .cf-case { display: inline-flex; align-items: center; gap: 10px; color: var(--encre-2); font-size: 14px; cursor: pointer; }
  .cf-case input { width: 18px; height: 18px; accent-color: var(--encre); }
  .cf-actions { display: flex; justify-content: flex-end; flex-wrap: wrap; gap: 8px; padding: 16px 28px; border-top: 1px solid var(--trait); background: var(--surface-2); }
</style>

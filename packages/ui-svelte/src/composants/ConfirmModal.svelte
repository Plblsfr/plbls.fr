<script lang="ts">
  import { tick } from 'svelte'
  import Icon from './Icon.svelte'
  import { confirmation, peutValider } from '../lib/confirm.svelte'
  import { bouclerTab } from '../lib/focus'
  import { fermableParRetour } from '../lib/retour'

  const d = $derived(confirmation.en)
  let valeur = $state('')
  let coche = $state(false)
  let refus = $state('')
  let verifie = $state(false)
  let boite = $state<HTMLElement>()
  let precedent: Element | null = null

  $effect(() => {
    if (!d) return
    valeur = d.saisie?.valeur ?? ''
    coche = false
    refus = ''
    verifie = false
    precedent = document.activeElement
    void tick().then(() => {
      const cible = boite?.querySelector<HTMLElement>('input:not([type=checkbox])') ?? boite?.querySelector<HTMLElement>(d.destructif ? '[data-annuler]' : '[data-ok]')
      cible?.focus()
      if (d.saisie?.valeur) (cible as HTMLInputElement | undefined)?.select()
    })
    return () => (precedent as HTMLElement | null)?.focus?.()
  })

  const valide = $derived(d ? peutValider(d, valeur, coche) : false)
  const fermer = (ok: boolean) => d?.resoudre({ ok, valeur })
  $effect(() => { if (d) return fermableParRetour(() => fermer(false)) })
  async function valider() {
    if (!d || !valide || verifie) return
    const demande = d
    if (d.saisie?.verifier) {
      verifie = true
      const motif = await d.saisie.verifier(valeur)
      if (confirmation.en !== demande) return
      verifie = false
      refus = motif
      if (motif) { boite?.querySelector<HTMLElement>('#confirm-saisie')?.focus(); return }
    }
    fermer(true)
  }

  function key(e: KeyboardEvent) {
    if (!d) return
    if (e.key === 'Escape') {
      e.preventDefault()
      e.stopPropagation()
      return fermer(false)
    }
    if (e.key === 'Enter' && !d.destructif && !(e.target instanceof HTMLButtonElement)) {
      e.preventDefault()
      return valider()
    }
    bouclerTab(e, boite, 'input, button')
  }
</script>

<svelte:window onkeydowncapture={key} />

{#if d}
  <div class="confirm-back" role="presentation" onpointerdown={(e) => { if (e.target === e.currentTarget) fermer(false) }}>
    <div class="confirm" class:destructif={d.destructif} bind:this={boite} role={d.destructif ? 'alertdialog' : 'dialog'} aria-modal="true" aria-labelledby="confirm-titre" aria-describedby={d.message ? 'confirm-msg' : undefined}>
      <div class="confirm-head">
        <span class="confirm-icon" aria-hidden="true"><Icon name={d.destructif ? 'alerte' : 'info'} size={22} /></span>
        <div class="confirm-text">
          <h3 id="confirm-titre">{d.titre}</h3>
          {#if d.message}<p id="confirm-msg">{d.message}</p>{/if}
        </div>
      </div>
      {#if d.saisie || d.case}
        <div class="confirm-body">
          {#if d.saisie}
            <div class="plbls-field plbls-field--large">
              <label class="plbls-field__label" for="confirm-saisie">{d.saisie.label}</label>
              <input id="confirm-saisie" class="plbls-input" class:plbls-input--error={!!refus} bind:value={valeur} autocomplete="off" aria-required={d.saisie.requis ? true : undefined} aria-invalid={!!refus} aria-describedby={refus ? 'confirm-refus' : d.saisie.requis ? 'confirm-requis' : undefined} oninput={() => (refus = '')} />
              {#if refus}<span class="plbls-field__message" id="confirm-refus" role="alert">{refus}</span>{:else if d.saisie.requis}<span class="plbls-field__aide" id="confirm-requis">{d.saisie.requis}</span>{/if}
            </div>
          {/if}
          {#if d.case}<label class="confirm-case"><input type="checkbox" bind:checked={coche} /><span>{d.case}</span></label>{/if}
        </div>
      {/if}
      <div class="confirm-actions">
        <button class="plbls-button plbls-button--contour" data-annuler onclick={() => fermer(false)}>{d.annuler ?? 'Annuler'}</button>
        {#if d.refus}<button class="plbls-button plbls-button--contour" onclick={() => d.resoudre({ ok: false, refus: true, valeur })}>{d.refus}</button>{/if}
        <button class="plbls-button" class:plbls-button--danger={d.destructif} data-ok disabled={!valide || verifie} onclick={valider}>{d.action ?? 'Confirmer'}</button>
      </div>
    </div>
  </div>
{/if}

<script lang="ts">
  import Accessoire from '../components/evenements/Accessoire.svelte'
  import { Alerte, Bouton } from '@plbls/ui-svelte'
  import { app } from '../lib/store.svelte'
  import { logout } from '../lib/auth'
  import { ApiError } from '../lib/api'
  import { messageOf } from '../lib/ui'
  import { pseudoPropose } from '../lib/format'

  let pseudo = $state('')
  let error = $state('')
  let field = $state(false)
  let busy = $state(false)
  let champ = $state<HTMLInputElement>()
  const saisi = $derived(pseudo.trim())
  const permis = $derived(/^[A-Za-z0-9_.-]*$/.test(saisi))
  const propose = $derived(permis ? '' : pseudoPropose(saisi))
  function prendre() {
    pseudo = propose
    error = ''
    field = false
  }

  async function submit(e: Event) {
    e.preventDefault()
    error = ''
    field = !permis || saisi.length < 3
    if (field) {
      if (permis) error = 'Ton pseudo doit avoir au moins 3 lettres ou chiffres.'
      champ?.focus()
      return
    }
    busy = true
    try {
      await app.activate(saisi)
    } catch (err) {
      if (err instanceof ApiError && err.code === 'already_activated') return void app.boot()
      if (err instanceof ApiError && err.code === 'forbidden') return void app.boot()
      field = err instanceof ApiError && err.code.includes('pseudo')
      error = messageOf(err)
    } finally {
      busy = false
    }
  }
</script>

<div class="acces">
  <form class="acces-carte" novalidate onsubmit={submit}>
    <span class="acces-logo" aria-hidden="true">E<Accessoire /></span>
    <h1><span class="v-surl">Bienvenue</span>.</h1>
    <p class="acces-texte">Tu es connecté. Pour activer ton compte Plbls, choisis un pseudo.</p>
    {#if error}<Alerte ton="danger">{error}</Alerte>{/if}
    <div class="plbls-field">
      <label class="plbls-field__label" for="pseudo">Pseudo</label>
      <input id="pseudo" class="plbls-input" class:plbls-input--error={field} bind:this={champ} bind:value={pseudo} maxlength="20" autocomplete="nickname" autocapitalize="words" spellcheck="false" aria-describedby="pseudo-aide pseudo-refus" aria-invalid={field || undefined} required />
      <span class="plbls-field__aide" id="pseudo-aide">3 à 20 lettres ou chiffres, sans accent ni espace.</span>
      <div class="pseudo-refus" id="pseudo-refus" role="status">
        {#if !permis}
          <span>{propose ? 'Les accents et les espaces ne passent pas.' : 'Ces caractères ne passent pas : écris ton pseudo avec des lettres sans accent.'}</span>
          {#if propose}<Bouton variante="contour" onclick={prendre}>Prendre {propose}</Bouton>{/if}
        {/if}
      </div>
    </div>
    <button class="plbls-button plbls-button--block" class:is-busy={busy} disabled={busy}>Activer mon compte</button>
    <Bouton variante="lien" class="acces-second" onclick={() => logout()}>Se déconnecter</Bouton>
  </form>
</div>

<style>
  .pseudo-refus:empty { display: none; }
  .pseudo-refus { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px 12px; margin-top: 6px; font-size: 14px; color: var(--danger); }
</style>

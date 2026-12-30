<script lang="ts">
  import Accessoire from '../components/evenements/Accessoire.svelte'
  import ChampPseudo from '../components/ChampPseudo.svelte'
  import { Alerte, Bouton, Icon } from '@plbls/ui-svelte'
  import { app } from '../../../apps/estompe/lib/store.svelte'
  import { logout } from '../../../socle/lib/auth'
  import { ApiError } from '../../../apps/estompe/lib/api'
  import { messageOf } from '../../../socle/lib/ui'

  let pseudo = $state(app.pseudoPropose)
  let refuse = $state('')
  let error = $state('')
  let busy = $state(false)
  let champ: ChampPseudo

  async function submit(e: Event) {
    e.preventDefault()
    error = ''
    const choisi = champ.verifier()
    if (!choisi) return
    busy = true
    try {
      await app.activate(choisi)
    } catch (err) {
      if (err instanceof ApiError && (err.code === 'already_activated' || err.code === 'forbidden')) return void app.boot()
      if (err instanceof ApiError && err.code.includes('pseudo')) refuse = messageOf(err)
      else error = messageOf(err)
    } finally {
      busy = false
    }
  }
</script>

<main class="acces">
  <form class="acces-carte" novalidate onsubmit={submit}>
    <span class="acces-logo" aria-hidden="true"><Icon name="plbls" size={36} /><Accessoire /></span>
    <h1><span class="v-surl">Bienvenue</span>.</h1>
    <p class="acces-texte">Tu es connecté. Pour activer ton compte Plbls, choisis un pseudo.</p>
    {#if error}<Alerte ton="danger">{error}</Alerte>{/if}
    <ChampPseudo bind:this={champ} bind:pseudo bind:refuse />
    <Bouton type="submit" bloc occupe={busy}>Activer mon compte</Bouton>
    <Bouton variante="lien" class="acces-second" onclick={() => logout()}>Se déconnecter</Bouton>
  </form>
</main>

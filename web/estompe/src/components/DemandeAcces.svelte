<script lang="ts">
  import { Alerte, Bouton } from '@plbls/ui-svelte'
  import { api } from '../lib/api'
  import { messageOf } from '../lib/ui'
  import type { ServiceADemander } from '../lib/arrivee'
  import type { EtatDemande } from '../lib/types'

  const RELECTURE = 30_000
  let { service = 'estompe', onouvert }: { service?: 'estompe' | ServiceADemander; onouvert: () => void } = $props()
  let etat = $state<EtatDemande | ''>('')
  let erreur = $state('')
  let occupe = $state(false)

  async function relire() {
    try {
      const me = await api.me()
      if (service === 'estompe' && me.allowed) return onouvert()
      const vu = me.access_requests?.[service]
      if (vu) etat = vu
      if (service !== 'estompe' && etat === 'pending' && (await api.requestAccess(service)).state === 'granted') onouvert()
    } catch { return }
  }

  async function demander() {
    occupe = true
    erreur = ''
    try {
      etat = (await api.requestAccess(service)).state
      if (etat === 'granted') onouvert()
    } catch (e) {
      erreur = messageOf(e, 'Ta demande n\'est pas partie. Réessaie dans un instant.')
    } finally {
      occupe = false
    }
  }

  $effect(() => {
    void relire()
    const visible = () => { if (document.visibilityState === 'visible') void relire() }
    const t = setInterval(visible, RELECTURE)
    document.addEventListener('visibilitychange', visible)
    window.addEventListener('focus', visible)
    return () => {
      clearInterval(t)
      document.removeEventListener('visibilitychange', visible)
      window.removeEventListener('focus', visible)
    }
  })
</script>

{#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
{#if etat === 'pending'}
  <Alerte ton="ok">Ta demande est partie. Cette page s'ouvrira toute seule quand l'accès sera donné.</Alerte>
{:else if etat === 'refused'}
  <Alerte ton="attention">Ta demande a été refusée. Si c'est une erreur, écris à l'administrateur : il peut encore t'ouvrir l'accès.</Alerte>
{:else}
  <Bouton bloc {occupe} onclick={demander}>Demander l'accès</Bouton>
{/if}

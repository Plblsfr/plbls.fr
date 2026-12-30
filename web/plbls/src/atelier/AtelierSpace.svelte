<script lang="ts">
  import { EtatVide } from '@plbls/ui-svelte'
  import Entete from '../../../socle/components/Entete.svelte'
  import { signaler } from '../signalements/report'
  import { reportNav } from '../signalements/report.svelte'
  import { messageOf } from '../../../socle/lib/ui'
  import { hrefs, router } from '../../../socle/lib/route.svelte'
  import { config } from '../../../socle/lib/config'
  import { adresseAtelier, lireIdee, signalementDe } from './atelier'

  let { adresse = adresseAtelier() }: { adresse?: string } = $props()
  const origine = $derived(new URL(adresse).origin)
  let cadre = $state<HTMLIFrameElement>()
  let ouvert = $state(false)

  async function recevoir(e: MessageEvent) {
    if (!cadre || e.source !== cadre.contentWindow || e.origin !== origine) return
    if (e.data?.atelier === 'ouvert') { ouvert = true; return }
    if (e.data?.atelier === 'quitter') return router.revenir(hrefs.home())
    if (e.data?.atelier !== 'idee') return
    const repondre = (r: { ok: boolean; erreur?: string }) => cadre?.contentWindow?.postMessage({ atelier: 'reponse', numero: e.data.numero, ...r }, origine)
    const idee = lireIdee(e.data.idee)
    if (!idee) return repondre({ ok: false, erreur: 'Cette idée est incomplète.' })
    try {
      await signaler(signalementDe(idee), idee.images)
      reportNav.envois++
      repondre({ ok: true })
    } catch (err) { repondre({ ok: false, erreur: messageOf(err, 'Envoi impossible.') }) }
  }
</script>

<svelte:window onmessage={recevoir} />
<Entete titre="Atelier" />
{#if config.copie}
  <EtatVide icone="pinceau">Tu es déjà dans l’Atelier.</EtatVide>
{:else}
  <div class={['cadre-atelier', ouvert && 'ouvert']}>
    <iframe bind:this={cadre} src={adresse} title="Atelier : proposer une modification de Plbls" allow="clipboard-write"></iframe>
  </div>
{/if}

<style>
  .cadre-atelier { display: flex; flex: 1; min-height: 0; }
  .ouvert { position: fixed; inset: 0; z-index: 60; padding: max(env(safe-area-inset-top), var(--cadre-h, 0px)) env(safe-area-inset-right) env(safe-area-inset-bottom) env(safe-area-inset-left); background: var(--papier); }
  iframe { flex: 1; width: 100%; min-height: 0; border: 0; background: var(--papier); }
</style>

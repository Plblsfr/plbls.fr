<script lang="ts">
  import { Alerte, Bouton, confirmer, Etiquette } from '@plbls/ui-svelte'
  import { notify } from '$socle/lib/ui'
  import { requestAt } from '../../lib/api'
  import { avecPreuve } from '../../lib/preuve.svelte'
  import { etatDe } from '../../lib/services'
  import type { Serveur } from './serveur'

  let { serveur, nom, relire }: { serveur: Serveur; nom: string; relire: () => Promise<void> } = $props()
  const uid = $props.id()
  const SECOURS = 'Tous tes sites passent par lui, Tanière aussi. S’il ne repart pas, répare-le depuis Coolify ou en SSH.'
  const appel = <T,>(methode: string, suite = '', corps?: unknown) => avecPreuve(() => requestAt<T>('', methode, `/api/serveurs/${encodeURIComponent(serveur.uuid)}/proxy${suite}`, corps))
  const etat = $derived(etatDe(serveur.proxy.status ?? ''))
  let lu = $state.raw<{ configuration: string; seen: string } | null>(null)
  let texte = $state('')
  let occupe = $state('')
  let aRedemarrer = $state(false)

  async function agir(cle: string, f: () => Promise<unknown>) {
    occupe = cle
    try { await f() } catch (e) { notify.error(e, 'L’action n’a pas abouti. Réessaie.') } finally { occupe = '' }
  }
  const ouvrir = () => agir('ouvrir', async () => { lu = await appel<{ configuration: string; seen: string }>('GET'); texte = lu.configuration })
  async function enregistrer() {
    if (!(await confirmer({ titre: 'Enregistrer la configuration du proxy ?', message: `Elle s’appliquera au prochain redémarrage du proxy. ${SECOURS}`, action: 'Enregistrer', destructif: true }))) return
    await agir('enregistrer', async () => { await appel('PUT', '', { configuration: texte, seen: lu!.seen }); lu = null; aRedemarrer = true; notify.ok('Configuration enregistrée.') })
  }
  async function redemarrer() {
    if (!(await confirmer({ titre: 'Redémarrer le proxy ?', message: `Tous les sites sont coupés quelques instants. ${SECOURS}`, action: 'Redémarrer', destructif: true }))) return
    await agir('redemarrer', async () => { await appel('POST', '/redemarrer'); aRedemarrer = false; notify.ok('Redémarrage demandé.'); await relire() })
  }
</script>

<section class="ad-col" aria-labelledby="{uid}-h">
  <div class="ad-rang">
    <div class="ad-rang titre"><h2 class="ad-h" id="{uid}-h">Proxy {nom}</h2><Etiquette ton={etat.ton}>{etat.nom}</Etiquette></div>
    <div class="ad-rang">
    {#if !lu}<Bouton variante="contour" occupe={occupe === 'ouvrir'} disabled={!!occupe} onclick={ouvrir}>Voir la configuration</Bouton>{/if}
    <Bouton variante="contour" danger occupe={occupe === 'redemarrer'} disabled={!!occupe} onclick={redemarrer}>Redémarrer</Bouton>
    </div>
  </div>
  {#if aRedemarrer}<Alerte ton="attention">La nouvelle configuration s’appliquera au redémarrage du proxy.</Alerte>{/if}
  {#if lu}
    {#if !lu.configuration}<Alerte>Coolify n’a pas encore gardé cette configuration : ouvre la page du proxy dans Coolify une fois, puis reviens.</Alerte>
    {:else}
      <textarea class="plbls-input plbls-textarea compose" rows="16" aria-label="Configuration du proxy" bind:value={texte} autocapitalize="off" spellcheck="false"></textarea>
    {/if}
    <div class="ad-rang">
      <Bouton occupe={occupe === 'enregistrer'} disabled={!!occupe || texte === lu.configuration || !lu.configuration} onclick={enregistrer}>Enregistrer</Bouton>
      <Bouton variante="discret" onclick={() => (lu = null)}>Fermer</Bouton>
    </div>
  {/if}
</section>

<style>
  .titre { flex: 1 1 auto; }
  .compose { font: 13px/1.55 var(--f-mono); white-space: pre; overflow: auto; }
</style>

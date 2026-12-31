<script lang="ts">
  import { Alerte, Attente, Bouton, confirmer, Etiquette, EtatVide, Interrupteur, Segments } from '@plbls/ui-svelte'
  import { onDestroy, tick, untrack } from 'svelte'
  import { Lecture } from '$socle/lib/lecture.svelte'
  import { messageOf, notify } from '$socle/lib/ui'
  import Volumes from '../components/Volumes.svelte'
  import Composes from '../sections/composes/Composes.svelte'
  import Variables from './Variables.svelte'
  import LogoService from '../components/LogoService.svelte'
  import { requestAt } from '../lib/api'
  import { avecPreuve } from '../lib/preuve.svelte'
  import { hrefs, router } from '../lib/route.svelte'
  import { etatDe } from '../lib/services'

  interface Fiche { name: string; status: string; own: boolean; containers: { name: string; status: string }[] }
  interface Sortie { state: 'running' | 'success' | 'failed' | 'skipped'; output: string }
  type Geste = 'start' | 'stop' | 'restart'

  let { genre, uuid, vue = '', onchange }: { genre: string; uuid: string; vue?: string; onchange?: () => unknown } = $props()
  const suiteRequete = $derived(router.adresse.includes('?') ? `?${router.adresse.split('?')[1]}` : '')
  const racine = $derived(`/api/services/${encodeURIComponent(genre)}/${encodeURIComponent(uuid)}`)
  const appel = <T,>(methode: string, chemin = '', corps?: unknown) => requestAt<T>('', methode, `${racine}${chemin}`, corps)
  const DEMANDE: Record<Geste, string> = { start: 'Démarrage demandé.', restart: 'Redémarrage demandé.', stop: 'Arrêt demandé.' }
  const BILAN = { success: 'Commande terminée', failed: 'La commande a échoué', skipped: 'La commande n’a pas été lancée' }

  let choisi = $state('')
  let suivi = $state(false)
  let occupe = $state('')
  let commande = $state('')
  let sortie = $state.raw<Sortie | null>(null)
  let cadre = $state<HTMLElement>()
  let detruit = false

  const fiche = new Lecture(() => appel<Fiche>('GET'), 'Coolify ne répond pas pour le moment.')
  const conteneurs = $derived(fiche.data?.containers ?? [])
  const conteneur = $derived(conteneurs.find((c) => c.name === choisi) ?? conteneurs[0])
  const nomConteneur = $derived(conteneur?.name ?? '')
  const vu = $derived(etatDe(fiche.data?.status ?? ''))
  const arrete = $derived(etatDe(conteneur?.status ?? fiche.data?.status ?? '').arrete)
  const journal = new Lecture(() => appel<{ logs: string; lines: number }>('GET', `/journal?container=${encodeURIComponent(nomConteneur)}`), 'Le journal n’a pas pu être lu.')

  const lireJournal = async () => {
    const enBas = !cadre || cadre.scrollHeight - cadre.scrollTop - cadre.clientHeight < 40
    await journal.lire()
    await tick()
    if (enBas && cadre) cadre.scrollTop = cadre.scrollHeight
  }
  void fiche.lire()
  $effect(() => {
    const t = setInterval(() => void fiche.lire(), 5000)
    return () => clearInterval(t)
  })
  const cle = $derived(fiche.data && !arrete ? `${nomConteneur}/` : '')
  $effect(() => {
    if (!cle) return
    untrack(() => { journal.data = null; void lireJournal() })
  })
  $effect(() => {
    if (!suivi || !cle) return
    const t = setInterval(() => void lireJournal(), 3000)
    return () => clearInterval(t)
  })
  onDestroy(() => { detruit = true })

  async function agir(action: Geste, seul = '') {
    const cible = seul ? `le conteneur ${seul}` : fiche.data!.name
    if (action === 'stop' && !(await confirmer({ titre: `Arrêter ${cible} ?`, message: 'Ce qui en dépend ne marchera plus, et son journal actuel sera perdu. Si Tanière en a besoin pour s’ouvrir (connexion, base de données), il faudra le redémarrer depuis Coolify.', action: 'Arrêter', destructif: true }))) return
    if (action === 'restart' && !(await confirmer({ titre: `Redémarrer ${cible} ?`, message: 'Il sera coupé quelques instants.', action: 'Redémarrer' }))) return
    occupe = action + seul
    try { await appel('POST', '/action', { action, container: seul }); notify.ok(DEMANDE[action]); await fiche.lire(); void onchange?.() }
    catch (e) { notify.error(e, 'L’action n’a pas abouti. Réessaie.') } finally { occupe = '' }
  }

  async function lancer(e: SubmitEvent) {
    e.preventDefault()
    occupe = 'commande'
    sortie = null
    try {
      const { id } = await avecPreuve(() => appel<{ id: string }>('POST', '/commande', { container: nomConteneur, command: commande }))
      let lue: Sortie
      do {
        await new Promise((r) => setTimeout(r, 1000))
        if (detruit) return
        lue = await appel<Sortie>('GET', `/commande/${id}`)
      } while (lue.state === 'running')
      sortie = lue
    } catch (err) { sortie = { state: 'failed', output: messageOf(err, 'La commande n’a pas pu être lancée.') } } finally { occupe = '' }
  }
</script>

{#snippet boutons(arretee: boolean, seul: string)}
  {#if arretee}<Bouton compact={!!seul} icone="lecture" occupe={occupe === `start${seul}`} disabled={!!occupe} onclick={() => agir('start', seul)}>Démarrer {seul}</Bouton>
  {:else}
    <Bouton compact={!!seul} variante="contour" occupe={occupe === `restart${seul}`} disabled={!!occupe} onclick={() => agir('restart', seul)}>Redémarrer {seul}</Bouton>
    <Bouton compact={!!seul} variante="contour" danger occupe={occupe === `stop${seul}`} disabled={!!occupe} onclick={() => agir('stop', seul)}>Arrêter {seul}</Bouton>
  {/if}
{/snippet}

<div class="ad-pile">
  {#if !fiche.data}<Attente titre="Ce service n’est pas disponible" texte="Lecture du service…" erreur={fiche.erreur} reessayer={fiche.lire} />
  {:else}
    <div class="ad-rang">
      <LogoService nom={fiche.data.name} size={36} />
      <div class="ad-grow ad-rang"><h2 class="ad-h">{fiche.data.name}</h2><Etiquette ton={vu.ton}>{vu.nom}</Etiquette></div>
      {#if !fiche.data.own}<div class="ad-rang">{@render boutons(vu.arrete, '')}</div>{/if}
    </div>
    {#if fiche.data.own}<Alerte>Tanière se redémarre depuis la page <a href={hrefs.page('services', 'deploiement')}>Déploiement</a>.</Alerte>{/if}
    <Segments class="vues" mode="liens" label="Voir de {fiche.data.name}" valeur={vue} options={[{ valeur: '', label: 'Journal et commandes' }, { valeur: 'variables', label: 'Variables' }, { valeur: 'compose', label: 'Compose' }].map((o) => ({ ...o, href: hrefs.service(genre, uuid, o.valeur) + suiteRequete }))} />
    {#if vue === 'variables'}<Variables seul={fiche.data.name} />
    {:else if vue === 'compose'}<Composes seul={fiche.data.name} />
    {:else}
    {#if conteneurs.length > 1}
      <div class="ad-rang"><Segments label="Conteneur" valeur={nomConteneur} options={conteneurs.map((c) => ({ valeur: c.name, label: c.name }))} onchange={(v: string) => { choisi = v; sortie = null }} /><Etiquette ton={etatDe(conteneur.status).ton}>{etatDe(conteneur.status).nom}</Etiquette>{#if !fiche.data.own}{@render boutons(arrete, nomConteneur)}{/if}</div>
    {/if}

    <section class="ad-col" aria-labelledby="sv-journal">
      <div class="ad-rang">
        <h2 class="ad-h ad-grow" id="sv-journal">Journal</h2>
        {#if !arrete}<Interrupteur bind:checked={suivi}>Suivre</Interrupteur><Bouton variante="contour" compact onclick={lireJournal}>Actualiser</Bouton>{/if}
      </div>
      {#if arrete}<EtatVide icone="list">Arrêté : pas de journal à lire.</EtatVide>
      {:else if !journal.data}<Attente erreur={journal.erreur} reessayer={lireJournal} />
      {:else if journal.data.logs.trim()}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <pre class="texte" bind:this={cadre} tabindex="0" role="region" aria-label="Journal de {nomConteneur || fiche.data.name}">{journal.data.logs}</pre>
        <p class="v-note">Les {journal.data.lines} dernières lignes au plus. {#if journal.erreur}{journal.erreur}{/if}</p>
      {:else}<EtatVide icone="list">Rien d’écrit pour le moment.</EtatVide>{/if}
    </section>

    {#if !arrete}
      <section class="ad-col" aria-labelledby="sv-commande">
        <h2 class="ad-h" id="sv-commande">Commande dans le conteneur</h2>
        <form class="ad-rang" onsubmit={lancer}>
          <input class="plbls-input ad-grow commande" aria-labelledby="sv-commande" bind:value={commande} required autocomplete="off" autocapitalize="off" spellcheck="false" placeholder="ls -la" />
          <Bouton type="submit" occupe={occupe === 'commande'} disabled={!!occupe || !commande.trim()}>Lancer</Bouton>
        </form>
        <p class="v-note">Coolify garde la commande le temps qu’elle tourne : n’y écris pas de mot de passe. Pour une session qui dure, ouvre le <a href={hrefs.page('terminal')}>terminal</a>.</p>
        <div role="status">
          {#if sortie && sortie.state !== 'running'}
            <Alerte ton={sortie.state === 'success' ? 'ok' : 'danger'} titre={BILAN[sortie.state]}>{#if !sortie.output}Rien n’a été affiché.{/if}</Alerte>
          {/if}
        </div>
        {#if sortie?.output}
          <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
          <pre class="texte" tabindex="0" role="region" aria-label="Résultat de la commande">{sortie.output}</pre>
        {/if}
      </section>
    {/if}
    <Volumes chemin={racine} />
    {/if}
  {/if}
</div>

<style>
  .texte { max-height: 60dvh; margin: 0; padding: 14px; overflow: auto; border-radius: var(--r-l); background: #16130f; color: #f7f3ee; font: 13px/1.55 var(--f-mono); white-space: pre-wrap; overflow-wrap: anywhere; }
  .texte:focus-visible { outline: none; box-shadow: var(--anneau); }
  .ad-pile > :global(.vues) { align-self: flex-start; }
  .commande { min-width: 0; font-family: var(--f-mono); }
</style>

<script lang="ts">
  import { Alerte, Bouton, BoutonIcone, confirmer, EtatVide, Etiquette, Icon, Squelette, Attente, menuFrom } from '@plbls/ui-svelte'
  import { completerEntete } from '$socle/lib/entete.svelte'
  import { fermableParRetour } from '$socle/lib/retour'
  import { onMount } from 'svelte'
  import VigieFormulaire from './VigieFormulaire.svelte'
  import { router } from '../../lib/route.svelte'
  import { messageOf } from '$socle/lib/ui'
  import { lireSaisie } from '$socle/lib/saisies.svelte'
  import { ETATS, vigieApi, type Surveillance } from './api'

  let liste = $state.raw<Surveillance[] | null>(null)
  let edition = $state.raw<Surveillance | 'nouvelle' | null>(null)
  const enEdition = $derived(!!edition)
  $effect(() => { if (enEdition) return fermableParRetour(() => (edition = null)) })
  let occupee = $state<number | null>(null)
  let erreurListe = $state('')
  let erreurAction = $state('')
  const groupes = $derived([...new Set((liste ?? []).map((m) => m.group))])
  const TUILES = localStorage.getItem('variante') === 'b'
  const mot = $derived(router.parametre('q').trim().toLowerCase())
  const vues = $derived((liste ?? []).filter((m) => `${m.name} ${m.target} ${m.group}`.toLowerCase().includes(mot)))
  const blocs = $derived([
    { cle: 'panne', titre: 'En panne', lignes: vues.filter((m) => m.state === 'down') },
    ...groupes.map((g) => ({ cle: `g:${g}`, titre: g, lignes: vues.filter((m) => m.group === g && m.state !== 'down') })),
  ].filter((b) => b.lignes.length))

  async function charger() {
    try {
      liste = await vigieApi.lister()
      erreurListe = ''
    } catch (e) {
      erreurListe = messageOf(e, 'Impossible de lire les surveillances pour le moment.')
    }
  }

  const visee = $derived(Number(router.parametre('surveillance')))
  const montrer = (el: HTMLElement) => el.scrollIntoView?.({ block: 'center' })

  onMount(() => {
    void charger()
    const t = setInterval(() => { if (liste && !document.hidden) void charger() }, 10_000)
    return () => clearInterval(t)
  })

  async function agir(m: Surveillance, action: () => Promise<unknown>) {
    occupee = m.id
    erreurAction = ''
    try {
      await action()
      await charger()
    } catch (e) {
      erreurAction = messageOf(e, 'Action impossible')
    } finally {
      occupee = null
    }
  }

  async function supprimer(m: Surveillance) {
    if (await confirmer({ titre: `Supprimer « ${m.name} » ?`, message: 'Son historique et ses incidents seront effacés aussi.', action: 'Supprimer', destructif: true })) {
      await agir(m, () => vigieApi.supprimer(m.id))
    }
  }

  function enregistree() {
    edition = null
    void charger()
  }

  const depuis = (date: string) => {
    const s = Math.max(0, Math.floor((Date.now() - Date.parse(date)) / 1000))
    return s < 60 ? `${s} s` : s < 3600 ? `${Math.floor(s / 60)} min` : s < 86400 ? `${Math.floor(s / 3600)} h` : `${Math.floor(s / 86400)} j`
  }
  const phrase = (erreur: string) =>
    /^(connexion|requête) impossible/.test(erreur) ? (/refused|refusée/i.test(erreur) ? 'La machine refuse la connexion.' : 'Impossible de joindre la machine.')
      : erreur.replace(/^réponse HTTP (\d+)$/, 'Elle répond par une erreur (code $1).')

  const basculer = (m: Surveillance) => void agir(m, () => vigieApi.modifier(m.id, { ...m, active: !m.active }))
  const menu = (e: MouseEvent, m: Surveillance) => menuFrom(e.currentTarget as Element, [
    { label: 'Modifier', run: () => (edition = m) },
    { label: m.active ? 'Mettre en pause' : 'Reprendre', run: () => basculer(m) },
    { label: 'Supprimer', run: () => void supprimer(m), danger: true, sep: true },
  ])
  const commencee = $derived(!edition && lireSaisie('surveillance:nouvelle') !== null)

  completerEntete(() => ({ action, recherche: { label: 'Rechercher une surveillance', placeholder: 'Nom ou adresse', valeur: router.parametre('q'), oninput: (v: string) => router.regler({ q: v }) } }))
</script>

{#snippet action()}<Bouton icone="plus" onclick={() => (edition = 'nouvelle')}>Ajouter un site</Bouton>{/snippet}

{#if erreurAction}<Alerte ton="danger">{erreurAction}</Alerte>{/if}
{#if liste && erreurListe}<Alerte ton="attention">Ces états datent un peu : la dernière vérification n’a pas pu être lue.</Alerte>{/if}
{#if commencee}
  <Alerte icone={false}>Tu as une surveillance commencée et pas ajoutée.{#snippet action()}<Bouton variante="lien" compact onclick={() => (edition = 'nouvelle')}>Reprendre</Bouton>{/snippet}</Alerte>
{/if}
{#if !liste}
  <Attente erreur={erreurListe} reessayer={charger}><Squelette forme="bloc" nombre={3} hauteur="72px" label="Chargement des surveillances" /></Attente>
{:else if !liste.length}
  <EtatVide icone="cible" titre="Aucune surveillance" texte="Ajoute un site ou un port : il sera vérifié aussitôt." />
{:else if liste.some((m) => m.state === 'up') && liste.every((m) => m.state === 'up' || m.state === 'paused')}
  <Alerte ton="ok">Tout répond.</Alerte>
{/if}
{#if liste?.length && !vues.length}<p class="v-note">Aucune surveillance ne correspond.</p>{/if}
{#each blocs as b (b.cle)}
  <section>
    {#if b.titre}<h3>{b.titre}</h3>{/if}
    <ul class={{ 'ad-carte': !TUILES, tuiles: TUILES }}>
      {#each b.lignes as m (m.id)}
        <li class={{ visee: m.id === visee, panne: m.state === 'down' }} {@attach m.id === visee && montrer}>
          <p class="nom"><span class="etat {m.state}"><Icon name={ETATS[m.state].icone} size={18} /><span class="v-sr">{ETATS[m.state].label}</span></span><b>{m.name}</b>{#if !m.public}<Etiquette icone="cadenas">Privée</Etiquette>{/if}</p>
          <p class="cible v-mono">{m.target}</p>
          <p class="quand">{#if m.state === 'down'}<b>En panne{m.since ? ` depuis ${depuis(m.since)}` : ''}</b>{:else if m.state === 'paused'}En pause{:else if !m.checked_at}Jamais vérifiée{:else}{m.latency_ms !== null ? `${m.latency_ms} ms` : 'Vérifiée'}, il y a {depuis(m.checked_at)}{/if}</p>
          <BoutonIcone icone="points" label="Actions sur {m.name}" titre="Actions" aria-haspopup="menu" disabled={occupee === m.id} onclick={(e: MouseEvent) => menu(e, m)} />
          {#if m.error}
            <div class="erreur">{phrase(m.error)}{#if phrase(m.error) !== m.error}<details><summary>Détails</summary><p class="v-mono">{m.error}</p></details>{/if}</div>
          {/if}
        </li>
      {/each}
    </ul>
  </section>
{/each}

{#if edition}
  <VigieFormulaire surveillance={edition === 'nouvelle' ? null : edition} groupes={groupes.filter(Boolean)} onfermer={() => (edition = null)} onenregistre={enregistree} />
{/if}

<style>
  h3 { margin: 0; font-family: var(--f-titre); font-size: 20px; font-weight: 700; letter-spacing: -0.02em; }
  h3 { margin-bottom: 12px; font-size: 17px; }
  ul { margin: 0; padding: 0; list-style: none; }
  p { margin: 0; }
  li { display: grid; align-items: center; gap: 2px 16px; padding: 7px 10px 7px 18px; font-size: 14.5px; }
  .ad-carte li { grid-template-columns: minmax(0, 1fr) minmax(0, 1.3fr) 190px 40px; }
  .ad-carte li + li { border-top: 1px solid var(--trait); }
  li.visee { background: var(--attention-fond); }
  .nom { display: flex; align-items: center; gap: 10px; min-width: 0; font-size: 15px; }
  .nom b, .cible { overflow-wrap: anywhere; }
  .cible { color: var(--encre-2); font-size: 13.5px; }
  .quand { color: var(--gris); font-size: 14px; font-variant-numeric: tabular-nums; }
  .panne .quand, .erreur { color: var(--danger); }
  .erreur { grid-column: 1 / -1; padding: 0 0 6px 28px; font-size: 14px; overflow-wrap: anywhere; }
  .etat { display: inline-flex; flex: none; color: var(--gris); }
  .etat.up { color: var(--ok); }
  .etat.down { color: var(--danger); }
  summary { display: list-item; width: fit-content; min-height: max(24px, var(--cible)); align-content: center; color: var(--gris); cursor: pointer; }
  .tuiles { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 250px), 1fr)); gap: 12px; }
  .tuiles li { grid-template-columns: minmax(0, 1fr) 40px; padding: 10px 8px 14px 16px; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); }
  .tuiles li.panne { background: var(--danger-fond); }
  .tuiles .nom { grid-area: 1 / 1; }
  .tuiles li > :global(.v-ib) { grid-area: 1 / 2; }
  .tuiles .cible, .tuiles .quand { grid-column: 1 / -1; }
  .tuiles .erreur { padding: 0; }
  @media (max-width: 720px) {
    .ad-carte li { grid-template-columns: minmax(0, 1fr) 44px; padding-block: 10px; }
    .ad-carte li > :global(.v-ib) { grid-area: 1 / 2 / 3; }
    .ad-carte .cible, .ad-carte .quand { grid-column: 1; padding-left: 28px; }
  }
</style>

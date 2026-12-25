<script lang="ts">
  import { Alerte, Bouton, BoutonIcone, confirmer, EtatVide, Etiquette, Icon, Squelette, Attente } from '@plbls/ui-svelte'
  import { completerEntete } from '../../lib/entete.svelte'
  import { fermableParRetour } from '../../lib/retour'
  import { onMount } from 'svelte'
  import VigieFormulaire from './VigieFormulaire.svelte'
  import { router } from '../../lib/route.svelte'
  import { messageOf } from '../../lib/ui'
  import { ETATS, vigieApi, type Surveillance } from './api'

  let liste = $state.raw<Surveillance[] | null>(null)
  let edition = $state.raw<Surveillance | 'nouvelle' | null>(null)
  const enEdition = $derived(!!edition)
  $effect(() => { if (enEdition) return fermableParRetour(() => (edition = null)) })
  let occupee = $state<number | null>(null)
  let erreurListe = $state('')
  let erreurAction = $state('')
  const groupes = $derived([...new Set((liste ?? []).map((m) => m.group))])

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
    return s < 60 ? `${s} s` : s < 3600 ? `${Math.floor(s / 60)} min` : `${Math.floor(s / 3600)} h`
  }

  completerEntete(() => ({ action }))
</script>

{#snippet action()}<Bouton icone="plus" onclick={() => (edition = 'nouvelle')}>Ajouter un site</Bouton>{/snippet}

{#if erreurAction}<Alerte ton="danger">{erreurAction}</Alerte>{/if}
{#if liste && erreurListe}<Alerte ton="attention">Ces états datent un peu : la dernière vérification n’a pas pu être lue.</Alerte>{/if}
{#if !liste}
  <Attente erreur={erreurListe} reessayer={charger}><Squelette forme="bloc" nombre={3} hauteur="72px" label="Chargement des surveillances" /></Attente>
{:else if !liste.length}
  <EtatVide icone="cible" titre="Aucune surveillance" texte="Ajoute un site ou un port : il sera vérifié aussitôt." />
{/if}
{#each groupes as groupe (groupe)}
  <section>
    {#if groupe}<h3>{groupe}</h3>{/if}
    <ul class="v-card">
      {#each (liste ?? []).filter((m) => m.group === groupe) as m (m.id)}
        <li class:visee={m.id === visee} {@attach m.id === visee && montrer}>
          <div class="infos">
            <p class="nom"><b>{m.name}</b><span class="etat {m.state}"><Icon name={ETATS[m.state].icone} size={16} />{ETATS[m.state].label}</span>{#if !m.public}<Etiquette icone="cadenas">Privée</Etiquette>{/if}</p>
            <p class="cible v-mono">{m.target}</p>
            {#if m.error}<p class="erreur">{m.error}</p>{/if}
            <p class="v-note">{#if m.checked_at}Vérifiée il y a {depuis(m.checked_at)}{#if m.latency_ms !== null}{' '}en {m.latency_ms} ms{/if}{:else}Jamais vérifiée{/if}</p>
          </div>
          <div class="actions">
            <BoutonIcone icone={m.active ? 'pause' : 'lecture'} label="{m.active ? 'Mettre en pause' : 'Reprendre'} {m.name}" titre={m.active ? 'Mettre en pause' : 'Reprendre'} disabled={occupee === m.id} onclick={() => agir(m, () => vigieApi.modifier(m.id, { ...m, active: !m.active }))} />
            <BoutonIcone icone="crayon" label="Modifier {m.name}" titre="Modifier" onclick={() => (edition = m)} />
            <BoutonIcone icone="corbeille" label="Supprimer {m.name}" titre="Supprimer" disabled={occupee === m.id} onclick={() => supprimer(m)} />
          </div>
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
  ul { margin: 0; padding: 0 20px; list-style: none; }
  li { display: flex; align-items: center; gap: 12px; padding: 14px 0; }
  li.visee { margin-inline: -12px; padding-inline: 12px; border-radius: var(--r); background: var(--attention-fond); }
  li + li { border-top: 1px solid var(--trait); }
  .infos { flex: 1; min-width: 0; }
  p { margin: 0; }
  .nom { display: flex; flex-wrap: wrap; align-items: center; gap: 2px 12px; }
  .nom b, .cible { overflow-wrap: anywhere; }
  .cible { margin-top: 2px; color: var(--encre-2); }
  .erreur { color: var(--danger); font-size: 14px; overflow-wrap: anywhere; }
  .etat { display: inline-flex; align-items: center; gap: 6px; font-size: 14px; font-weight: 600; white-space: nowrap; }
  .etat.up { color: var(--ok); }
  .etat.down { color: var(--danger); }
  .etat.pending, .etat.paused { color: var(--gris); }
  .actions { display: flex; flex: none; }
  @media (max-width: 520px) { li { flex-direction: column; align-items: stretch; gap: 4px; } .actions { align-self: flex-end; } }
</style>

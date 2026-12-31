<script lang="ts">
  import { Attente, EtatVide, Etiquette, Icon, Segments } from '@plbls/ui-svelte'
  import { completerEntete } from '$socle/lib/entete.svelte'
  import Avatar from '../components/Avatar.svelte'
  import { charger, enc, nomPersonne, type CompteResume, type PageComptes } from '../lib/acces.svelte'
  import { aTraiter } from '../lib/atraiter.svelte'
  import { hrefs, router } from '../lib/route.svelte'
  import FichePersonne from './FichePersonne.svelte'

  let { sub }: { sub: string } = $props()
  const recherche = $derived(router.parametre('q'))
  const etat = $derived(router.parametre('etat'))
  const page = charger<PageComptes>(() => `/accounts?limit=200${recherche ? `&q=${enc(recherche)}` : ''}`)
  const GARDE: Record<string, (c: CompteResume) => boolean> = { dehors: (c) => c.can_enter === false, suspendus: (c) => c.suspended }
  const tous = $derived(page.data?.accounts ?? [])
  const liste = $derived(tous.filter(GARDE[etat] ?? (() => true)))
  const demandent = $derived(new Set(aTraiter.attentes.access.map((d) => d.sub)))
  const choisi = $derived(sub || liste[0]?.sub || '')
  const lien = (s?: string) => hrefs.personne(s, { q: recherche, etat })

  completerEntete(() => ({ recherche: { label: 'Rechercher une personne', placeholder: 'Nom ou e-mail', valeur: recherche, delai: 250, onrecherche: (v: string) => router.regler({ q: v.trim() }) } }))
</script>

<div class="ad-page">
  <div class="cote" class:detail={!!sub}>
    <div class="ad-col liste">
      <Segments label="Filtrer les personnes" valeur={etat} onchange={(v: string) => router.regler({ etat: v })} options={[{ valeur: '', label: 'Tous', compte: tous.length }, { valeur: 'dehors', label: 'Pas d’accès', compte: tous.filter(GARDE.dehors).length }, { valeur: 'suspendus', label: 'Suspendus', compte: tous.filter(GARDE.suspendus).length }]} />
      {#if !page.data}<Attente erreur={page.error} reessayer={page.reload} />
      {:else if liste.length}
        <nav class="ad-carte" aria-label="Comptes">
          {#each liste as c (c.sub)}
            <a class="ad-l b" class:sel={c.sub === choisi} aria-current={c.sub === choisi ? 'page' : undefined} href={lien(c.sub)}>
              <Avatar nom={nomPersonne(c)} cle={c.sub} />
              <span class="t"><b>{nomPersonne(c)}</b><small>{c.roles ? c.roles.join(', ') || 'Aucun rôle' : c.email}</small></span>
              {#if c.suspended}<Etiquette ton="danger">Suspendu</Etiquette>
              {:else if !c.in_keycloak}<Etiquette>Supprimé</Etiquette>
              {:else if demandent.has(c.sub)}<Etiquette ton="rose">Demande</Etiquette>
              {:else if c.can_enter === false}<Etiquette ton="attention">Pas d’accès</Etiquette>{/if}
            </a>
          {/each}
        </nav>
        {#if page.data.total > tous.length}<p class="v-note">{tous.length} sur {page.data.total} : écris un nom pour trouver les autres.</p>{/if}
      {:else}<EtatVide icone="gens">{recherche || etat ? 'Personne ne correspond.' : 'Personne pour l’instant : chacun apparaît à sa première connexion.'}</EtatVide>{/if}
    </div>
    <div class="ad-col fiche">
      <a class="plbls-button plbls-button--compact plbls-button--discret retour" href={lien()}><Icon name="gauche" size={16} />Comptes</a>
      {#if choisi}{#key choisi}<FichePersonne sub={choisi} onchange={page.reload} />{/key}{/if}
    </div>
  </div>
</div>

<style>
  .cote { display: grid; grid-template-columns: 330px minmax(0, 1fr); gap: 24px; align-items: start; }
  .liste { position: sticky; top: 22px; max-height: calc(100dvh - 150px); }
  .liste > :global(.v-seg) { flex: none; align-self: flex-start; }
  .liste nav { overflow-y: auto; scrollbar-width: thin; }
  .liste .ad-l { flex-wrap: nowrap; padding-inline: 14px; }
  .liste .ad-l > .t { flex-basis: 0; }
  .retour { display: none; align-self: flex-start; }
  @container adm (max-width: 752px) {
    .cote { grid-template-columns: minmax(0, 1fr); }
    .liste { position: static; max-height: none; }
    .liste .ad-l.sel { background: none; }
    .cote.detail .liste, .cote:not(.detail) .fiche { display: none; }
    .retour { display: inline-flex; }
  }
</style>

<script lang="ts">
  import { Attente, EtatVide, Etiquette, Icon, Segments } from '@plbls/ui-svelte'
  import { completerEntete } from '$plbls/lib/entete.svelte'
  import Avatar from '../components/Avatar.svelte'
  import { charger, enc, nomPersonne, venue, type CompteResume, type PageComptes } from '../lib/acces.svelte'
  import { hrefs, router, type Lieu } from '../lib/route.svelte'
  import FichePersonne from './FichePersonne.svelte'

  let { ici }: { ici: Lieu } = $props()
  const recherche = $derived(router.parametre('q'))
  const etat = $derived(router.parametre('etat'))
  const page = charger<PageComptes>(() => (ici.onglet ? null : `/accounts?limit=200${recherche ? `&q=${enc(recherche)}` : ''}`))
  const GARDE: Record<string, (c: CompteResume) => boolean> = { dehors: (c) => c.can_enter === false, suspendus: (c) => c.suspended }
  const tous = $derived(page.data?.accounts ?? [])
  const liste = $derived(tous.filter(GARDE[etat] ?? (() => true)))

  completerEntete(() => (ici.onglet ? {} : { recherche: { label: 'Rechercher une personne', placeholder: 'Nom ou e-mail', valeur: recherche, delai: 250, onrecherche: (v: string) => router.regler({ q: v.trim() }) } }))
</script>

{#if ici.onglet}
  {#key ici.onglet}<FichePersonne sub={ici.onglet} />{/key}
{:else}
  <div class="ad-page">
    <Segments label="Filtrer les personnes" valeur={etat} onchange={(v: string) => router.regler({ etat: v })} options={[{ valeur: '', label: 'Toutes', compte: tous.length }, { valeur: 'dehors', label: 'Pas d’accès', compte: tous.filter(GARDE.dehors).length }, { valeur: 'suspendus', label: 'Suspendues', compte: tous.filter(GARDE.suspendus).length }]} />
    {#if !page.data}<Attente erreur={page.error} reessayer={page.reload} />
    {:else if liste.length}
      <ul class="ad-carte">
        {#each liste as c (c.sub)}
          <li>
            <a class="ad-l b" href={hrefs.personne(c.sub)}>
              <Avatar nom={nomPersonne(c)} cle={c.sub} />
              <span class="t"><b>{nomPersonne(c)}</b>{#if c.email && c.email !== nomPersonne(c)}<small>{c.email}</small>{/if}</span>
              <small class="ad-vu">{venue(c.last_seen_at)}</small>
              {#if c.suspended}<Etiquette ton="danger">Suspendue</Etiquette>
              {:else if !c.in_keycloak}<Etiquette>Compte supprimé</Etiquette>
              {:else if c.can_enter === false}<Etiquette ton="attention">Pas d’accès</Etiquette>{/if}
              <Icon name="droite" size={16} />
            </a>
          </li>
        {/each}
      </ul>
      {#if page.data.total > tous.length}<p class="v-note">{tous.length} sur {page.data.total} : écris un nom pour trouver les autres.</p>{/if}
    {:else}<EtatVide icone="gens">{recherche || etat ? 'Personne ne correspond.' : 'Personne pour l’instant : chacun apparaît à sa première connexion.'}</EtatVide>{/if}
  </div>
{/if}

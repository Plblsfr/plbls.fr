<script lang="ts">
  import { Etiquette, pluriel, Attente } from '@plbls/ui-svelte'
  import { completerEntete } from '../../lib/entete.svelte'
  import { charger, enc, initiales, nomPersonne, quand, teinte, type Catalogue, type CompteResume, type PageComptes } from '../../lib/acces.svelte'
  import { router } from '../../lib/route.svelte'
  import FicheCompte from './FicheCompte.svelte'

  let { catalogue }: { catalogue: Catalogue } = $props()
  const recherche = $derived(router.parametre('q'))
  const choisi = $derived(router.parametre('compte'))
  let q = $state(router.parametre('q'))
  $effect(() => {
    const t = q.trim()
    const h = setTimeout(() => router.regler({ q: t }), 250)
    return () => clearTimeout(h)
  })
  const autresNoms = (c: CompteResume) => [c.pseudo, c.email].filter((x) => x && x !== nomPersonne(c)).join(' · ')
  const page = charger<PageComptes>(() => `/accounts?limit=100${recherche ? `&q=${enc(recherche)}` : ''}`)
  const resume = (c: CompteResume) =>
    [c.roles_count ? pluriel(c.roles_count, 'rôle') : '', c.groups_count ? pluriel(c.groups_count, 'groupe') : '', c.denies_count ? `${c.denies_count} refus` : ''].filter(Boolean).join(' · ') || (c.last_seen_at ? `vu ${quand(c.last_seen_at)}` : 'jamais venu')

  completerEntete(() => ({ recherche: { label: 'Rechercher un utilisateur', placeholder: 'Nom, pseudo ou e-mail', valeur: q, oninput: (v) => (q = v) } }))
</script>

<div class="perm-cols acc-cols" class:acc-ouvert={!!choisi}>
  <section class="acc-annuaire" aria-label="Utilisateurs">
    {#if page.data === null}
      <Attente erreur={page.error} reessayer={page.reload} />
    {:else}
      {#if page.data.from_keycloak}<p class="v-note">{pluriel(page.data.from_keycloak, 'personne ajoutée', 'personnes ajoutées')} à la liste depuis les comptes plbls.fr.</p>{/if}
      <div class="perm-lignes">
        {#each page.data.accounts as c (c.sub)}
          <button type="button" class="acc-compte" aria-current={choisi === c.sub} onclick={() => router.ouvrirFiche('compte', c.sub)}>
            <span class="acc-av acc-av--{teinte(c.sub)}" aria-hidden="true">{initiales(c)}</span>
            <span class="acc-compte-t">
              <b class="v-ell">{nomPersonne(c)}</b>
              {#if autresNoms(c)}<span class="acc-compte-r v-ell">{autresNoms(c)}</span>{/if}
              <span class="acc-compte-r">{resume(c)}{#if !c.in_keycloak}{' '}· <Etiquette ton="danger">compte supprimé</Etiquette>{/if}</span>
              {#if c.can_enter === false}<Etiquette ton="attention" class="acc-bloque">Ne peut pas entrer</Etiquette>{/if}
            </span>
          </button>
        {:else}
          <p class="v-note">{recherche ? 'Personne ne correspond.' : 'Personne pour l’instant : chacun apparaît à sa première connexion.'}</p>
        {/each}
      </div>
      {#if page.data.total > page.data.accounts.length}<p class="v-note">{page.data.accounts.length} sur {page.data.total} : affine la recherche.</p>{/if}
    {/if}
  </section>
  {#if choisi}
    {#key choisi}<FicheCompte sub={choisi} {catalogue} onChange={page.reload} onBack={() => router.fermerFiche('compte')} />{/key}
  {:else}
    <section class="v-card perm-carte perm-vide"><p class="v-note">Choisis une personne pour voir et régler ses droits.</p></section>
  {/if}
</div>

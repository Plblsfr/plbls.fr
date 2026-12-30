<script lang="ts">
  import { Attente, Bouton, BoutonIcone, ChampRecherche, EtatVide } from '@plbls/ui-svelte'
  import { messageOf } from '$socle/lib/ui'
  import Grille from './Grille.svelte'
  import Ligne from './Ligne.svelte'
  import { estTable, type Lieu, type Page, pg, type Table, type Valeur } from './postgres'

  let { l, t }: { l: Lieu; t: Table } = $props()
  let page = $state(0)
  let tri = $state('')
  let desc = $state(false)
  let q = $state('')
  let lue = $state.raw<Page | null>(null)
  let erreur = $state('')
  let ouverte = $state.raw<Valeur[] | 'neuve' | null>(null)
  let demande = 0
  const modifiable = $derived(estTable(t.kind) && t.key.length > 0)

  async function lire() {
    const numero = ++demande
    try {
      const p = await pg.lignes(l, { page: String(page), sort: tri, desc: String(desc), q })
      if (numero === demande) { lue = p; erreur = '' }
    } catch (e) { if (numero === demande) erreur = messageOf(e, 'Les lignes n’ont pas pu être lues.') }
  }
  void lire()
  const relire = (p = 0) => { page = p; void lire() }
  function trier(c: string) { desc = tri === c && !desc; tri = c; relire() }
</script>

<div class="ad-rang">
  <ChampRecherche class="ad-grow" label="Chercher dans toutes les colonnes" bind:valeur={q} delai={300} onrecherche={() => relire()} />
  {#if estTable(t.kind)}<Bouton icone="plus" onclick={() => (ouverte = 'neuve')}>Ajouter une ligne</Bouton>{/if}
</div>
{#if estTable(t.kind) && !t.key.length}<p class="ad-doux">Cette table n’a pas de clé primaire : ses lignes se modifient avec une requête SQL.</p>{/if}
{#if erreur || !lue}<Attente texte="Lecture des lignes…" {erreur} reessayer={lire} />
{:else if !lue.rows.length}<EtatVide icone="tableau">{q ? 'Aucune ligne ne contient ce texte.' : page ? 'Il n’y a plus de lignes.' : 'Cette table est vide.'}</EtatVide>
{:else}<Grille label="Lignes de {l.table}" colonnes={t.columns.map((c) => c.name)} lignes={lue.rows} {tri} {desc} {trier} ouvrir={modifiable ? (v) => (ouverte = v) : undefined} />{/if}
{#if lue && (page || lue.more)}
  <div class="ad-rang pg-pages">
    <BoutonIcone icone="gauche" label="Lignes précédentes" disabled={!page} onclick={() => relire(page - 1)} />
    <span>{lue.rows.length ? `Lignes ${page * lue.page_size + 1} à ${page * lue.page_size + lue.rows.length}` : `Page ${page + 1}`}</span>
    <BoutonIcone icone="droite" label="Lignes suivantes" disabled={!lue.more} onclick={() => relire(page + 1)} />
  </div>
{/if}
{#if ouverte}<Ligne {l} {t} ligne={ouverte === 'neuve' ? null : ouverte} fermer={() => (ouverte = null)} fait={() => { ouverte = null; void lire() }} />{/if}

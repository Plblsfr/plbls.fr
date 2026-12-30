<script lang="ts">
  import { Bouton, BoutonIcone, confirmer, Etiquette } from '@plbls/ui-svelte'
  import Colonnes from './Colonnes.svelte'
  import { faire } from './etat.svelte'
  import { type Colonne, colonneVide, type Definition, estTable, type Lieu, ordres, saisieDe, type Table } from './postgres'

  let { l, t, relire }: { l: Lieu; t: Table; relire: () => void } = $props()
  let ouverte = $state.raw<Colonne | 'neuve' | null>(null)

  async function envoyer(sql: string, dit: string) {
    const fait = !sql || (await faire(l.serveur, l.base, sql, dit))
    if (fait && sql) relire()
    return fait
  }
  async function supprimer(c: Colonne) {
    if (await confirmer({ titre: `Supprimer la colonne ${c.name} ?`, message: 'Ses valeurs seront perdues dans toutes les lignes.', action: 'Supprimer', destructif: true, saisie: { label: 'Écris le nom de la colonne', exiger: c.name } })) await envoyer(ordres.supprimerColonne(l, c.name), 'Colonne supprimée')
  }
</script>

{#snippet definitions(titre: string, liste: Definition[])}
  {#if liste.length}
    <h3 class="ad-h">{titre}</h3>
    <ul class="ad-carte">{#each liste as d (d.name)}<li class="ad-l"><span class="t"><b>{d.name}</b><small class="v-mono">{d.definition}</small></span></li>{/each}</ul>
  {/if}
{/snippet}

<div class="ad-rang"><h3 class="ad-h ad-grow">Colonnes</h3>{#if estTable(t.kind)}<Bouton icone="plus" onclick={() => (ouverte = 'neuve')}>Ajouter une colonne</Bouton>{/if}</div>
<ul class="ad-carte">
  {#each t.columns as c (c.name)}
    <li class="ad-l">
      <span class="t"><b>{c.name}</b><small class="v-mono">{c.type}{c.default ? `, par défaut ${c.default}` : ''}</small></span>
      {#if t.key.includes(c.name)}<Etiquette icone="cle">Clé primaire</Etiquette>{/if}
      {#if c.computed || c.automatic}<Etiquette>Automatique</Etiquette>{/if}
      {#if c.required}<Etiquette>Obligatoire</Etiquette>{/if}
      {#if estTable(t.kind)}
        <BoutonIcone icone="crayon" label="Modifier la colonne {c.name}" titre="Modifier" onclick={() => (ouverte = c)} />
        <BoutonIcone icone="corbeille" label="Supprimer la colonne {c.name}" titre="Supprimer" onclick={() => supprimer(c)} />
      {/if}
    </li>
  {/each}
</ul>
{@render definitions('Index', t.indexes)}
{@render definitions('Contraintes', t.constraints)}
{#if ouverte === 'neuve'}<Colonnes titre="Ajouter une colonne" action="Ajouter" depart={[colonneVide()]} fermer={() => (ouverte = null)} envoyer={([c]) => envoyer(ordres.ajouterColonne(l, c), 'Colonne ajoutée')} />
{:else if ouverte}
  {@const c = ouverte}
  <Colonnes titre="Modifier la colonne {c.name}" action="Enregistrer" depart={[saisieDe(c)]} automatique={c.computed || c.automatic} fermer={() => (ouverte = null)} envoyer={([s]) => envoyer(ordres.modifierColonne(l, c, s), 'Colonne modifiée')} />
{/if}

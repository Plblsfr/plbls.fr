<script lang="ts">
  import { Bouton, BoutonIcone, Modal } from '@plbls/ui-svelte'
  import { colonneVide, type SaisieColonne, TYPES } from './postgres'

  let { titre, action, table = false, depart, automatique = false, fermer, envoyer }: { titre: string; action: string; table?: boolean; depart: SaisieColonne[]; automatique?: boolean; fermer: () => void; envoyer: (colonnes: SaisieColonne[], nom: string) => Promise<boolean> } = $props()
  // svelte-ignore state_referenced_locally
  let colonnes = $state(depart)
  let nom = $state('')
  let occupe = $state(false)
  const prefixe = $props.id()

  async function valider(e: SubmitEvent) {
    e.preventDefault()
    occupe = true
    if (await envoyer($state.snapshot(colonnes), nom.trim())) fermer()
    occupe = false
  }
</script>

{#snippet coche(c: SaisieColonne, champ: 'obligatoire' | 'cle', texte: string)}
  <label class="plbls-checkbox"><input class="plbls-checkbox__input" type="checkbox" bind:checked={c[champ]} /><span class="plbls-checkbox__case" aria-hidden="true"></span><span class="plbls-checkbox__texte">{texte}</span></label>
{/snippet}

<Modal title={titre} wide={table} onclose={fermer}>
  <form class="ad-col" id="{prefixe}-form" onsubmit={valider}>
    {#if table}<div class="plbls-field"><label class="plbls-field__label" for="{prefixe}-nom">Nom de la table</label><input class="plbls-input" id="{prefixe}-nom" bind:value={nom} autocapitalize="off" spellcheck="false" required /></div>{/if}
    <datalist id="{prefixe}-types">{#each TYPES as t (t)}<option value={t}></option>{/each}</datalist>
    {#each colonnes as c, i (c)}
      <fieldset class="pg-colonne">
        {#if table}<legend>Colonne {i + 1}</legend>{/if}
        <div class="plbls-field"><label class="plbls-field__label" for="{prefixe}-{i}-nom">Nom</label><input class="plbls-input" id="{prefixe}-{i}-nom" bind:value={c.nom} autocapitalize="off" spellcheck="false" required /></div>
        <div class="plbls-field"><label class="plbls-field__label" for="{prefixe}-{i}-type">Type</label><input class="plbls-input v-mono" id="{prefixe}-{i}-type" list="{prefixe}-types" bind:value={c.type} autocapitalize="off" spellcheck="false" required /></div>
        {#if !automatique}<div class="plbls-field"><label class="plbls-field__label" for="{prefixe}-{i}-defaut">Valeur par défaut</label><input class="plbls-input v-mono" id="{prefixe}-{i}-defaut" bind:value={c.defaut} placeholder="0, 'texte', now()" autocapitalize="off" spellcheck="false" /></div>{/if}
        <div class="ad-rang">
          {#if table}{@render coche(c, 'cle', 'Clé primaire')}{/if}
          {@render coche(c, 'obligatoire', 'Obligatoire')}
          {#if colonnes.length > 1}<BoutonIcone icone="corbeille" label="Retirer la colonne {i + 1}" onclick={() => colonnes.splice(i, 1)} />{/if}
        </div>
      </fieldset>
    {/each}
    {#if table}<div><Bouton variante="contour" icone="plus" onclick={() => colonnes.push(colonneVide())}>Ajouter une colonne</Bouton></div>{/if}
  </form>
  {#snippet pied()}<Bouton variante="contour" onclick={fermer}>Annuler</Bouton><Bouton type="submit" form="{prefixe}-form" {occupe}>{action}</Bouton>{/snippet}
</Modal>

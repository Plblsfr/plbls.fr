<script lang="ts">
  import { Attente, Bouton, confirmer, Modal } from '@plbls/ui-svelte'
  import { messageOf } from '$socle/lib/ui'
  import { faire } from './etat.svelte'
  import { cleDe, type Lieu, ordres, pg, type Table, type Valeur } from './postgres'

  let { l, t, ligne, fermer, fait }: { l: Lieu; t: Table; ligne: Valeur[] | null; fermer: () => void; fait: () => void } = $props()
  let avant = $state.raw<Valeur[] | null>(null)
  let saisies = $state<Record<string, Valeur>>({})
  let erreur = $state('')
  let occupe = $state(false)
  const prefixe = $props.id()
  const cle = $derived(ligne ? cleDe(t, ligne) : {})
  const origine = (i: number) => avant?.[i] ?? null
  const actuelle = (nom: string, i: number) => (nom in saisies ? saisies[nom] : origine(i))

  async function lire() {
    try {
      const { rows } = await pg.lignes(l, { key: JSON.stringify(cle) })
      if (rows[0]) { avant = rows[0]; erreur = '' } else erreur = 'Cette ligne n’existe plus.'
    } catch (e) { erreur = messageOf(e, 'La ligne n’a pas pu être lue.') }
  }
  // svelte-ignore state_referenced_locally
  if (ligne) void lire()

  function ecrire(nom: string, i: number, v: Valeur) {
    const { [nom]: _, ...reste } = saisies
    saisies = ligne && v === origine(i) ? reste : { ...reste, [nom]: v }
  }
  async function envoyer(sql: string, dit: string) {
    occupe = true
    if (await faire(l.serveur, l.base, sql, dit)) fait()
    occupe = false
  }
  const enregistrer = () => envoyer(ligne ? ordres.modifierLigne(l, cle, saisies) : ordres.ajouterLigne(l, saisies), ligne ? 'Ligne modifiée' : 'Ligne ajoutée')
  async function supprimer() {
    if (await confirmer({ titre: 'Supprimer cette ligne ?', message: `${Object.entries(cle).map(([k, v]) => `${k} : ${v}`).join('\n')}\n\nElle ne pourra pas être retrouvée.`, action: 'Supprimer', destructif: true })) await envoyer(ordres.supprimerLigne(l, cle), 'Ligne supprimée')
  }
</script>

<Modal title={ligne ? 'Modifier la ligne' : 'Ajouter une ligne'} wide onclose={fermer}>
  {#if ligne && !avant}<Attente texte="Lecture de la ligne…" {erreur} reessayer={lire} />
  {:else}
    <form class="ad-col" id="{prefixe}-ligne" onsubmit={(e) => { e.preventDefault(); void enregistrer() }}>
      {#each t.columns as c, i (c.name)}
        {@const v = actuelle(c.name, i)}
        <div class="plbls-field">
          <div class="ad-rang pg-champ">
            <label class="plbls-field__label" for="{prefixe}-{i}">{c.name} <small class="ad-doux">{c.type}</small></label>
            {#if !c.required && !c.computed}
              <label class="plbls-checkbox"><input class="plbls-checkbox__input" type="checkbox" aria-label="{c.name} vaut NULL" checked={v === null && (!!ligne || c.name in saisies)} onchange={(e) => ecrire(c.name, i, e.currentTarget.checked ? null : '')} /><span class="plbls-checkbox__case" aria-hidden="true"></span><span class="plbls-checkbox__texte">NULL</span></label>
            {/if}
          </div>
          <textarea id="{prefixe}-{i}" class="plbls-textarea pg-valeur" rows={Math.min(8, (v ?? '').split('\n').length + Math.floor((v ?? '').length / 90))} value={v ?? ''} disabled={c.computed} placeholder={v === null ? (ligne || c.name in saisies ? 'NULL' : c.computed || c.automatic ? 'automatique' : c.default ? `par défaut : ${c.default}` : c.required ? 'obligatoire' : 'NULL') : ''} oninput={(e) => ecrire(c.name, i, e.currentTarget.value)}></textarea>
        </div>
      {/each}
    </form>
  {/if}
  {#snippet pied()}
    {#if ligne}<Bouton variante="contour" danger disabled={occupe || !avant} onclick={supprimer}>Supprimer</Bouton>{/if}
    <Bouton type="submit" form="{prefixe}-ligne" {occupe} disabled={!!ligne && !Object.keys(saisies).length}>{ligne ? 'Enregistrer' : 'Ajouter'}</Bouton>
  {/snippet}
</Modal>

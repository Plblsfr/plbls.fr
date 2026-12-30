<script lang="ts">
  import { Attente, Bouton, confirmer, menuFrom, saisir, Segments } from '@plbls/ui-svelte'
  import { messageOf } from '$socle/lib/ui'
  import { hrefs, router } from '../../lib/route.svelte'
  import { etat, faire } from './etat.svelte'
  import Lignes from './Lignes.svelte'
  import { estTable, GENRES, type Lieu, ordres, pg, type Table } from './postgres'
  import Structure from './Structure.svelte'

  let { l }: { l: Lieu } = $props()
  let t = $state.raw<Table | null>(null)
  let erreur = $state('')
  let vue = $state<'donnees' | 'structure'>('donnees')

  async function lire() {
    try { t = await pg.table(l); erreur = '' } catch (e) { erreur = messageOf(e, 'Cette table n’a pas pu être lue.') }
  }
  void lire()

  async function agir(sql: string, dit: string, vers?: string) {
    if (!(await faire(l.serveur, l.base, sql, dit))) return
    void etat.lireSchemas(l.serveur, l.base)
    if (vers) router.remplacer(vers)
    else { t = null; void lire() }
  }
  async function renommer() {
    const nom = (await saisir({ titre: `Renommer ${l.table}`, message: 'Un service qui utilise l’ancien nom ne marchera plus.', action: 'Renommer', saisie: { label: 'Nouveau nom', valeur: l.table, requis: 'nom' } }))?.trim()
    if (nom && nom !== l.table) await agir(ordres.renommerTable(l, nom), 'Table renommée', hrefs.base(l.serveur, l.base, l.schema, nom))
  }
  async function vider() {
    if (await confirmer({ titre: `Vider ${l.table} ?`, message: 'Toutes ses lignes seront supprimées. Tanière n’en garde aucune copie.', action: 'Vider', destructif: true, saisie: { label: 'Écris le nom de la table', exiger: l.table } })) await agir(ordres.viderTable(l), 'Table vidée')
  }
  async function supprimer() {
    if (await confirmer({ titre: `Supprimer ${l.table} ?`, message: 'Elle disparaît avec toutes ses lignes. Tanière n’en garde aucune copie.', action: 'Supprimer', destructif: true, saisie: { label: 'Écris son nom', exiger: l.table } })) await agir(ordres.supprimerTable(l, t!.kind), 'Table supprimée', hrefs.base(l.serveur, l.base))
  }
  const menu = (el: HTMLElement) => menuFrom(el, [
    ...(estTable(t!.kind) ? [{ label: 'Renommer', run: renommer }, { label: 'Vider', danger: true, sep: true, run: vider }] : []),
    { label: 'Supprimer', danger: true, run: supprimer },
  ])
</script>

{#if !t}<Attente texte="Lecture de la table…" {erreur} reessayer={lire} />
{:else}
  <div class="ad-rang">
    <div class="ad-grow pg-titre"><h2 class="ad-h">{l.table}</h2><span class="ad-doux">{GENRES[t.kind] ?? 'table'} du schéma {l.schema}</span></div>
    <Segments label="Vue de la table" bind:valeur={vue} options={[{ valeur: 'donnees', label: 'Données' }, { valeur: 'structure', label: 'Structure' }]} />
    <Bouton variante="contour" aria-haspopup="menu" aria-label="Actions sur {l.table}" onclick={(e: MouseEvent) => menu(e.currentTarget as HTMLElement)}>Actions</Bouton>
  </div>
  {#if vue === 'donnees'}{#key t}<Lignes {l} {t} />{/key}{:else}<Structure {l} {t} relire={lire} />{/if}
{/if}

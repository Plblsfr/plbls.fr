<script lang="ts">
  import { Alerte, Bouton, Interrupteur, pluriel } from '@plbls/ui-svelte'
  import { messageOf } from '$socle/lib/ui'
  import { ApiError } from '../../lib/api'
  import Grille from './Grille.svelte'
  import { pg, type Resultat } from './postgres'

  let { serveur, base, change }: { serveur: string; base: string; change: () => void } = $props()
  let sql = $state('')
  let ecriture = $state(false)
  let occupe = $state(false)
  let erreur = $state('')
  let resultats = $state.raw<Resultat[] | null>(null)

  async function executer() {
    if (occupe || !sql.trim()) return
    occupe = true
    erreur = ''
    try {
      resultats = await pg.executer(serveur, base, sql, ecriture)
      if (ecriture) change()
    } catch (e) {
      resultats = null
      if (!(e instanceof ApiError && e.code === 'proof_required')) erreur = messageOf(e, 'Le serveur n’a pas répondu. La requête a peut-être été faite.')
    }
    occupe = false
  }
</script>

<form class="ad-col" onsubmit={(e) => { e.preventDefault(); void executer() }}>
  <div class="plbls-field">
    <label class="plbls-field__label" for="pg-sql">Requête SQL sur {base}</label>
    <textarea id="pg-sql" class="plbls-textarea pg-sql" rows="7" bind:value={sql} placeholder="SELECT …" autocapitalize="off" spellcheck="false" onkeydown={(e) => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) { e.preventDefault(); void executer() } }}></textarea>
  </div>
  <div class="ad-rang">
    <div class="ad-grow"><Interrupteur bind:checked={ecriture}>Autoriser les modifications</Interrupteur></div>
    <Bouton type="submit" {occupe} disabled={!sql.trim()} title="Ctrl + Entrée">Exécuter</Bouton>
  </div>
</form>
{#if erreur}<Alerte ton="danger"><span class="pg-erreur">{erreur}</span></Alerte>{/if}
{#each resultats ?? [] as r, i (i)}
  {#if r.columns.length}
    <Grille label="Résultat {i + 1}" colonnes={r.columns} lignes={r.rows} />
    <p class="ad-doux">{r.more ? `Les ${r.rows.length} premières lignes seulement` : pluriel(r.rows.length, 'ligne')}</p>
  {:else}<Alerte ton="ok">Fait, {pluriel(r.affected, 'ligne')}.</Alerte>{/if}
{/each}

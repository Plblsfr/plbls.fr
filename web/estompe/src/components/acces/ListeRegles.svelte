<script lang="ts">
  import { confirmer } from '@plbls/ui-svelte'
  import { ecrire, executer, libellesPermissions, nomRessource, quand, typeDe, type Catalogue, type RegleVue } from '../../lib/acces.svelte'
  import NomRessource from './NomRessource.svelte'

  let { regles, catalogue, onChange, vide = 'Aucun droit à part.' }: { regles: RegleVue[]; catalogue: Catalogue; onChange: () => void; vide?: string } = $props()
  const noms = $derived(libellesPermissions(catalogue))

  const supprimer = async (r: RegleVue) => {
    const nom = noms.get(r.permission)?.label ?? r.permission
    const accord = r.effect === 'allow'
    const ou = r.resource === '*' ? '' : ` sur ${await nomRessource(typeDe(noms, r.permission), r.resource)}`
    if (!(await confirmer({ titre: accord ? 'Retirer ce droit à part' : 'Lever ce refus', message: `${accord ? 'Retirer' : 'Lever le refus de'} « ${nom} »${ou} ?`, action: accord ? 'Retirer' : 'Lever', destructif: true }))) return
    if ((await executer(ecrire('DELETE', `/rules/${r.id}`), 'Droit à part retiré')) !== null) onChange()
  }
</script>

{#if regles.length === 0}
  <p class="v-note">{vide}</p>
{:else}
  <div class="perm-defile">
    <table class="perm-tb">
      <thead><tr><th scope="col">Droit</th><th scope="col">Choix</th><th scope="col">Où</th><th scope="col">Expire</th><th scope="col">Note</th><th scope="col">Par</th><th scope="col"><span class="v-sr">Actions</span></th></tr></thead>
      <tbody>
        {#each regles as r (r.id)}
          <tr class:acc-obsolete={r.obsolete}>
            <td><b>{noms.get(r.permission)?.label ?? r.permission}</b></td>
            <td><span class="v-tag {r.effect === 'allow' ? 'ok' : 'dgr'}">{r.effect === 'allow' ? 'Donné' : 'Refusé'}</span></td>
            <td data-c="Où"><NomRessource type={typeDe(noms, r.permission)} id={r.resource} /></td>
            <td class="v-note" data-c="Expire">{r.expires_at ? quand(r.expires_at) : 'jamais'}</td>
            <td class="v-note" data-c="Note" class:perm-rien={!r.note}>{r.note || '—'}</td>
            <td class="v-mono v-mute" data-c="Par">{r.granted_by}</td>
            <td class="perm-act"><button class="perm-suppr" onclick={() => supprimer(r)}>Retirer</button></td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
{/if}

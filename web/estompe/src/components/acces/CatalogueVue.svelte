<script lang="ts">
  import { Attente, confirmer, Etiquette, pluriel, Bouton, Alerte } from '@plbls/ui-svelte'
  import { charger, ecrire, enc, executer, libellesPermissions, quand, typeDe, type Catalogue, type Detenteur } from '../../lib/acces.svelte'
  import NomRessource from './NomRessource.svelte'

  let { catalogue, onChange }: { catalogue: Catalogue; onChange: () => void } = $props()
  let ouverte = $state<string | null>(null)
  const detenteurs = charger<Detenteur[]>(() => (ouverte ? `/permissions/${enc(ouverte)}/holders` : null))
  const obsoletes = $derived(catalogue.apps.flatMap((a) => a.permissions.filter((p) => p.obsolete_at)).length)
  const purger = async () => {
    if (!(await confirmer({ titre: 'Effacer les droits disparus', message: `Effacer ${pluriel(obsoletes, 'droit disparu', 'droits disparus')}, avec ce qui les réglait ?`, action: 'Effacer', destructif: true }))) return
    if ((await executer(ecrire('POST', '/permissions/purge-obsolete'), 'Droits disparus effacés')) !== null) onChange()
  }
  const noms = $derived(libellesPermissions(catalogue))
  const sujet = (d: Detenteur) => (d.rule.subject_kind === 'role' ? 'rôle' : d.rule.subject_kind === 'group' ? 'groupe' : 'personne')
</script>

<div class="perm-pile">
  {#if obsoletes}
    <Alerte icone={false}>{pluriel(obsoletes, 'droit n’existe plus dans son service', 'droits n’existent plus dans leur service')} : ce qui les réglait est gardé mais ne compte plus.{#snippet action()}<Bouton variante="lien" compact onclick={purger}>Effacer</Bouton>{/snippet}</Alerte>
  {/if}
  {#each catalogue.apps as a (a.key)}
    <section class="v-card perm-carte">
      <div class="perm-tete">
        <h2 class="perm-t2">{a.name}</h2>
        <span class="v-note">mis à jour {quand(a.seen_at)}{a.resource_types.length ? ` · peut se limiter à : ${a.resource_types.map((t) => t.name).join(', ')}` : ''}</span>
      </div>
      <div class="perm-defile">
        <table class="perm-tb">
          <thead><tr><th scope="col">Droit</th><th scope="col">Catégorie</th><th scope="col">Se limite à</th><th scope="col">Au départ</th><th scope="col">Réglages</th></tr></thead>
          <tbody>
            {#each a.permissions as p (p.name)}
              <tr class:acc-obsolete={!!p.obsolete_at}>
                <td><button type="button" class="acc-lien" aria-expanded={ouverte === p.name} onclick={() => (ouverte = ouverte === p.name ? null : p.name)}><b>{p.label}</b></button><br /><span class="v-note">{p.description}</span></td>
                <td data-c="Catégorie">{p.category || '—'}</td>
                <td data-c="Se limite à" class:perm-rien={!p.resource_type}>{a.resource_types.find((t) => t.key === p.resource_type)?.name ?? '—'}</td>
                <td data-c="Au départ">{#if p.open_default}<Etiquette ton="ok">ouvert</Etiquette>{:else}<Etiquette>fermé</Etiquette>{/if}</td>
                <td data-c="Réglages">{p.rules_count}</td>
              </tr>
              {#if ouverte === p.name}
                <tr><td colspan="5">
                  {#if detenteurs.data === null}<Attente erreur={detenteurs.error} reessayer={detenteurs.reload} />
                  {:else if detenteurs.data.length === 0}<span class="v-note">Aucun rôle ni personne ne le règle : refusé à tous.</span>
                  {:else}<ul class="acc-sources">{#each detenteurs.data as d (d.rule.id)}<li><span class="v-tag {d.rule.effect === 'allow' ? 'ok' : 'dgr'}">{d.rule.effect === 'allow' ? 'accorde' : 'refuse'}</span> {sujet(d)} <b>{d.subject_label ?? d.rule.subject_id}</b>{#if d.rule.resource !== '*'} · <NomRessource type={typeDe(noms, d.rule.permission)} id={d.rule.resource} />{/if}{d.rule.expires_at ? ` · jusqu'au ${quand(d.rule.expires_at)}` : ''}</li>{/each}</ul>{/if}
                </td></tr>
              {/if}
            {/each}
          </tbody>
        </table>
      </div>
    </section>
  {/each}
</div>

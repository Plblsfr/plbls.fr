<script lang="ts">
  import { Attente, Icon, traceIcone, type IconName, Interrupteur } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { completerEntete } from '../../lib/entete.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import { notify } from '../../lib/ui'
  import { ligneTrophee, resumeTrophees } from './admin'
  import { messageDe } from './admin.svelte'
  import { nombre } from './formats'
  import { adminApi, type Catalogue, type TropheeAdmin } from './sablier'

  let trophees = $state.raw<TropheeAdmin[] | null>(null)
  let catalogue = $state.raw<Catalogue | null>(null)
  let erreur = $state('')
  let envoi = $state<number | null>(null)

  async function charger() {
    try { [trophees, catalogue] = await Promise.all([adminApi.trophees(), adminApi.catalogue()]); erreur = '' } catch (e) { erreur = messageDe(e) }
  }
  onMount(() => { void charger() })

  const icone = (nom: string): IconName => (traceIcone(nom as IconName) ? (nom as IconName) : 'trophee')

  async function activer(t: TropheeAdmin, actif: boolean, champ: HTMLInputElement) {
    envoi = t.id
    try {
      const maj = await adminApi.modifier(t.id, { active: actif })
      trophees = (trophees ?? []).map((x) => (x.id === t.id ? maj : x))
    } catch (e) {
      champ.checked = !actif
      notify.error(e, 'Le trophée n’a pas pu être modifié')
    } finally {
      envoi = null
    }
  }

  completerEntete(() => ({ action }))
</script>

{#snippet action()}<a class="plbls-button" href={hrefs.stats('admin', 'trophees', 'nouveau')}><Icon name="plus" size={16} />Nouveau trophée</a>{/snippet}

<section class="sab-sec" aria-label="Configuration des trophées">
  {#if !trophees}
    <Attente titre="Les stats ne s’affichent pas" erreur={erreur} reessayer={() => charger()} texte="Lecture des trophées…" />
  {:else}
    <p class="sab-note">{resumeTrophees(trophees)} Un trophée désactivé n’est plus affiché et revient s’il est réactivé.</p>
    <div class="sab-card sab-card--tableau"><div class="sab-scroll">
      <table class="sab-table">
        <thead><tr><th scope="col">Trophée</th><th scope="col">Type</th><th scope="col">Stat</th><th scope="col">Période</th><th scope="col">Seuils</th><th scope="col">Débloqué par</th><th scope="col">Actif</th><th scope="col"><span class="v-sr">Action</span></th></tr></thead>
        <tbody>
          {#each trophees as t (t.id)}
            {@const l = ligneTrophee(t, catalogue)}
            <tr data-trophee={t.key}>
              <th scope="row"><span class="sab-ligne sab-ligne--fixe"><Icon name={icone(t.icon)} size={18} />{t.name}{#if t.hidden}<span class="sab-etiquette sab-etiquette--rose">caché</span>{/if}</span></th>
              <td>{l.type}{#if l.code}<span class="sab-etiquette sab-etiquette--marge">codé</span>{/if}</td>
              <td>{l.stat}</td>
              <td>{l.periode}</td>
              <td>{l.seuils}</td>
              <td>{nombre(t.unlocked_by)}</td>
              <td><Interrupteur role="switch" aria-label="{t.name} actif" checked={t.active} disabled={envoi === t.id} onchange={(coche, champ) => void activer(t, coche, champ)} /></td>
              <td class="sab-table-action"><a class="plbls-button plbls-button--contour plbls-button--compact" href={hrefs.stats('admin', 'trophees', t.id)} aria-label="Modifier {t.name}">Modifier</a></td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div></div>
    <p class="sab-note">Les exploits « codés » ont une logique propre : l’admin les nomme, les décrit, choisit l’icône et le paramètre, les active ou les désactive, sans toucher à la condition.</p>
  {/if}
</section>

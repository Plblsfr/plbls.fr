<script lang="ts">
  import { Attente, Icon, traceIcone, type IconName, Interrupteur } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { completerEntete } from '$plbls/lib/entete.svelte'
  import { hrefs } from '../../lib/route.svelte'
  import { notify } from '$plbls/lib/ui'
  import { ligneTrophee, resumeTrophees } from './admin'
  import { pluriel } from '$plbls/sections/sablier/formats'
  import { messageDe, type Catalogue, type TropheeAdmin } from '$plbls/sections/sablier/sablier'
  import { adminApi } from './api'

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

{#snippet action()}<a class="plbls-button" href={hrefs.trophees('nouveau')}><Icon name="plus" size={16} />Créer un trophée</a>{/snippet}

<section class="sab-sec" aria-label="Configuration des trophées">
  {#if !trophees}
    <Attente titre="Les stats ne s’affichent pas" erreur={erreur} reessayer={() => charger()} texte="Lecture des trophées…" />
  {:else}
    <p class="sab-note">{resumeTrophees(trophees)} Un trophée désactivé n’est plus affiché et revient s’il est réactivé.</p>
    <div class="sab-card sab-card--tableau">
      <table class="sab-table sab-table--liste sab-table--trophees">
        <thead><tr><th scope="col">Trophée</th><th scope="col">Ce qui est compté</th><th scope="col">Débloqué</th><th scope="col">Actif</th><th scope="col"><span class="v-sr">Ouvrir</span></th></tr></thead>
        <tbody>
          {#each trophees as t (t.id)}
            {@const l = ligneTrophee(t, catalogue)}
            <tr data-trophee={t.key}>
              <th scope="row"><a class="sab-lien" href={hrefs.trophees(t.id)}><span class="v-sr">Modifier</span> <Icon name={icone(t.icon)} size={18} /><span>{t.name}</span>{#if t.hidden}<span class="sab-etiquette sab-etiquette--rose">caché</span>{/if}</a></th>
              <td>{l.code ? `Exploit particulier : ${l.stat}` : `${l.stat} : ${l.seuils.replaceAll(' · ', ', ')}`}{l.code && l.seuils !== '—' ? ` (${l.seuils})` : ''}{l.periode !== '—' && t.period !== 'all' ? ` · ${l.periode.toLowerCase()}` : ''}</td>
              <td>{t.unlocked_by ? `Débloqué par ${pluriel(t.unlocked_by, 'personne', 'personnes')}` : 'Personne ne l’a encore'}</td>
              <td class="sab-table-actif"><Interrupteur role="switch" aria-label="{t.name} actif" checked={t.active} disabled={envoi === t.id} onchange={(coche, champ) => void activer(t, coche, champ)} /></td>
              <td class="sab-table-action" aria-hidden="true"><Icon name="droite" size={18} /></td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <p class="sab-note">Un exploit particulier a sa propre condition : tu peux le renommer, le décrire, changer son icône et sa valeur, l’activer ou le désactiver, mais pas changer la condition.</p>
  {/if}
</section>

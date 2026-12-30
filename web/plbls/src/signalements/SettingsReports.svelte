<script lang="ts">
  import { Attente, Icon, Etiquette } from '@plbls/ui-svelte'
  import { untrack } from 'svelte'
  import { api } from '../../../apps/estompe/lib/api'
  import { REPORT_CATEGORIES, REPORT_STATUS, label } from '../../../socle/lib/signalements'
  import { hrefs } from '../../../socle/lib/route.svelte'
  import { openReport, reportNav } from './report.svelte'
  import { Lecture } from '../../../socle/lib/lecture.svelte'

  const lecture = new Lecture(() => api.myReports(), 'Impossible de lire tes signalements pour le moment.')
  $effect(() => {
    void reportNav.envois
    void untrack(() => lecture.lire())
  })
</script>

<section class="p-section">
  <div class="p-carte p-carte-pleine">
    <p class="v-note">Un problème ? Décris-le, joins une capture : les administrateurs le verront. <span class="rep-raccourci">Raccourci : <kbd>Ctrl+Alt+B</kbd> (PC).</span></p>
    <button class="plbls-button rep-signaler" onclick={() => void openReport()}><Icon name="bug" size={16} />Signaler un bug</button>
    <p class="v-note">Une idée pour changer une page ? <a href={hrefs.atelier()}>Ouvre l’Atelier</a>, modifie la page et envoie-la.</p>
  </div>
</section>
<section class="p-section">
  <h3 class="p-sec">Mes signalements</h3>
  {#if lecture.data}<ul class="p-carte rep-liste">
    {#each lecture.data as r (r.id)}
      <li class="p-ligne">
        <strong class="p-grow">{r.title}</strong>
        <Etiquette>{REPORT_STATUS[r.status]}</Etiquette>
        <span class="v-note">{new Date(r.created_at).toLocaleDateString('fr-FR')}{r.category ? ` · ${label(REPORT_CATEGORIES, r.category)}` : ''}</span>
        {#each r.replies ?? [] as reponse (reponse.at)}<p class="rep-reponse"><b>Réponse</b> {reponse.text}</p>{/each}
      </li>
    {:else}<li class="p-ligne v-note">Aucun signalement envoyé.</li>{/each}
  </ul>{:else}<Attente texte="Lecture de tes signalements…" erreur={lecture.erreur} reessayer={lecture.lire} />{/if}
</section>

<style>
  .rep-signaler { align-self: flex-start; }
  .rep-reponse { flex-basis: 100%; margin: 0; white-space: pre-wrap; overflow-wrap: anywhere; font-size: 14px; }
  .rep-liste { margin: 0; list-style: none; }
  @media (hover: none) { .rep-raccourci { display: none; } }
</style>

<script lang="ts">
  import { Etiquette, Bouton, pluriel } from '@plbls/ui-svelte'
  import Avatar from '../../components/Avatar.svelte'
  import { api } from '../../lib/api'
  import { app } from '../../lib/store.svelte'
  import { notify } from '../../../../socle/lib/ui'
  import { draw } from './draw.svelte'

  let { channelId, serverId }: { channelId: string; serverId: string } = $props()

  const s = $derived(draw.games[channelId].state)
  const isHost = $derived(s.host === app.meId)
  const enough = $derived(s.players.filter((p) => p.connected).length >= 2)
  const LANGUES: Record<string, string> = { fr: 'mots français', en: 'mots anglais' }
  const resume = $derived(`${pluriel(s.settings.rounds, 'manche')}, ${s.settings.turn_secs} secondes par dessin, ${LANGUES[s.settings.lang] ?? s.settings.lang}`)
  const ouvert = $derived(isHost && s.settings.custom_count > 0)
  let words = $state('')
  const fail = (e: unknown) => notify.error(e, 'Action refusée')
  const set = (b: Record<string, unknown>) => void api.drawSettings(channelId, b).catch(fail)
  const num = (e: Event) => Number((e.currentTarget as HTMLSelectElement).value)
  const saveWords = () => set({ custom_words: words.split('\n').map((w) => w.trim()).filter(Boolean) })
</script>

<div class="lobby">
  <header>
    <div>
      <h2>Dessiner ensemble</h2>
      <p class="v-mute">Chacun dessine un mot à son tour, les autres devinent.</p>
    </div>
    <div class="depart">
      {#if isHost}<Bouton variante="rose" disabled={!enough} onclick={() => void api.drawStart(channelId).catch(fail)}>Lancer la partie</Bouton>{/if}
      <span class="v-note">{!enough ? 'Il faut être au moins deux.' : isHost ? pluriel(s.players.length, 'joueur') : 'La partie va être lancée.'}</span>
    </div>
  </header>
  <div class="cols">
    <section class="card">
      <h3 class="v-eyebrow">Joueurs · {s.players.length} / {s.settings.max_players}</h3>
      <ul>
        {#each s.players as p (p.id)}
          <li>
            <Avatar pseudo={p.pseudo} userId={p.id} {serverId} size="sm" />
            <span class="name">{app.nomDe(p.id, p.pseudo, serverId)}{p.id === app.meId ? ' (toi)' : ''}</span>
            {#if p.id === s.host}<Etiquette ton="rose">Hôte</Etiquette>{:else if !p.connected}<Etiquette>parti</Etiquette>{/if}
            {#if isHost && p.id !== s.host}<Bouton variante="discret" compact onclick={() => void api.drawVote(channelId, 'kick', p.id).catch(fail)}>Exclure</Bouton>{/if}
          </li>
        {/each}
      </ul>
    </section>
    <details class="card reglages" open={ouvert}>
      <summary><span class="v-eyebrow">{isHost ? 'Régler la partie' : 'Réglages de la partie'}</span><span class="resume">{resume}</span></summary>
      <div class="reglages-in">
      <label>Manches
        <select class="plbls-select" disabled={!isHost} value={s.settings.rounds} onchange={(e) => set({ rounds: num(e) })}>{#each [1, 2, 3, 4, 5, 6, 8, 10] as n}<option value={n}>{n}</option>{/each}</select>
      </label>
      <label>Durée du tour
        <select class="plbls-select" disabled={!isHost} value={s.settings.turn_secs} onchange={(e) => set({ turn_secs: num(e) })}>{#each [30, 45, 60, 80, 100, 120, 180, 240] as n}<option value={n}>{n} s</option>{/each}</select>
      </label>
      <label>Mots proposés
        <select class="plbls-select" disabled={!isHost} value={s.settings.word_choices} onchange={(e) => set({ word_choices: num(e) })}>{#each [1, 2, 3, 4, 5] as n}<option value={n}>{n}</option>{/each}</select>
      </label>
      <label>Joueurs au plus
        <select class="plbls-select" disabled={!isHost} value={s.settings.max_players} onchange={(e) => set({ max_players: num(e) })}>{#each [2, 4, 6, 8, 10, 12] as n}<option value={n}>{n}</option>{/each}</select>
      </label>
      <label>Langue des mots
        <select class="plbls-select" disabled={!isHost} value={s.settings.lang} onchange={(e) => set({ lang: (e.currentTarget as HTMLSelectElement).value })}><option value="fr">Français</option><option value="en">Anglais</option></select>
      </label>
      <label>Mots personnalisés
        <select class="plbls-select" disabled={!isHost || s.settings.custom_count === 0} value={s.settings.custom_only ? 'only' : 'add'} onchange={(e) => set({ custom_only: (e.currentTarget as HTMLSelectElement).value === 'only' })}><option value="add">Ajoutés à la liste</option><option value="only">Utilisés seuls</option></select>
      </label>
      {#if isHost}
        <label class="stack">{s.settings.custom_count} mot{s.settings.custom_count > 1 ? 's' : ''} personnalisé{s.settings.custom_count > 1 ? 's' : ''} (un par ligne)
          <textarea class="plbls-input" rows="3" bind:value={words} onchange={saveWords}></textarea>
        </label>
      {/if}
      <p class="rules v-note">Pas de lettres ni de chiffres dans le dessin, et personne ne souffle la réponse.</p>
      </div>
    </details>
  </div>
</div>

<style>
  .lobby { display: flex; flex-direction: column; gap: 16px; padding: 18px; overflow: auto; min-height: 0; container-type: inline-size; }
  header { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: 12px; }
  h2 { font-family: var(--f-titre); font-size: 28px; font-weight: 700; letter-spacing: -0.03em; margin: 0; }
  h3 { margin: 0 0 4px; }
  .cols { display: grid; grid-template-columns: minmax(0, 2fr) minmax(0, 3fr); gap: 16px; align-items: start; }
  .card { background: var(--surface); box-shadow: var(--o1); border-radius: var(--r-l); padding: 18px; display: flex; flex-direction: column; gap: 10px; min-width: 0; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 2px; }
  li { display: flex; align-items: center; gap: 10px; padding: 6px 8px; border-radius: var(--r-s); font-size: 14px; }
  li:hover { background: var(--papier-2); }
  .name { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  label { display: flex; justify-content: space-between; align-items: center; gap: 12px; font-size: 14px; color: var(--encre-2); }
  label .plbls-select { flex: 0 1 auto; min-width: 0; max-width: 62%; min-height: 36px; width: auto; text-overflow: ellipsis; }
  label.stack { flex-direction: column; align-items: stretch; }
  label.stack textarea { width: 100%; min-width: 0; }
  textarea { font-size: 16px; }
  .rules { margin: 0; }
  header p { margin: 4px 0 0; }
  .depart { display: flex; flex-wrap: wrap; align-items: center; justify-content: flex-end; gap: 8px 12px; }
  .reglages summary { display: grid; align-content: center; gap: 2px; min-height: 44px; margin: -8px 0; border-radius: var(--r-s); cursor: pointer; }
  .reglages summary:focus-visible { outline: none; box-shadow: var(--anneau); }
  .reglages[open] summary { margin-bottom: 0; }
  .resume { font-size: 14px; color: var(--encre-2); }
  .reglages-in { display: grid; gap: 10px; }
  @container (max-width: 720px) { .cols { grid-template-columns: minmax(0, 1fr); } }
</style>

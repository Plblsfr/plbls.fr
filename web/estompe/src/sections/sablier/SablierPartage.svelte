<script lang="ts">
  import { Icon, Loader, Interrupteur, Bouton } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { garderPlace } from '../../lib/place.svelte'
  import { openProfile } from '../../lib/profile.svelte'
  import { app } from '../../lib/store.svelte'
  import { notify } from '../../lib/ui'
  import type { ChoixPartage, Domaine, StatPartagee } from './sablier'
  import SablierDonnees from './SablierDonnees.svelte'
  import SablierErreur from './SablierErreur.svelte'
  import SablierMedaille from './SablierMedaille.svelte'
  import FilmBadgeLigne from '../entracte/FilmBadgeLigne.svelte'
  import { sablier } from './sablier.svelte'

  const APERCU = 6
  const GROUPES: { domaine: Domaine; titre: string; note: string }[] = [
    { domaine: 'usage', titre: 'Utilisation et séries', note: '' },
    { domaine: 'messaging', titre: 'Messagerie et vocal', note: 'Les autres ne voient pas ton temps en vocal tant que tu ne l’actives pas ici.' },
    { domaine: 'entracte', titre: 'Entracte', note: 'Vu seulement par qui a aussi accès à Entracte.' },
    { domaine: 'virage', titre: 'Virage', note: 'Vu seulement par qui a aussi accès à Virage.' },
  ]
  let tous = $state(false)
  let envoi = $state('')
  onMount(() => { void sablier.chargerPartage() })

  const groupes = $derived(GROUPES.map((g) => ({ ...g, stats: (sablier.partage?.stats ?? []).filter((s: StatPartagee) => s.domain === g.domaine) })).filter((g) => g.stats.length))
  const trophees = $derived(sablier.partage?.trophies ?? [])
  const visibles = $derived(tous ? trophees : trophees.slice(0, APERCU))
  const affiches = $derived(trophees.filter((t) => t.shared).length)
  let tousBadges = $state(false)
  const badges = $derived(sablier.partage?.badges ?? [])
  const badgesVisibles = $derived(tousBadges ? badges : badges.slice(0, APERCU))
  const badgesAffiches = $derived(badges.filter((b) => b.shared).length)

  async function regler(cle: string, choix: ChoixPartage, champ: HTMLInputElement) {
    envoi = cle
    try {
      await sablier.partager(choix)
    } catch (e) {
      champ.checked = !champ.checked
      notify.error(e, 'Le réglage n’a pas pu être enregistré')
    } finally {
      envoi = ''
    }
  }
</script>

<div class="film-page sab" use:garderPlace>
  <div class="sab-page">
    <header class="sab-sec">
      <h1 class="sab-h1">Partage et <span class="sab-hl">données</span></h1>
      <p class="sab-note">Tout est privé par défaut. Ce que tu actives ici apparaît sur ton profil, pour le mois en cours et le total, aux personnes qui peuvent déjà l’ouvrir.</p>
    </header>
    {#if sablier.erreurPartage && !sablier.partage}
      <SablierErreur message={sablier.erreurPartage} onretry={() => void sablier.chargerPartage()} />
    {:else if !sablier.partage}
      <div class="sab-attente"><Loader text="Ouverture des réglages…" /></div>
    {:else}
      <section class="sab-sec" aria-label="Stats affichées sur le profil">
        <div class="sab-tete">
          <h2 class="sab-h2">Stats sur mon profil</h2>
          {#if app.meId}<Bouton variante="contour" compact onclick={() => openProfile(app.meId)}><Icon name="oeil" size={16} />Voir mon profil</Bouton>{/if}
        </div>
        <div class="sab-g sab-g2">
          {#each groupes as g (g.domaine)}
            <div class="sab-card sab-card--serre" data-groupe={g.domaine}>
              <h3 class="sab-h3">{g.titre}</h3>
              {#if g.note}<p class="sab-note">{g.note}</p>{/if}
              <div style:padding-top="6px">
                {#each g.stats as s (s.key)}
                  <Interrupteur class="sab-reg" texteAvant classeTexte="sab-grow" role="switch" checked={s.shared} disabled={envoi === s.key} onchange={(coche, champ) => void regler(s.key, { stats: { [s.key]: coche } }, champ)}>{s.label}</Interrupteur>
                {/each}
              </div>
            </div>
          {/each}
        </div>
        <p class="sab-note">Les records datés (plus longue session, journée la plus bavarde…), les vitesses, le détail par salon et par plateforme ne peuvent pas être rendus publics.</p>
      </section>

      <section class="sab-sec" aria-label="Trophées affichés sur le profil">
        <div class="sab-tete">
          <h2 class="sab-h2">Trophées sur mon profil</h2>
          <p class="sab-note">{trophees.length ? `${affiches} ${affiches >= 2 ? 'affichés' : 'affiché'} sur ${trophees.length} ${trophees.length >= 2 ? 'débloqués' : 'débloqué'}. Un nouveau trophée est privé.` : 'Aucun trophée débloqué pour l’instant. Un nouveau trophée est privé.'}</p>
        </div>
        {#if trophees.length}
          <div class="sab-card sab-card--serre">
            {#each visibles as t (t.id)}
              <Interrupteur class="sab-reg" texteAvant classeTexte="sab-grow" role="switch" checked={t.shared} disabled={envoi === `t${t.id}`} onchange={(coche, champ) => void regler(`t${t.id}`, { trophies: { [t.id]: coche } }, champ)}>
                {#snippet avant()}<SablierMedaille icone={t.icon} taille="s" etat={t.shared ? 'acquis' : 'cours'} />{/snippet}
                <b>{t.name}</b>
              </Interrupteur>
            {/each}
          </div>
          {#if trophees.length > APERCU && !tous}
            <div class="sab-ligne"><Bouton variante="contour" compact onclick={() => (tous = true)}>Les {trophees.length - APERCU} autres</Bouton></div>
          {/if}
        {/if}
      </section>
      {#if sablier.partage.badges}
        <section class="sab-sec" aria-label="Badges d’Entracte affichés sur le profil">
          <div class="sab-tete">
            <h2 class="sab-h2">Badges d’Entracte sur mon profil</h2>
            <p class="sab-note">{badges.length ? `${badgesAffiches} ${badgesAffiches >= 2 ? 'affichés' : 'affiché'} sur ${badges.length}. Un nouveau badge est privé ; vu seulement par qui a aussi accès à Entracte.` : 'Aucun badge pour l’instant : termine un film, une saison ou une série dans Entracte.'}</p>
          </div>
          {#if badges.length}
            <div class="sab-card sab-card--serre">
              {#each badgesVisibles as b (b.key)}
                <Interrupteur class="sab-reg" role="switch" aria-label="Afficher sur mon profil" checked={b.shared} disabled={envoi === b.key} onchange={(coche, champ) => void regler(b.key, { badges: { [b.key]: coche } }, champ)}>
                  {#snippet avant()}<FilmBadgeLigne badge={b} />{/snippet}
                </Interrupteur>
              {/each}
            </div>
            {#if badges.length > APERCU && !tousBadges}
              <div class="sab-ligne"><Bouton variante="contour" compact onclick={() => (tousBadges = true)}>Les {badges.length - APERCU} autres</Bouton></div>
            {/if}
          {/if}
        </section>
      {/if}
      <SablierDonnees />
    {/if}
  </div>
</div>

<script lang="ts">
  import { Alerte, BoutonIcone, Etiquette, Progression } from '@plbls/ui-svelte'
  import { STATUTS, avancement, libelleFenetre, nomModele, texteActivite, texteDuree, type EtatOrchestre, type SessionAtelier, type UsageModele } from './atelier'

  let { session, etat, maintenant, onfermer }: { session: SessionAtelier; etat: EtatOrchestre | null; maintenant: number; onfermer: () => void } = $props()

  const suivi = $derived(session.suivi)
  const av = $derived(avancement(etat))
  const usage = $derived(Object.entries({ ...suivi?.usage }).concat(Object.entries(etat?.usageClaude ?? {}).map(([m, u]) => [`${m} (dev)`, u] as [string, UsageModele])))
  const locaux = $derived(Object.entries(etat?.modeles ?? {}).filter(([m]) => !m.startsWith('claude/')))
  const dernierControle = $derived(etat?.controles.at(-1))
  const nombre = (n: number) => n.toLocaleString('fr-FR')
  const jetons = (n: number) => (n >= 1e6 ? `${(n / 1e6).toLocaleString('fr-FR', { maximumFractionDigits: 1 })} M` : n >= 1e3 ? `${Math.round(n / 1e3).toLocaleString('fr-FR')} k` : nombre(n))
  const dollars = (n: number) => n.toLocaleString('fr-FR', { style: 'currency', currency: 'USD', maximumFractionDigits: 2 })
  const heure = (t: number) => {
    const d = new Date(t)
    const memeJour = d.toDateString() === new Date(maintenant).toDateString()
    return memeJour ? `à ${d.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })}` : `le ${d.toLocaleDateString('fr-FR', { weekday: 'short', day: 'numeric' })} à ${d.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })}`
  }
  const nomUsage = (m: string) => (m.endsWith(' (dev)') ? `${nomModele(m.slice(0, -6))} (dev)` : nomModele(m))
</script>

<aside class="ia-panneau at-suivi" aria-label="Suivi de la session">
  <div class="ia-ligne"><h2 class="at-titre-panneau">Suivi</h2><BoutonIcone icone="x" taille="sm" label="Fermer le suivi" onclick={onfermer} /></div>

  <section>
    <h2>Abonnement Claude</h2>
    {#if suivi?.abonnement?.fenetres.length}
      {#each suivi.abonnement.fenetres as f (f.nom)}
        {@const pct = Math.round(f.utilisation * 100)}
        <div class="at-fenetre">
          <div class="ia-ligne"><span>{libelleFenetre(f.nom)}</span><strong>{pct} %</strong></div>
          <Progression valeur={pct} max={100} seuilDanger={0.8} label="Utilisation sur {libelleFenetre(f.nom)}" texte="{pct} %" />
          {#if f.reprise}<span class="v-note">Remise à zéro {heure(f.reprise)}</span>{/if}
        </div>
      {/each}
      {#if suivi.abonnement.statut && suivi.abonnement.statut !== 'allowed'}<Alerte ton="danger">Limite de l’abonnement atteinte : Claude attend la remise à zéro.</Alerte>{/if}
    {:else}
      <p class="ia-detail">Affiché après la première réponse de Claude.</p>
    {/if}
    {#if suivi?.source}<span class="v-note">{suivi.source === 'none' ? 'Connexion par abonnement' : `Clé : ${suivi.source}`}</span>{/if}
  </section>

  {#if session.harnais === 'orchestre'}
    <section>
      <h2>Avancement</h2>
      {#if etat?.activite}
        <div class="at-activite" role="status"><span class="at-pulse" aria-hidden="true"></span><span class="grow">{texteActivite(etat.activite)}</span><span class="at-chiffre">{texteDuree(Math.max(0, maintenant - etat.activite.debut))}</span></div>
      {/if}
      {#if av.total}
        <div class="ia-ligne"><span>{av.validees} tâche{av.validees > 1 ? 's' : ''} validée{av.validees > 1 ? 's' : ''} sur {av.total}</span><span class="at-chiffre">{Math.round((av.validees / av.total) * 100)} %</span></div>
        <Progression valeur={av.validees} max={av.total} ton="rose" texte="{av.validees} sur {av.total}" label="Tâches validées" />
        <span class="v-note">{av.enCours} en cours · {av.aCorriger} à corriger{av.echecs ? ` · ${av.echecs} en échec` : ''}</span>
        <ul class="at-taches">
          {#each av.taches as t (t.id)}
            <li title={t.consigne}>
              <div class="ia-ligne"><strong>{t.id}</strong><Etiquette ton={STATUTS[t.statut]?.ton ?? 'neutre'}>{STATUTS[t.statut]?.libelle ?? t.statut}</Etiquette></div>
              <span class="v-note v-ell">{nomModele(t.modele)}{t.relecteur ? ` → ${nomModele(t.relecteur)}` : ''}{t.tours ? ` · correction ${t.tours}` : ''}</span>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="ia-detail">{session.tours.length > 2 || etat ? 'Aucune tâche lancée.' : 'Opus prépare son plan : les tâches apparaîtront ici une fois le plan validé.'}</p>
      {/if}
      {#if dernierControle}
        <div class="at-controle">
          <div class="ia-ligne"><span>Dernier contrôle</span><Etiquette ton={dernierControle.passe ? 'ok' : 'danger'}>{dernierControle.passe ? 'Tout passe' : `${dernierControle.echecs.length} échec${dernierControle.echecs.length > 1 ? 's' : ''}`}</Etiquette></div>
          {#each dernierControle.echecs.slice(0, 5) as e, i (i)}<span class="v-note at-echec">{e}</span>{/each}
        </div>
      {/if}
    </section>
  {/if}

  <section>
    <h2>Modèles Claude</h2>
    {#if usage.length}
      {#each usage as [m, u] (m)}
        <div class="at-modele">
          <div class="ia-ligne"><strong>{nomUsage(m)}</strong><span class="at-chiffre" title="Coût au tarif public, à titre indicatif : l’abonnement ne le facture pas">{dollars(u.cout)}</span></div>
          <span class="v-note">{jetons(u.sortie)} jetons écrits · {jetons(u.entree + u.cache)} lus · {nombre(u.tours)} appel{u.tours > 1 ? 's' : ''}</span>
        </div>
      {/each}
      <span class="v-note">Montants au tarif public, à titre indicatif.</span>
    {:else}
      <p class="ia-detail">Rien encore.</p>
    {/if}
  </section>

  {#if session.harnais === 'orchestre'}
    <section>
      <h2>Modèles locaux</h2>
      {#if locaux.length}
        {#each locaux as [m, s] (m)}
          <div class="at-modele">
            <div class="ia-ligne"><strong class="v-ell">{nomModele(m)}</strong><span class="at-chiffre">{texteDuree(s.duree)}</span></div>
            <span class="v-note">{s.roles.join(', ')} · {nombre(s.appels)} appel{s.appels > 1 ? 's' : ''}</span>
          </div>
        {/each}
      {:else}
        <p class="ia-detail">Aucun modèle local appelé pour l’instant.</p>
      {/if}
    </section>
  {/if}
</aside>

<style>
  .at-suivi { display: flex; }
  .at-titre-panneau { font-size: 14px !important; color: var(--encre) !important; }
  .at-fenetre, .at-modele, .at-controle { display: flex; flex-direction: column; gap: 4px; }
  .at-chiffre { font-variant-numeric: tabular-nums; color: var(--gris); }
  .at-activite { display: flex; align-items: center; gap: 8px; padding: 8px 10px; border-radius: var(--r-s); background: var(--papier-2); }
  .at-pulse { flex: none; width: 8px; height: 8px; border-radius: 999px; background: var(--rose-fonce); animation: at-suivi-pulse 1s ease-in-out infinite; }
  @keyframes at-suivi-pulse { 50% { opacity: 0.3; } }
  @media (prefers-reduced-motion: reduce) { .at-pulse { animation: none; } }
  .at-taches { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  .at-taches li { display: flex; flex-direction: column; gap: 2px; padding: 6px 0; border-top: 1px solid var(--trait); min-width: 0; }
  .at-echec { overflow-wrap: anywhere; }
</style>

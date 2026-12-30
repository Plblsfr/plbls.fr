<script lang="ts">
  import { Alerte, Attente, Bouton, Interrupteur, Modal, Puce } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import { completerEntete } from '../../socle/lib/entete.svelte'
  import { garderPlace } from '../../socle/lib/place.svelte'
  import { messagerie } from '../../socle/messagerie'
  import { notify } from '../../socle/lib/ui'
  import LigneBadge from './LigneBadge.svelte'
  import type { ChoixPartage, Domaine, Profil } from './sablier'
  import SablierDonnees from './SablierDonnees.svelte'
  import SablierMedaille from './SablierMedaille.svelte'
  import SablierProfil from './SablierProfil.svelte'
  import { sablier } from './sablier.svelte'

  const m = messagerie()
  const moi = $derived(m?.moi())
  const APERCU = 6
  const GROUPES: { domaine: Domaine; titre: string; note: string }[] = [
    { domaine: 'usage', titre: 'Utilisation et jours d’affilée', note: '' },
    { domaine: 'messaging', titre: 'Messagerie et vocal', note: 'Les autres ne voient pas ton temps en vocal tant que tu ne l’actives pas ici.' },
    { domaine: 'entracte', titre: 'Entracte', note: 'Vu seulement par qui a aussi accès à Entracte.' },
    { domaine: 'virage', titre: 'Virage', note: 'Vu seulement par qui a aussi accès à Virage.' },
  ]
  let ouverte = $state(false)
  let tousBadges = $state(false)
  let version = $state(0)
  let apercu = $state.raw<Profil | null | undefined>(undefined)
  let envois = $state<Record<string, boolean>>({})
  onMount(() => { void sablier.chargerPartage() })

  const stats = $derived(sablier.partage?.stats ?? [])
  const trophees = $derived(sablier.partage?.trophies ?? [])
  const badges = $derived(sablier.partage?.badges ?? [])
  const groupes = $derived(GROUPES.map((g) => ({ ...g, stats: stats.filter((s) => s.domain === g.domaine) })).filter((g) => g.stats.length))
  const rienChoisi = $derived(![...stats, ...trophees, ...badges].some((x) => x.shared))
  const montrees = $derived(new Set([...(apercu?.month ?? []), ...(apercu?.total ?? [])].map((v) => v.key).concat(apercu?.first_day ? ['usage.first_day'] : [])))
  const sansValeur = $derived(apercu ? stats.filter((s) => s.shared && !montrees.has(s.key)).map((s) => s.label) : [])
  const choisi = (cle: string, partage: boolean) => envois[cle] ?? partage

  async function regler(cle: string, choix: ChoixPartage, valeur: boolean, champ?: HTMLInputElement) {
    if (cle in envois) return
    envois[cle] = valeur
    try {
      await sablier.partager(choix)
      version++
    } catch (e) {
      if (champ) champ.checked = !valeur
      notify.error(e, 'Le réglage n’a pas pu être enregistré')
    } finally {
      delete envois[cle]
    }
  }

  completerEntete(() => ({ action: sablier.partage ? ajouter : undefined }))
</script>

{#snippet ajouter()}<Bouton icone="plus" onclick={() => (ouverte = true)}>Ajouter une stat</Bouton>{/snippet}

<div class="film-page sab" use:garderPlace>
  <div class="sab-page">
    {#if !sablier.partage}
      <Attente titre="Les stats ne s’affichent pas" erreur={sablier.erreurPartage} reessayer={() => sablier.chargerPartage()} texte="Lecture des réglages…" />
    {:else}
      <section class="sab-sec" aria-label="Mon profil vu par les autres">
        <div class="sab-col">
          <h2 class="sab-h2">Mon profil, vu par les autres</h2>
          <p class="sab-note">Tout est privé par défaut. Ce que tu ajoutes apparaît sur ton profil, pour le mois en cours et le total, aux personnes qui peuvent déjà l’ouvrir.</p>
        </div>
        <div class="sab-card sab-apercu">
          {#if m && moi}
            <div class="sab-ligne sab-ligne--fixe"><m.Avatar pseudo={moi.pseudo} userId={moi.id} /><p class="sab-h3">{moi.nom}</p></div>
            <SablierProfil id={moi.id} {version} onlu={(p) => (apercu = p)} />
          {/if}
          {#if apercu === null}
            <Alerte ton="danger">Impossible de relire ton profil.{#snippet action()}<Bouton variante="lien" compact onclick={() => version++}>Réessayer</Bouton>{/snippet}</Alerte>
          {:else if apercu && rienChoisi}
            <p class="sab-note sab-apercu-vide">Pour l’instant, les autres ne voient aucune de tes stats. Touche « Ajouter une stat » pour en montrer une.</p>
          {/if}
          {#if sansValeur.length}<p class="sab-note">Choisi, mais encore rien à montrer : {sansValeur.join(', ')}.</p>{/if}
        </div>
        <p class="sab-note">Les records datés (plus longue session, journée la plus bavarde…), les vitesses, le détail par salon et par plateforme ne peuvent pas être rendus publics.</p>
      </section>
      <SablierDonnees />
    {/if}
  </div>
</div>

{#if ouverte && sablier.partage}
  <Modal title="Ce que les autres voient" wide onclose={() => (ouverte = false)}>
    <div class="sab sab-choix">
      <p class="sab-note">Touche ce que tu veux montrer sur ton profil. Touche encore pour le retirer.</p>
      {#each groupes as g (g.domaine)}
        <section class="sab-col" data-groupe={g.domaine} aria-label={g.titre}>
          <h3 class="sab-h3">{g.titre}</h3>
          {#if g.note}<p class="sab-note">{g.note}</p>{/if}
          <div class="sab-ligne">
            {#each g.stats as s (s.key)}
              <Puce contour actif={choisi(s.key, s.shared)} onclick={() => void regler(s.key, { stats: { [s.key]: !s.shared } }, !s.shared)}>{s.label}</Puce>
            {/each}
          </div>
        </section>
      {/each}
      <section class="sab-col" aria-label="Trophées">
        <h3 class="sab-h3">Trophées</h3>
        {#if trophees.length}
          <div class="sab-medailles">
            {#each trophees as t (t.id)}
              <button type="button" class="sab-gagne sab-choisir" aria-pressed={choisi(`t${t.id}`, t.shared)} onclick={() => void regler(`t${t.id}`, { trophies: { [t.id]: !t.shared } }, !t.shared)}>
                <SablierMedaille icone={t.icon} taille="g" etat={choisi(`t${t.id}`, t.shared) ? 'acquis' : 'cours'} />
                <span>{t.name}</span>
              </button>
            {/each}
          </div>
        {:else}
          <p class="sab-note">Aucun trophée débloqué pour l’instant.</p>
        {/if}
      </section>
      {#if sablier.partage.badges}
        <section class="sab-col" aria-label="Badges d’Entracte">
          <h3 class="sab-h3">Badges d’Entracte</h3>
          <p class="sab-note">{badges.length ? 'Vus seulement par qui a aussi accès à Entracte.' : 'Aucun badge pour l’instant : termine un film, une saison ou une série dans Entracte.'}</p>
          {#each tousBadges ? badges : badges.slice(0, APERCU) as b (b.key)}
            <Interrupteur class="sab-reg" role="switch" aria-label="Afficher sur mon profil" checked={choisi(b.key, b.shared)} onchange={(coche, champ) => void regler(b.key, { badges: { [b.key]: coche } }, coche, champ)}>
              {#snippet avant()}<LigneBadge badge={b} />{/snippet}
            </Interrupteur>
          {/each}
          {#if badges.length > APERCU && !tousBadges}
            <div class="sab-ligne"><Bouton variante="contour" compact onclick={() => (tousBadges = true)}>Les {badges.length - APERCU} autres</Bouton></div>
          {/if}
        </section>
      {/if}
    </div>
    {#snippet pied()}<Bouton onclick={() => (ouverte = false)}>Terminé</Bouton>{/snippet}
  </Modal>
{/if}

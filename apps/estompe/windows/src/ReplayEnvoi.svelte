<script lang="ts">
  import { Alerte, Bouton, Modal, Progression } from '@plbls/ui-svelte'
  import { onDestroy, untrack } from 'svelte'
  import ChoixDestinataire from '../../../../web/estompe/src/components/ChoixDestinataire.svelte'
  import { ApiError } from '../../../../web/estompe/src/lib/api'
  import { conversationAvec, personnesProposees, salonsProposes, type Destinataire } from '../../../../web/estompe/src/lib/destinataires'
  import { router } from '../../../../web/estompe/src/lib/route.svelte'
  import { app } from '../../../../web/estompe/src/lib/store.svelte'
  import { messageOf, notify } from '../../../../web/estompe/src/lib/ui'
  import { ouvrirEditeur } from './montage.svelte'
  import { avecVoix, decisionEnvoi, taille, type Clip } from './replay'
  import { envoiArrete, envoyerClip, nouvelEnvoi, proposerEnvoi, replay, texteErreur, TropGros, type AEnvoyer } from './replay.svelte'

  let { envoi, onclose }: { envoi: AEnvoyer; onclose: () => void } = $props()

  const demande = untrack(() => envoi)
  const id = nouvelEnvoi()
  let choix = $state<string[]>([])
  let leger = $state(false)
  let etape = $state<'' | 'export' | 'envoi'>('')
  let erreur = $state('')
  let pret = $state.raw<Clip>()
  let monte = true
  onDestroy(() => (monte = false))

  const clip = $derived(pret ?? demande.clip)
  const modeDe = (c: Clip) => (leger ? 'leger' : decisionEnvoi(c, app.limits.video))
  const mode = $derived(clip && modeDe(clip))
  const voix = $derived(clip ? avecVoix(clip) : demande.voix)
  const gens = $derived([...personnesProposees(), ...salonsProposes(['send_messages', 'attach_files'])])
  const cible = $derived(gens.find((d) => d.cle === choix[0]))
  const travail = $derived(replay.travaux.find((t) => t.id === id))
  const versCible = (d: Destinataire) => (d.personne ? `à ${d.nom}` : `dans ${d.nom}`)
  const TROP_LONG = $derived(`Même en copie plus légère, il dépasserait la limite d’envoi (${taille(app.limits.video)}).`)

  function rater(e: unknown, c: Clip) {
    if (envoiArrete(e)) {
      if (monte) erreur = ''
      return notify.info('Envoi arrêté : le clip n’est pas parti.')
    }
    if (e instanceof TropGros && !leger) leger = true
    const raison = e instanceof TropGros ? 'Le clip dépasse la limite d’envoi.' : e instanceof TypeError || (e instanceof ApiError && e.status === 0) ? 'Envoi impossible : vérifie ta connexion, puis appuie de nouveau sur « Envoyer ».' : e instanceof ApiError ? messageOf(e, 'Envoi impossible pour le moment. Réessaie dans quelques minutes.') : texteErreur(e)
    if (monte) erreur = raison
    else notify.fail(`« ${demande.nom} » n’a pas été envoyé. ${raison}`, { label: 'Reprendre', run: () => proposerEnvoi({ nom: demande.nom, clip: c }) })
  }

  async function envoyer() {
    const d = cible
    if (!d || mode === 'refus' || etape) return
    erreur = ''
    let c = clip
    if (!c && demande.apres) {
      etape = 'export'
      try { c = pret = await demande.apres() } catch { etape = ''; if (monte) onclose(); return }
    }
    if (!c) return
    const m = modeDe(c)
    if (m === 'refus') { etape = ''; if (!monte) notify.fail(`« ${demande.nom} » est trop long pour être envoyé. ${TROP_LONG}`); return }
    etape = 'envoi'
    try {
      const { key, href } = await conversationAvec(d)
      await envoyerClip(id, c, key, versCible(d), m)
      notify.ok(`Clip envoyé ${versCible(d)}.`, { label: 'Voir la conversation', run: () => router.go(href) })
      if (monte) onclose()
    } catch (e) { rater(e, c) } finally { etape = '' }
  }
</script>

<Modal title="Envoyer le clip" {onclose}>
  <div class="re">
    <p class="re-clip"><strong class="v-ell">{demande.nom}</strong>{#if clip}<span class="v-note">{taille(clip.tailleOctets)}</span>{/if}</p>
    {#if mode === 'refus'}
      <Alerte ton="danger" titre="Ce clip est trop long pour être envoyé">{TROP_LONG} Raccourcis-le pour n’en garder que le meilleur.</Alerte>
    {:else}
      {#if voix}<Alerte icone="mic">Ta voix et le son du jeu sont dans ce clip. Pour l’enlever, {clip ? 'ouvre « Raccourcir »' : 'annule l’export'} et coupe le micro.</Alerte>{/if}
      {#if mode === 'leger'}<Alerte titre="Ce clip dépasse la limite d’envoi ({taille(app.limits.video)})">Une copie plus légère part à sa place, un peu moins nette. Ton clip ne change pas.</Alerte>{/if}
      <ChoixDestinataire label="Envoyer à" placeholder="Une personne, un salon…" {gens} bind:choix desactive={!!etape} vide="Personne ni salon où envoyer un fichier." introuvable="Personne ni salon à ce nom." />
      {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
      {#if etape}
        <div class="re-suivi">
          <span>{etape === 'export' ? 'L’envoi partira à la fin de l’export.' : travail?.pct === undefined ? 'Préparation du clip…' : `Envoi ${cible ? versCible(cible) : ''}, ${travail.pct} %`}</span>
          {#if etape === 'envoi'}<Progression label="Envoi du clip" valeur={travail?.pct ?? 0} indetermine={travail?.pct === undefined} />{/if}
          <span class="v-note" role="status">Tu peux fermer cette fenêtre : l’envoi continue.</span>
        </div>
      {/if}
    {/if}
  </div>
  {#snippet pied()}
    <Bouton variante="contour" onclick={onclose}>{mode === 'refus' || etape ? 'Fermer' : 'Annuler'}</Bouton>
    {#if mode === 'refus'}<Bouton icone="ciseaux" onclick={() => { onclose(); if (clip) void ouvrirEditeur(clip) }}>Raccourcir</Bouton>
    {:else if travail}<Bouton variante="contour" onclick={travail.annuler}>Arrêter</Bouton>
    {:else}<Bouton icone="envoi" disabled={!cible || !!etape} onclick={envoyer}>Envoyer{cible ? ` ${versCible(cible)}` : ''}</Bouton>{/if}
  {/snippet}
</Modal>

<style>
  .re { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  .re-clip { display: flex; align-items: baseline; gap: 10px; margin: 0; }
  .re :global(.v-alert) { margin: 0; }
  .re-suivi { display: flex; flex-direction: column; gap: 6px; font-size: 14px; }
</style>

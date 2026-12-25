<script lang="ts">
  import { Alerte, Bouton, BoutonIcone, Icon, Interrupteur, Modal, Progression, Segments } from '@plbls/ui-svelte'
  import SaisieTouche from '../../../../web/estompe/src/components/SaisieTouche.svelte'
  import { notify } from '../../../../web/estompe/src/lib/ui'
  import { invoke } from '../../crates/core/ts/tauri'
  import { changerDossier, choisirDossier } from './montage.svelte'
  import { checkGlobalPtt } from './ptt-global.svelte'
  import {
    ajouterJeu, CADENCES, CODECS, DUREE_MAX_S, DUREE_MIN_S, dureeTampon, jeuxProposes, nomDossier, nomExecutable, nomJeu, partUtilisee, phraseEtat, PLACE_BIENTOT, QUALITES, QUOTA_MIN_GO, raccourciPris, RESOLUTIONS, taille, type Fenetre,
  } from './replay'
  import { chargerClips, chargerMateriel, ouvrirDossier, regler, replay, texteErreur } from './replay.svelte'

  void chargerMateriel()
  void chargerClips()

  const r = $derived(replay.reglages)
  const o = $derived(replay.options)
  const pret = $derived(!!replay.dispo?.disponible)
  const dureeMax = $derived(Math.max(DUREE_MIN_S, Math.min(DUREE_MAX_S, o?.dureeMaxS ?? DUREE_MAX_S)))
  const tourne = $derived(replay.etat.etat === 'arme' || replay.etat.etat === 'pause')
  const resolutions = $derived(RESOLUTIONS.map(([valeur, label]) => { const x = o?.resolutions.find((y) => y.id === valeur); return { valeur, label, desactive: x?.disponible === false, titre: x?.disponible === false ? (x.raison ?? 'Ton PC ne va pas jusque-là.') : undefined } }))
  const cadences = $derived(CADENCES.map((valeur) => { const x = o?.cadences.find((y) => y.ips === valeur); return { valeur, label: String(valeur), desactive: x?.disponible === false, titre: x?.disponible === false ? (x.raison ?? 'Ton PC ne va pas jusque-là.') : undefined } }))
  const horsPortee = $derived([...resolutions.filter((x) => x.valeur === r.resolution), ...cadences.filter((x) => x.valeur === r.ips)].filter((x) => x.desactive).map((x) => x.titre!))
  let dureeTiree = $state<number | null>(null)
  const duree = $derived(Math.min(dureeTiree ?? r.dureeS, dureeMax))
  let details = $state(false)

  let choixJeu = $state<'ajout' | 'ecart' | null>(null)
  let fenetres = $state.raw<Fenetre[] | null>(null)
  const proposes = $derived(jeuxProposes(fenetres ?? [], replay.clips, choixJeu === 'ajout' ? r.jeuxAjoutes : r.jeuxExclus, choixJeu === 'ajout'))
  const viserPremier = (n: HTMLElement) => n.querySelector('button')?.focus()
  async function ouvrirChoix(genre: 'ajout' | 'ecart') {
    choixJeu = genre
    fenetres = null
    fenetres = (await invoke<Fenetre[] | null>('replay_fenetres').catch((e) => { notify.fail(texteErreur(e)); return null })) ?? []
  }
  function retenir(valeur: string) {
    if (choixJeu === 'ajout') regler({ jeuxAjoutes: ajouterJeu(r.jeuxAjoutes, valeur) })
    else regler({ jeuxExclus: ajouterJeu(r.jeuxExclus, valeur) })
    choixJeu = null
  }
  async function parcourir() {
    const chemin = await invoke<string | null>('replay_choisir_executable').catch((e) => { notify.fail(texteErreur(e)); return null })
    if (chemin) retenir(choixJeu === 'ajout' ? chemin : nomExecutable(chemin))
  }
  function reglerPlace(champ: HTMLInputElement) {
    const n = Math.round(Number(champ.value))
    if (champ.value.trim() && n >= QUOTA_MIN_GO) regler({ quotaGo: n })
    champ.value = String(r.quotaGo)
  }
</script>

{#snippet jeux(genre: 'ajout' | 'ecart', titre: string, bouton: string, vide: string, liste: string[], retirer: (x: string) => void)}
  <div class="p-ligne">
    <strong class="p-grow">{titre}</strong>
    <Bouton variante="contour" compact icone="plus" onclick={() => void ouvrirChoix(genre)}>{bouton}</Bouton>
  </div>
  {#each liste as x (x)}
    <div class="rp-jeu">
      <span class="p-grow v-ell" title={genre === 'ajout' ? x : undefined}>{nomJeu(x)}</span>
      <BoutonIcone icone="x" label="Retirer {nomJeu(x)} de la liste" titre="Retirer de la liste" tailleIcone={16} onclick={() => retirer(x)} />
    </div>
  {:else}<p class="v-note rp-note">{vide}</p>{/each}
{/snippet}

<section class="p-section">
  <h3 class="p-sec">Activation</h3>
  <p class="v-note">Plbls retient les dernières secondes de ta partie et les garde en clip quand tu appuies sur ton raccourci. Rien n’est écrit sur ton disque avant, et aucun clip ne quitte ton PC sans que tu l’envoies.</p>
  {#if replay.dispo && !pret}
    <Alerte ton="danger" titre="Ton PC ne peut pas enregistrer de clips.">Il faut une carte graphique capable d’enregistrer pendant que tu joues : sans elle, ton jeu ralentirait trop.</Alerte>
  {/if}
  <div class="p-carte">
    <Interrupteur checked={r.actif} disabled={!pret && !r.actif} onchange={(coche) => regler({ actif: coche })} aria-describedby="rp-etat">Activer les clips</Interrupteur>
    <p class="v-note rp-note" id="rp-etat" role="status">{replay.dispo ? phraseEtat(replay.etat, r) : 'Un instant, Plbls regarde ce que ton PC sait faire…'}</p>
    <SaisieTouche label="Raccourci" valeur={r.raccourci} note="Il marche pendant que tu joues. Deux appuis rapprochés donnent deux clips." verifier={checkGlobalPtt} onchoisir={(raccourci) => regler({ raccourci })} />
    {#if r.actif && replay.raccourciRefuse}<Alerte ton="danger">{raccourciPris(r.raccourci)} Appuie sur « Changer » pour choisir un autre raccourci.</Alerte>{/if}
  </div>
</section>

{#if pret}
  <section class="p-section">
    <h3 class="p-sec">Vidéo</h3>
    {#if tourne}<Alerte ton="attention">Ta partie est en cours : changer un de ces réglages, ou le micro, efface ce qui était retenu jusque-là.</Alerte>{/if}
    <div class="p-carte">
      <div class="p-ligne"><span class="p-grow">Résolution</span><Segments mode="radios" label="Résolution" options={resolutions} valeur={r.resolution} onchange={(resolution) => regler({ resolution })} /></div>
      <div class="p-ligne"><span class="p-grow">Images par seconde</span><Segments mode="radios" label="Images par seconde" options={cadences} valeur={r.ips} onchange={(ips) => regler({ ips })} /></div>
      {#if horsPortee.length}<p class="v-note rp-note" role="status">{horsPortee.join(' ')} Plbls prend le réglage le plus proche.</p>{/if}
      <div class="p-ligne"><span class="p-grow">Qualité</span><Segments mode="radios" label="Qualité" options={QUALITES.map(([valeur, label]) => ({ valeur, label }))} valeur={r.qualite} onchange={(qualite) => regler({ qualite })} /></div>
      <div class="p-ligne">
        <label class="p-grow" for="rp-duree">Durée gardée : <span class="v-mono">{dureeTampon(duree)}</span></label>
        <input id="rp-duree" type="range" min={DUREE_MIN_S} max={dureeMax} step="15" value={duree} aria-valuetext={dureeTampon(duree)} oninput={(e) => (dureeTiree = Number(e.currentTarget.value))} onchange={(e) => { regler({ dureeS: Number(e.currentTarget.value) }); dureeTiree = null }} />
      </div>
      {#if dureeMax < DUREE_MAX_S}<p class="v-note rp-note" role="status">Avec ces réglages, {dureeTampon(dureeMax)} au plus.{o?.raisonDuree ? ` ${o.raisonDuree}` : ''}</p>{/if}
      <Interrupteur checked={r.curseur} onchange={(coche) => regler({ curseur: coche })}>Montrer la flèche de la souris dans le clip</Interrupteur>
      <details bind:open={details}>
        <summary>Détails</summary>
        {#if details}
          <p class="v-note rp-note">
            {#if replay.dispo?.encodeur}Encodeur : {replay.dispo.encodeur}. {/if}
            {#if o}Codec : {CODECS[o.codec]}, environ {Math.round(o.debitKbps / 100) / 10} Mbit/s. Mémoire utilisée pendant une partie : environ {taille(o.memoireOctets)}.{#if o.codec === 'hevc'} Une copie en H.264 est faite à l’envoi, pour être lisible partout.{/if}
            {:else if replay.erreurOptions}Limites de la carte graphique illisibles : {replay.erreurOptions}{/if}
          </p>
        {/if}
      </details>
    </div>
  </section>

  <section class="p-section">
    <h3 class="p-sec">Son</h3>
    <div class="p-carte">
      <Interrupteur checked={r.micro} onchange={(coche) => regler({ micro: coche })} aria-describedby="rp-micro">Enregistrer mon micro</Interrupteur>
      <p class="v-note rp-note" id="rp-micro">Une fois allumé, ton micro est enregistré en continu pendant toute ta partie, <strong>même quand tu es muet dans Plbls</strong> ou hors d’un salon vocal. Ta voix est sur un son à part : tu peux la couper avant d’envoyer. Le micro, la réduction de bruit et le volume sont ceux de « Voix et vidéo ». Éteint, le micro n’est jamais ouvert. La voix des autres participants n’est jamais enregistrée.</p>
      {#if r.micro && replay.etat.microParDefaut}<Alerte ton="attention">Windows ne retrouve pas le micro choisi dans « Voix et vidéo » : c’est celui de Windows par défaut qui est enregistré.</Alerte>{/if}
    </div>
  </section>

  <section class="p-section">
    <h3 class="p-sec">Jeux</h3>
    <div class="p-carte">
      <p class="v-note rp-note">Plbls reconnaît tes jeux tout seul, quand ils sont devant les autres fenêtres. Ajoute celui qu’il ne voit pas, ou écarte celui que tu ne veux jamais enregistrer.</p>
      {@render jeux('ajout', 'Jeux ajoutés', 'Ajouter un jeu', 'Aucun jeu ajouté.', r.jeuxAjoutes, (x) => regler({ jeuxAjoutes: r.jeuxAjoutes.filter((y) => y !== x) }))}
      {@render jeux('ecart', 'Jeux écartés', 'Écarter un jeu', 'Aucun jeu écarté.', r.jeuxExclus, (x) => regler({ jeuxExclus: r.jeuxExclus.filter((y) => y !== x) }))}
    </div>
  </section>
{/if}

<section class="p-section">
  <h3 class="p-sec">Dossier et place</h3>
  <div class="p-carte">
    <div class="p-ligne">
      <span class="p-grow">Dossier des clips : <span class="rp-dossier">{nomDossier(r.dossier)}</span></span>
      <Bouton variante="contour" compact onclick={choisirDossier}>Changer…</Bouton>
      {#if r.dossier}<Bouton variante="discret" compact onclick={() => void changerDossier(null)}>Remettre celui du départ</Bouton>{/if}
      <Bouton variante="discret" compact icone="external" onclick={ouvrirDossier}>Ouvrir</Bouton>
    </div>
    <div class="p-ligne">
      <label class="p-grow" for="rp-place">Place maximale (en Go)</label>
      <input id="rp-place" class="plbls-input rp-champ" type="number" min={QUOTA_MIN_GO} step="1" value={r.quotaGo} onchange={(e) => reglerPlace(e.currentTarget)} />
    </div>
    {#if replay.stockage}
      {@const s = replay.stockage}
      <div class="rp-usage">
        <span>{replay.clips.length} clip{replay.clips.length > 1 ? 's' : ''}</span><span>{taille(s.utiliseOctets)} sur {taille(s.quotaOctets)}</span>
        <Progression class="rp-barre" label="Place prise par tes clips" valeur={partUtilisee(s)} seuilDanger={PLACE_BIENTOT / 100} />
      </div>
      {#if s.depasse}<Alerte ton="attention">Plus de place : aucun nouveau clip n’est enregistré. Supprime d’anciens clips dans « Tous les clips », ou augmente la place maximale.</Alerte>{/if}
    {/if}
  </div>
</section>

{#if choixJeu}
  <Modal title={choixJeu === 'ajout' ? 'Ajouter un jeu' : 'Écarter un jeu'} onclose={() => (choixJeu = null)}>
    <p class="v-note rp-aide">{choixJeu === 'ajout' ? 'Lance ton jeu, puis choisis-le ici.' : 'Plbls n’enregistrera plus jamais ce jeu.'}</p>
    {#if proposes.length}
      <ul class="rp-choix" use:viserPremier>
        {#each proposes as j (j.valeur)}
          <li><button onclick={() => retenir(j.valeur)}><Icon name={j.ouvert ? 'ecran' : 'cible'} size={18} /><span class="p-grow v-ell">{j.nom}</span><span class="v-note">{j.ouvert ? 'ouvert' : 'dans tes clips'}</span></button></li>
        {/each}
      </ul>
    {:else}<p class="v-note" role="status">{fenetres ? 'Aucun autre jeu ouvert en ce moment.' : 'Recherche des jeux ouverts…'}</p>{/if}
    {#snippet pied()}<Bouton variante="discret" onclick={parcourir}>Parcourir le disque…</Bouton><Bouton variante="contour" onclick={() => (choixJeu = null)}>Annuler</Bouton>{/snippet}
  </Modal>
{/if}

<style>
  .rp-note { margin: 0; padding: 8px 0; }
  .rp-champ { width: 140px; }
  .rp-dossier { font-weight: 600; overflow-wrap: anywhere; }
  .rp-jeu { display: flex; align-items: center; gap: 10px; min-width: 0; padding: 2px 0; }
  .rp-usage { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 6px 12px; padding: 12px 0; font-size: 14px; }
  .rp-usage :global(.rp-barre) { flex: 1 0 100%; }
  .rp-aide { margin: 0 0 10px; }
  .rp-choix { display: flex; flex-direction: column; gap: 2px; max-height: 45vh; margin: 0; padding: 2px; overflow-y: auto; list-style: none; }
  .rp-choix button { display: flex; align-items: center; gap: 12px; width: 100%; min-height: 44px; padding: 6px 10px; border: 0; border-radius: var(--r-s); background: none; color: inherit; font: inherit; text-align: left; cursor: pointer; }
  .rp-choix button:hover { background: var(--papier-2); }
  .rp-choix button:focus-visible { outline: none; box-shadow: var(--anneau-in); }
  summary { cursor: pointer; font-size: 14.5px; }
  .p-section :global(.v-alert) { margin: 8px 0; }
</style>

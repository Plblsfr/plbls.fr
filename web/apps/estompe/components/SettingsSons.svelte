<script lang="ts">
  import { Icon, Interrupteur, Bouton, Segments, BoutonFichier } from '@plbls/ui-svelte'
  import { prefs } from '../../../socle/lib/prefs.svelte'
  import { app } from '../lib/store.svelte'
  import { notify } from '../../../socle/lib/ui'
  import { choixSon, essayerSon } from '../lib/sons'
  import { EVENEMENTS_SONS, FAMILLES, MAX_SON_PERSO, type ChoixSon, type Famille, type SonVocal } from '../../../socle/lib/sons-catalogue'
  import { soundboard } from '../blocks/soundboard/soundboard.svelte'

  const GROUPES = [
    { id: 'moi', titre: 'Mes actions', note: '' },
    { id: 'salon', titre: 'Le salon', note: '' },
    { id: 'messages', titre: 'Messages', note: "Joué quand « Son à la réception d'une notification » est activé dans l'onglet Notifications." },
  ] as const

  const vocaux = EVENEMENTS_SONS.filter((e) => e.id !== 'message').map((e) => e.id)
  const famille = $derived.by(() => {
    const choix = new Set(vocaux.map(choixSon).filter((c) => c === 'feutre' || c === 'classique'))
    return choix.size === 1 ? ([...choix][0] as Famille) : ('' as Famille)
  })

  function choisir(son: SonVocal, choix: ChoixSon) {
    prefs.sons = { ...prefs.sons, [son]: choix }
    prefs.save()
    essayerSon(son, choix)
  }

  function appliquerFamille(f: Famille) {
    const sons = { ...prefs.sons }
    for (const s of vocaux) if (choixSon(s) === 'feutre' || choixSon(s) === 'classique') sons[s] = f
    prefs.sons = sons
    prefs.save()
    essayerSon('micActive', f)
  }

  function choisirFichier(son: SonVocal) {
    return ([f]: File[]) => {
      if (!f.type.startsWith('audio/') || f.size > MAX_SON_PERSO) return notify.info('Choisis un fichier audio de 150 Ko au plus.')
      const r = new FileReader()
      r.onload = () => {
        prefs.sonsPerso = { ...prefs.sonsPerso, [son]: r.result as string }
        choisir(son, 'perso')
      }
      r.readAsDataURL(f)
    }
  }
</script>

<div class="p-grille">
  <div class="p-col">
    <section class="p-section">
      <h3 class="p-sec">Général</h3>
      <div class="p-carte">
        <Interrupteur bind:checked={prefs.voiceSounds} onchange={() => prefs.save()}>Sons du vocal</Interrupteur>
        {#if app.on('soundboard')}<Interrupteur bind:checked={() => !prefs.soundboardsCoupes, (v) => soundboard.couper(!v)}>Soundboards des salons vocaux</Interrupteur>{/if}
        <div class="p-ligne">
          <label class="p-grow" for="son-volume">Volume des sons : <span class="v-mono">{prefs.soundVolume} %</span></label>
          <input id="son-volume" type="range" min="0" max="100" step="5" bind:value={prefs.soundVolume} onchange={() => { prefs.save(); essayerSon('micActive') }} />
        </div>
        {#if prefs.voiceSounds}
          <div class="p-ligne">
            <span class="p-grow">Style des sons du vocal</span>
            <Segments label="Style des sons du vocal" valeur={famille} options={FAMILLES.map((f) => ({ valeur: f.id, label: f.label }))} onchange={appliquerFamille} />
          </div>
          <Interrupteur bind:checked={prefs.sonsMiensSeuls} onchange={() => prefs.save()}>Seulement mes actions (pas les arrivées, départs et partages des autres)</Interrupteur>
          <Interrupteur bind:checked={prefs.sonsNePasDeranger} onchange={() => prefs.save()}>Aucun son quand mon statut est « Ne pas déranger »</Interrupteur>
        {/if}
      </div>
      <p class="v-note">Les sons des autres ne sont jamais joués quand le casque est coupé. Les fichiers personnels restent sur cet appareil.</p>
    </section>

    {@render groupe(GROUPES[0])}
  </div>

  <div class="p-col">
    {@render groupe(GROUPES[1])}
    {@render groupe(GROUPES[2])}
  </div>
</div>

{#snippet groupe(g: (typeof GROUPES)[number])}
  {#if g.id === 'messages' || prefs.voiceSounds}
    <section class="p-section">
      <h3 class="p-sec">{g.titre}</h3>
      {#if g.note}<p class="v-note">{g.note}</p>{/if}
      <div class="p-carte">
        {#each EVENEMENTS_SONS.filter((e) => e.groupe === g.id) as e (e.id)}
          <div class="p-ligne p-ligne-son">
            <label class="p-grow" for="son-{e.id}">{e.label}</label>
            <select id="son-{e.id}" class="plbls-select" value={choixSon(e.id)} onchange={(ev) => choisir(e.id, ev.currentTarget.value as ChoixSon)}>
              {#each FAMILLES as f (f.id)}<option value={f.id}>{f.label}</option>{/each}
              {#if prefs.sonsPerso[e.id]}<option value="perso">Mon fichier</option>{/if}
              <option value="aucun">Aucun</option>
            </select>
            <span class="row">
              <Bouton variante="contour" compact onclick={() => essayerSon(e.id, choixSon(e.id) === 'aucun' ? 'feutre' : choixSon(e.id))}><Icon name="lecture" size={14} />Écouter</Bouton>
              <BoutonFichier compact accept="audio/*" onfichiers={choisirFichier(e.id)}>Mon fichier…</BoutonFichier>
            </span>
          </div>
        {/each}
      </div>
    </section>
  {/if}
{/snippet}

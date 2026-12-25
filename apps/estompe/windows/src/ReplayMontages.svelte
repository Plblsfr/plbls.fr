<script lang="ts">
  import { Bouton, confirmer, ctx, EtatVide, Icon, BoutonIcone, type MenuItem, menuFrom, saisir } from '@plbls/ui-svelte'
  import { garderPlace } from '../../../../web/estompe/src/lib/place.svelte'
  import { notify } from '../../../../web/estompe/src/lib/ui'
  import { invoke } from '../../crates/core/ts/tauri'
  import type { Projet } from './montage'
  import { chargerProjets, editeur, ouvrirEditeur } from './montage.svelte'
  import { dureeClip, nomDonne, nomExecutable, quand, titreNom } from './replay'
  import { refusNom, replay, texteErreur, urlFichier } from './replay.svelte'

  let sansVignette = $state<Record<string, boolean>>({})
  const vignette = (p: Projet) => replay.clips.find((c) => p.clips.includes(nomExecutable(c.chemin)) && c.vignette && !sansVignette[c.vignette])?.vignette
  const detail = (p: Projet) => [`${p.clips.length} clip${p.clips.length > 1 ? 's' : ''}`, dureeClip(p.dureeS), `modifié ${quand(new Date(p.date)).toLowerCase()}`].join(' · ')

  const renommer = (p: Projet) => saisir({ titre: 'Renommer le montage', action: 'Renommer', saisie: { label: 'Nom du montage', valeur: nomDonne(p.nom), verifier: async (nom) => {
    if (!nom.trim() || nom.trim() === p.nom) return ''
    try { await invoke('montage_renommer', { projet: p.id, nom }) } catch (e) { return refusNom(e) }
    await chargerProjets()
    return ''
  } } })
  async function supprimer(p: Projet) {
    if (!(await confirmer({ titre: 'Supprimer ce montage ?', message: `« ${titreNom(p.nom)} » sera supprimé. Les clips qu’il utilise et les montages déjà exportés restent dans la galerie.`, action: 'Supprimer', destructif: true }))) return
    await invoke('montage_supprimer', { projet: p.id }).then(chargerProjets).catch((e) => notify.fail(texteErreur(e)))
  }
  const menu = (p: Projet): MenuItem[] => [{ label: 'Renommer', run: () => void renommer(p) }, { label: 'Supprimer', danger: true, sep: true, run: () => void supprimer(p) }]
</script>

<div class="rm-page" use:garderPlace>
  {#if editeur.projets.length}
    <ul class="rm-liste">
      {#each editeur.projets as p (p.id)}
        {@const image = vignette(p)}
        <li class="rm-montage" use:ctx={() => menu(p)}>
          <span class="rm-vignette" aria-hidden="true">{#if image}<img src={urlFichier(image)} alt="" loading="lazy" onerror={() => (sansVignette[image] = true)} />{:else}<Icon name="ciseaux" size={22} />{/if}</span>
          <div class="rm-infos">
            <strong class="v-ell" title={titreNom(p.nom)}>{titreNom(p.nom)}</strong>
            <span class="v-note">{detail(p)}</span>
            {#if p.manquants.length}<span class="v-tag att" title={p.manquants.map((m) => titreNom(m)).join(', ')}><Icon name="alerte" size={12} />{p.manquants.length > 1 ? `${p.manquants.length} clips introuvables` : `Clip introuvable : ${titreNom(p.manquants[0])}`}</span>{/if}
          </div>
          <Bouton variante="contour" compact aria-label="Reprendre le montage {titreNom(p.nom)}" onclick={() => void ouvrirEditeur({ projet: p.id, nom: p.nom })}>Reprendre</Bouton>
          <BoutonIcone icone="more" label="Actions du montage {titreNom(p.nom)}" titre="Renommer, supprimer" onclick={(e) => menuFrom(e.currentTarget, menu(p))} />
        </li>
      {/each}
    </ul>
  {:else}
    <EtatVide icone="ciseaux" titre="Aucun montage en cours" texte="Appuie sur « Raccourcir » sous un clip : ton travail est gardé ici au fur et à mesure." />
  {/if}
</div>

<style>
  .rm-page { flex: 1; min-height: 0; overflow: auto; padding: 24px; scrollbar-width: thin; }
  .rm-liste { display: flex; flex-direction: column; gap: 8px; max-width: 880px; margin: 0; padding: 0; list-style: none; }
  .rm-montage { display: flex; align-items: center; gap: 14px; min-width: 0; padding: 10px 12px 10px 10px; border-radius: var(--r-l); background: var(--surface); box-shadow: var(--o1); }
  .rm-vignette { display: grid; flex: none; place-items: center; width: 112px; aspect-ratio: 16 / 9; border-radius: var(--r-s); background: var(--papier-2); color: var(--gris); overflow: hidden; }
  .rm-vignette img { width: 100%; height: 100%; object-fit: cover; }
  .rm-infos { display: flex; flex: 1; flex-direction: column; align-items: flex-start; gap: 2px; min-width: 0; }
  .rm-infos > * { max-width: 100%; }
</style>

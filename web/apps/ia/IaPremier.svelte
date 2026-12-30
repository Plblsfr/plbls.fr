<script lang="ts">
  import { Bouton, Icon, Progression } from '@plbls/ui-svelte'
  import { platform } from '../../socle/lib/platform'
  import { ouvrirModeles } from './actions'
  import { etatInterrompu, fichierLocal, iaConseillee, imageConseillee, taille, tailleConseillee, videoConseillee, type Conseillee, type Piece } from './ia'
  import { ia } from './ia.svelte'
  import IaErreur from './IaErreur.svelte'

  let { genre, question = '', pieces = [], autre }: { genre: 'texte' | 'images' | 'videos'; question?: string; pieces?: Piece[]; autre?: () => void } = $props()

  const FAIRE = { texte: 'commencer', images: 'créer des images', videos: 'créer des vidéos' }
  const SUITE = { texte: 'Ta question partira toute seule.', images: 'Ton image se créera toute seule.', videos: 'Ta vidéo se créera toute seule.' }
  const appareil = platform.id() === 'android' ? 'ce téléphone' : 'cet ordinateur'

  const deja = $derived(ia.modeles.some((m) => m.genre === genre && !m.projecteur))
  const p = $derived(ia.preparation?.genre === genre ? ia.preparation : null)
  const conseil = $derived<Conseillee>(p?.conseil ?? (deja ? { nom: '', fichiers: [] } : genre === 'texte' ? iaConseillee(ia.materiel) : genre === 'images' ? imageConseillee() : videoConseillee()))
  const avance = $derived(ia.avancePreparation)
  const coupe = $derived(ia.interrompus.find((i) => conseil.fichiers.some((f) => i.id === `hf-${fichierLocal(f.telechargement)}`)))
  const attend = $derived(!!question || !!pieces.length)
  const lancer = () => ia.preparer(genre, $state.snapshot(conseil) as Conseillee)
</script>

<div class="ia-premier">
  {#if attend}
    <div class="ia-premier-question">
      {#if pieces.length}<ul class="ia-pieces">{#each pieces as x, i (i)}<li class="v-chip">{#if x.genre === 'image'}<img src={x.contenu} alt="" />{:else}<Icon name="file" size={14} />{/if}<span class="v-ell">{x.nom}</span></li>{/each}</ul>{/if}
      {#if question}<p>{question}</p>{/if}
    </div>
  {/if}
  <p class="ia-premier-texte">
    {#if deja}Il manque un petit fichier pour que l’IA démarre sur {appareil}.
    {:else}Pour {FAIRE[genre]}, Plbls télécharge une IA adaptée à {appareil} ({taille(tailleConseillee(conseil))}).{/if}
    {attend ? SUITE[genre] : 'Ça n’arrive qu’une fois.'}
  </p>
  {#if p?.enCours}
    <div class="ia-premier-avance" role="status">
      <Progression label="Téléchargement de l’IA" valeur={avance?.recu ?? 0} max={avance?.total || 1} indetermine={!avance?.recu} />
      <span class="v-note">{avance?.recu ? `${taille(avance.recu)} sur ${taille(avance.total)}` : 'Préparation…'}. Tu peux faire autre chose pendant ce temps.</span>
    </div>
    <Bouton variante="contour" onclick={() => ia.arreterPreparation()}>Annuler</Bouton>
  {:else if p?.erreur}
    <IaErreur brut={p.erreur} texte={coupe ? etatInterrompu(coupe) : undefined} libelle="Reprendre" reessayer={lancer} />
  {:else}
    {#if coupe}<p class="ia-premier-texte" role="status">{etatInterrompu(coupe)}</p>{/if}
    <div class="ia-premier-boutons">
      <Bouton icone="telecharge" onclick={lancer}>{coupe ? 'Reprendre' : 'Télécharger'}</Bouton>
      {#if !deja}<Bouton variante="lien" onclick={() => (autre ? autre() : ouvrirModeles(genre))}>Choisir un autre modèle</Bouton>{/if}
    </div>
  {/if}
</div>

<style>
  .ia-premier { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; align-items: flex-start; gap: var(--espace-4); width: 100%; max-width: calc(600px + 2 * var(--espace-4)); box-sizing: border-box; margin: 0 auto; padding: clamp(var(--espace-4), 8vh, 72px) var(--espace-4) var(--espace-4); }
  .ia-premier-question { align-self: flex-end; display: flex; flex-direction: column; gap: 8px; max-width: 85%; padding: 10px 14px; border-radius: var(--r-l); background: var(--papier-3); }
  .ia-premier-question p { margin: 0; white-space: pre-wrap; overflow-wrap: anywhere; }
  .ia-premier-texte { margin: 0; font-size: 16px; line-height: 1.5; }
  .ia-premier-avance { display: flex; flex-direction: column; gap: 8px; width: 100%; }
  .ia-premier-boutons { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 16px; }
</style>

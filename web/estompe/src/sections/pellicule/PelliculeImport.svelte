<script lang="ts">
  import { Bouton, Icon, Modal, Progression, octets, pluriel } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import type { Album } from './api'
  import { pellicule } from './pellicule.svelte'

  let { depot = true, album, onclose }: { depot?: boolean; album?: Album; onclose: () => void } = $props()

  const ACCEPTE = 'image/*,video/*,.heic,.heif,.dng,.cr2,.cr3,.nef,.arw,.raf,.rw2,.orf,.mkv'
  let survol = $state(false)
  let ignores = $state(0)
  let fichiers = $state<HTMLInputElement>()
  let dossier = $state<HTMLInputElement>()

  const ajouter = (l: FileList | File[] | null | undefined) => { if (l?.length) ignores += pellicule.importer([...l], album) }

  onMount(() => {
    pellicule.fenetreImport = true
    return () => { pellicule.fenetreImport = false }
  })

  async function deposer(e: DragEvent) {
    e.preventDefault()
    survol = false
    const entrees = [...(e.dataTransfer?.items ?? [])].map((i) => i.webkitGetAsEntry?.()).filter((x): x is FileSystemEntry => !!x)
    if (!entrees.some((x) => x.isDirectory)) return ajouter(e.dataTransfer?.files)
    const tous: File[] = []
    const lire = async (x: FileSystemEntry): Promise<void> => {
      if (x.isFile) tous.push(await new Promise<File>((r, k) => (x as FileSystemFileEntry).file(r, k)))
      else {
        const lecteur = (x as FileSystemDirectoryEntry).createReader()
        for (;;) {
          const lot = await new Promise<FileSystemEntry[]>((r, k) => lecteur.readEntries(r, k))
          if (!lot.length) break
          for (const y of lot) await lire(y)
        }
      }
    }
    for (const x of entrees) await lire(x)
    ajouter(tous)
  }

  const presents = $derived(pellicule.imports.filter((i) => i.suivi.etat === 'present').length)
  const finis = $derived(pellicule.imports.filter((i) => i.suivi.etat === 'fini').length)
  const erreurs = $derived(pellicule.imports.filter((i) => i.suivi.etat === 'erreur'))
  const total = $derived(pellicule.imports.reduce((n, i) => n + i.taille, 0))
  const fait = $derived(pellicule.imports.reduce((n, i) => n + (i.suivi.etat === 'erreur' ? i.taille : i.suivi.etat === 'empreinte' ? 0 : i.suivi.fait), 0))
  const actuel = $derived(pellicule.imports.find((i) => i.suivi.etat === 'empreinte' || i.suivi.etat === 'envoi'))

  const fermer = () => { if (!pellicule.importEnCours) pellicule.nettoyerImports(); onclose() }
</script>

<Modal title={album ? `Importer dans « ${album.name} »` : depot ? 'Importer des photos et des vidéos' : 'Ajouter à Pellicule'} onclose={fermer}>
  {#if depot}<div
    class="pel-depot"
    class:survol
    role="region"
    aria-label="Zone de dépôt"
    ondragover={(e) => { e.preventDefault(); survol = true }}
    ondragleave={() => (survol = false)}
    ondrop={deposer}
  >
    <Icon name="envoie" size={28} />
    <p>Glisse ici des photos, des vidéos ou un dossier entier.</p>
    <p class="v-note">Les originaux sont gardés tels quels (HEIC, RAW, vidéos). Ce qui est déjà dans Pellicule n’est pas renvoyé.</p>
    <div class="pel-depot-actions">
      <Bouton compact onclick={() => fichiers?.click()}>Choisir des fichiers</Bouton>
      <Bouton variante="contour" compact onclick={() => dossier?.click()}>Choisir un dossier</Bouton>
    </div>
    <input bind:this={fichiers} type="file" multiple accept={ACCEPTE} hidden onchange={(e) => { ajouter(e.currentTarget.files); e.currentTarget.value = '' }} />
    <input bind:this={dossier} type="file" webkitdirectory hidden onchange={(e) => { ajouter(e.currentTarget.files); e.currentTarget.value = '' }} />
  </div>{/if}

  {#if pellicule.imports.length}
    <div class="pel-import-etat" role="status">
      <Progression label="Avancement de l’import" valeur={fait} max={total || 1} texte={`${octets(fait)} sur ${octets(total)}`} />
      <p>
        {pluriel(finis, 'ajouté')} sur {pellicule.imports.length}{presents ? ` · ${presents} déjà présent${presents > 1 ? 's' : ''}` : ''}{erreurs.length ? ` · ${pluriel(erreurs.length, 'échec')}` : ''}
      </p>
      {#if actuel}<p class="v-note v-ell">{actuel.suivi.etat === 'empreinte' ? 'Vérification' : 'Envoi'} de {actuel.nom}</p>{/if}
    </div>
    {#if erreurs.length}
      <ul class="pel-import-erreurs">
        {#each erreurs as x (x.cle)}<li><strong class="v-ell">{x.nom}</strong><span>{x.suivi.erreur}</span></li>{/each}
      </ul>
    {/if}
  {/if}
  {#if ignores}<p class="v-note">{pluriel(ignores, 'fichier ignoré', 'fichiers ignorés')} : ni photo ni vidéo.</p>{/if}

  {#snippet pied()}
    <Bouton variante="contour" onclick={fermer}>{pellicule.importEnCours ? 'Continuer en arrière-plan' : 'Fermer'}</Bouton>
  {/snippet}
</Modal>

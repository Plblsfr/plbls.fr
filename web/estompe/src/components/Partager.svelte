<script lang="ts" module>
  export type Cible = { account: string; name?: string } | { email: string }
  export interface Partage<R> { id: string; account?: string | null; name?: string; email: string; role: R }
  export interface Resultat { erreur?: string; compte?: string | null }
</script>

<script lang="ts" generics="R extends string">
  import { tick } from 'svelte'
  import { Alerte, Attente, Bouton, BoutonIcone, Modal } from '@plbls/ui-svelte'
  import { envoyerA, personnesProposees, type Destinataire } from '../lib/destinataires'
  import { router } from '../lib/route.svelte'
  import { app } from '../lib/store.svelte'
  import { notify } from '../lib/ui'
  import ChoixDestinataire from './ChoixDestinataire.svelte'
  import PersonneCompte from './PersonneCompte.svelte'

  let { nom, explication, droits, partages, erreur: panne = '', contenu, partager, retirer, relire, onclose }: {
    nom: string
    explication: string
    droits: { valeur: R; label: string }[]
    partages: Partage<R>[] | null
    erreur?: string
    contenu: string
    partager: (qui: Cible, droit: R) => Promise<Resultat>
    retirer: (id: string) => Promise<string | null>
    relire?: () => unknown
    onclose: () => void
  } = $props()

  let choix = $state<string[]>([])
  // svelte-ignore state_referenced_locally
  let droit = $state<R>(droits[0].valeur)
  let recherche = $state('')
  let adresse = $state('')
  let parAdresse = $state(false)
  let occupe = $state(false)
  let erreur = $state('')
  let fait = $state.raw<{ texte: string; href?: string } | null>(null)

  const gens = $derived(personnesProposees()
    .filter((d) => d.compte && !partages?.some((p) => p.account === d.compte))
    .map((d) => ({ ...d, groupe: undefined })))
  const choisi = $derived(gens.find((d) => d.cle === choix[0]))
  const adresseEntiere = $derived(/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(adresse.trim()))
  const pret = $derived(parAdresse ? adresseEntiere : !!choisi)
  const nomDe = (p: Partage<R>) => app.nomDuCompte(p.account, p.name || p.email)

  async function prevenir(d: Destinataire): Promise<{ texte: string; href?: string }> {
    try {
      return { texte: `Partagé avec ${d.nom}, qui a reçu un message.`, href: await envoyerA(d, contenu) }
    } catch {
      return { texte: `Partagé avec ${d.nom}, mais le message pour le lui dire n’a pas pu partir.` }
    }
  }

  async function ajouter(e: SubmitEvent) {
    e.preventDefault()
    const formulaire = e.currentTarget as HTMLFormElement
    if (!pret || occupe) return
    occupe = true
    erreur = ''
    fait = null
    const d = parAdresse ? undefined : choisi
    try {
      const r = await partager(d ? { account: d.compte!, name: d.nom } : { email: adresse.trim().toLowerCase() }, droit)
      if (r.erreur) { erreur = r.erreur; return }
      const personne = d ?? personnesProposees().find((x) => x.compte && x.compte === r.compte)
      fait = personne ? await prevenir(personne) : { texte: `Partagé avec ${adresse.trim()}. Dis-le-lui : cette personne n’est pas dans tes serveurs.` }
      choix = []
      recherche = ''
      adresse = ''
      parAdresse = false
    } finally {
      occupe = false
      await tick()
      formulaire.querySelector('input')?.focus()
    }
  }

  async function changer(p: Partage<R>, r: R) {
    fait = null
    erreur = (await partager(p.account ? { account: p.account } : { email: p.email }, r)).erreur ?? ''
  }

  async function enlever(p: Partage<R>) {
    fait = null
    erreur = (await retirer(p.id)) ?? ''
    if (!erreur) notify.annulable(`${nomDe(p)} n’a plus accès.`, async () => {
      const r = await partager(p.account ? { account: p.account, name: p.name } : { email: p.email }, p.role)
      if (r.erreur) notify.fail(r.erreur)
    })
  }
</script>

<Modal title="Partager « {nom} »" {onclose}>
  <div class="partager">
    {#if fait}
      <Alerte ton="ok">{fait.texte}{#snippet action()}{#if fait?.href}<Bouton variante="lien" compact onclick={() => { const h = fait!.href!; onclose(); router.go(h) }}>Voir la conversation</Bouton>{/if}{/snippet}</Alerte>
    {/if}
    {#if erreur}<Alerte ton="danger">{erreur}</Alerte>{/if}
    <form class="partager-form" onsubmit={ajouter}>
      <p class="v-note">{explication}</p>
      {#if parAdresse}
        <div class="plbls-field">
          <label class="plbls-field__label" for="partager-adresse">Adresse e-mail de son compte plbls.fr</label>
          <input id="partager-adresse" class="plbls-input" type="email" autocomplete="off" bind:value={adresse} />
        </div>
      {:else}
        <ChoixDestinataire label="Partager avec" {gens} bind:choix bind:recherche desactive={occupe} vide="Personne à qui partager pour l’instant." />
      {/if}
      <button type="button" class="partager-autre" onclick={() => { parAdresse = !parAdresse; erreur = '' }}>{parAdresse ? 'Choisir dans mes serveurs' : 'Quelqu’un hors de tes serveurs ?'}</button>
      <div class="partager-pied">
        <select class="plbls-select" aria-label="Droit" bind:value={droit}>{#each droits as d (d.valeur)}<option value={d.valeur}>{d.label}</option>{/each}</select>
        <Bouton type="submit" disabled={!pret} {occupe}>{choisi && !parAdresse ? `Partager avec ${choisi.nom}` : 'Partager'}</Bouton>
      </div>
    </form>
    {#if !partages}
      <Attente texte="Lecture des partages…" erreur={panne} reessayer={() => relire?.()} />
    {:else if partages.length}
      <ul class="partager-gens" aria-label="Personnes ayant accès">
        {#each partages as p (p.id)}
          <li>
            <span class="partager-qui"><PersonneCompte sub={p.account} nom={p.name || p.email} /></span>
            <span class="partager-droit">
              <select class="plbls-select" aria-label="Droit de {nomDe(p)}" value={p.role} onchange={(e) => void changer(p, e.currentTarget.value as R)}>{#each droits as d (d.valeur)}<option value={d.valeur}>{d.label}</option>{/each}</select>
              <BoutonIcone icone="x" label="Retirer l’accès de {nomDe(p)}" titre="Retirer l’accès" tailleIcone={16} onclick={() => void enlever(p)} />
            </span>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
  {#snippet pied()}<Bouton variante="contour" onclick={onclose}>Fermer</Bouton>{/snippet}
</Modal>

<style>
  .partager, .partager-form { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
  .partager p { margin: 0; }
  .partager-autre { align-self: flex-start; min-height: 32px; padding: 0; border: 0; background: none; color: var(--gris); font: inherit; font-size: 14px; text-decoration: underline; cursor: pointer; }
  .partager-autre:focus-visible { outline: none; border-radius: var(--r-xs); box-shadow: var(--anneau); }
  .partager-pied { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 8px; }
  .partager-pied .plbls-select { flex: 1 1 140px; width: auto; }
  .partager-pied :global(.plbls-button) { max-width: 100%; }
  .partager-gens { display: flex; flex-direction: column; margin: 0; padding: 0; border-top: 1px solid var(--trait); list-style: none; }
  .partager-gens li { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; min-height: 52px; border-bottom: 1px solid var(--trait); }
  .partager-qui { flex: 1 1 80px; min-width: 0; }
  .partager-droit { display: flex; flex: none; align-items: center; gap: 8px; }
  .partager-gens .plbls-select { width: auto; }
  @media (pointer: coarse) { .partager-autre { min-height: 44px; } }
</style>

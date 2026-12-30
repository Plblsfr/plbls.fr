<script lang="ts">
  import { Attente, Bouton, BoutonFichier, ChampRecherche, Icon, confirmer } from '@plbls/ui-svelte'
  import { onMount, tick, untrack, type Snippet } from 'svelte'
  import { fermableParRetour } from '../../socle/lib/retour'
  import { router } from '../../socle/lib/route.svelte'
  import { hrefTirelire } from './vues'
  import { TIRELIRE_URL, type Liaison } from './api'
  import { aReconnecter, ETATS, filtrer, ibanCourt, RETOURS, type Retour } from './banque'
  import { dateCourte, instant, pluriel } from './formats'
  import { tirelire } from './tirelire.svelte'
  import TirelireLecture from './TirelireLecture.svelte'

  let { retour = null, secondaire = false, fichier }: { retour?: Retour | null; secondaire?: boolean; fichier?: Snippet } = $props()

  let choix = $state(false)
  let recherche = $state('')
  let champ = $state<HTMLInputElement>()
  let lanceur = $state<HTMLButtonElement>()
  let suppression = $state<number | null>(null)
  $effect(() => { if (choix) return fermableParRetour(annulerChoix) })
  const liaisons = $derived(tirelire.liaisons)
  const liens = $derived(liaisons?.links ?? [])
  const liste = $derived(filtrer(tirelire.banques ?? [], recherche))
  const aRefaire = $derived(liens.some(aReconnecter))
  let revenue = $state<Retour | null>(null)
  const message = $derived(revenue ? RETOURS[revenue] : null)

  async function ouvrirChoix() {
    choix = true
    void tirelire.chargerBanques()
    await tick()
    champ?.focus()
  }

  async function annulerChoix() {
    choix = false
    recherche = ''
    await tick()
    lanceur?.focus()
  }

  function echapper(e: KeyboardEvent) {
    if (e.key !== 'Escape' || !choix) return
    e.preventDefault()
    void annulerChoix()
  }

  async function supprimer(l: Liaison) {
    const ok = await confirmer({
      titre: `Délier ${l.bank} ?`,
      message: 'Tirelire arrête de lire tes opérations et ferme l’accès à ta banque. Celles déjà lues restent.',
      action: 'Délier',
      destructif: true,
    })
    if (!ok) return
    suppression = l.id
    try { await tirelire.delier(l.id) } finally { suppression = null }
  }

  onMount(() => {
    if (retour !== 'liee') void tirelire.chargerLiaisons()
  })

  $effect(() => {
    if (!retour) return
    revenue = retour
    router.remplacer(hrefTirelire('import'))
    if (revenue === 'liee') void untrack(() => tirelire.surveiller())
  })
</script>

<svelte:window onpageshow={() => (tirelire.ouverture = null)} />

{#snippet messages()}
  {#if message}<p class={message.ok ? 'tir-note' : 'tir-alerte'} role="status">{#if !message.ok}<Icon name="alerte" size={18} />{/if}{message.texte}</p>{/if}
  {#if tirelire.erreurBanque}<p class="tir-alerte" role="alert"><Icon name="alerte" size={18} />{tirelire.erreurBanque}</p>{/if}
  {#if tirelire.ajoutees !== null}<p class="tir-note" role="status">{tirelire.ajoutees ? pluriel(tirelire.ajoutees, 'opération ajoutée', 'opérations ajoutées') : 'Aucune nouvelle opération.'}</p>{/if}
{/snippet}

{#snippet choisirBanque()}
  <div class="tir-choix-banque" role="group" aria-label="Choix de la banque" onkeydowncapture={echapper}>
    <p class="tir-fort">Ta banque</p>
    <ChampRecherche label="Ta banque" placeholder="Rechercher" bind:valeur={recherche} bind:element={champ} />
    {#if !tirelire.banques}
      <Attente texte="Lecture des banques…" erreur={tirelire.erreurBanques} reessayer={() => tirelire.chargerBanques()} />
    {:else if !liste.length}
      <p class="tir-note">Aucune banque ne correspond.</p>
    {:else}
      <ul class="tir-banques" aria-label="Banques disponibles">
        {#each liste as b (b.name)}
          <li><button class="tir-banque" disabled={tirelire.liaison} onclick={() => void tirelire.ouvrirBanque(b.name)}><span>{b.name}{#if tirelire.ouverture === b.name}<span class="tir-note" role="status">Ouverture de ta banque…</span>{/if}</span>{#if b.beta}<span class="tir-etq">à l’essai</span>{/if}<Icon name="droite" size={16} /></button></li>
        {/each}
      </ul>
    {/if}
    <Bouton variante="contour" onclick={() => void annulerChoix()}>Annuler</Bouton>
  </div>
{/snippet}

{#snippet pages()}
  <p class="tir-pied" style:padding="0"><a href="{TIRELIRE_URL}/privacy" target="_blank" rel="noopener noreferrer">Confidentialité</a> · <a href="{TIRELIRE_URL}/terms" target="_blank" rel="noopener noreferrer">Conditions</a></p>
{/snippet}

{#if !liaisons}
  <section class="tir-carte" aria-label="Banque">
    <h2>Banque</h2>
    <Attente texte="Lecture de tes banques…" erreur={tirelire.erreurBanque} reessayer={() => tirelire.chargerLiaisons()} />
  </section>
{:else if liens.length}
  <section class="tir-carte" aria-label="Banque">
    <h2>Banque</h2>
    {@render messages()}
    {#if revenue === 'liee' || liens.some((l) => !l.synced_at)}<TirelireLecture />{/if}
    <ul class="tir-liaisons" aria-label="Banques reliées">
      {#each liens as l (l.id)}
        <li class="tir-liaison">
          <div class="tir-liaison-tete">
            <span class="tir-fort">{l.bank}</span>
            <span class="tir-etq" class:tir-etq--ok={l.state === 'active'} class:tir-etq--danger={l.state !== 'active'}>{ETATS[l.state]}</span>
          </div>
          <span class="tir-note">{l.synced_at ? `À jour au ${instant(l.synced_at)}` : 'Pas encore lue'} · accès jusqu’au {dateCourte(l.valid_until.slice(0, 10))}</span>
          {#if l.accounts.length}
            <ul class="tir-releves">
              {#each l.accounts as c (c.id)}
                <li><div><span class="tir-fort">{c.name || 'Compte'}</span><span class="tir-note">{ibanCourt(c.iban)} · {pluriel(c.operations, 'opération', 'opérations')}</span></div></li>
              {/each}
            </ul>
          {/if}
          <div class="tir-liaison-actions">
            {#if aReconnecter(l)}
              <Bouton disabled={tirelire.liaison} onclick={() => void tirelire.ouvrirBanque(l.bank)}>{tirelire.ouverture === l.bank ? 'Ouverture de ta banque…' : 'Reconnecter'}</Bouton>
            {:else}
              <Bouton variante={aRefaire || secondaire || revenue === 'liee' ? 'contour' : 'plein'} icone="actualise" disabled={tirelire.synchro !== null} onclick={() => void tirelire.synchroniser(l.id)}>{tirelire.synchro === l.id ? 'Mise à jour…' : 'Mettre à jour'}</Bouton>
            {/if}
            <Bouton variante="discret" danger disabled={suppression !== null} onclick={() => void supprimer(l)} aria-label="Délier {l.bank}">Délier</Bouton>
          </div>
        </li>
      {/each}
    </ul>
    {#if liaisons.enabled}
      {#if choix}
        {@render choisirBanque()}
      {:else}
        <Bouton variante="lien" bind:element={lanceur} onclick={() => void ouvrirChoix()}>Relier une autre banque</Bouton>
      {/if}
      <p class="tir-note">En cas de doute, c’est le relevé qui compte.</p>
      {@render pages()}
    {/if}
  </section>
{:else if liaisons.enabled}
  <section class="tir-depart" aria-label="Banque">
    {@render messages()}
    {#if choix}
      {@render choisirBanque()}
    {:else}
      <span class="tir-rond tir-depart-dessin" aria-hidden="true"><Icon name="tirelire" size={26} /></span>
      <h2 class="tir-titre">Ajoute tes dépenses</h2>
      <p class="tir-texte">Tu te connectes chez ta banque, Tirelire ne voit jamais ton mot de passe. Le lien passe par Enable Banking, une entreprise agréée.</p>
      <Bouton bloc bind:element={lanceur} onclick={() => void ouvrirChoix()}>Relier ma banque</Bouton>
      {@render fichier?.()}
      {@render pages()}
    {/if}
  </section>
{/if}

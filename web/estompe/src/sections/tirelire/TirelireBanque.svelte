<script lang="ts">
  import { Icon, Loader, confirmer } from '@plbls/ui-svelte'
  import { onMount, untrack } from 'svelte'
  import { fermableParRetour } from '../../lib/retour'
  import { hrefs, router } from '../../lib/route.svelte'
  import { TIRELIRE_URL, type Liaison } from './api'
  import { aReconnecter, ETATS, filtrer, ibanCourt, ouvrirLien, RETOURS, type Retour } from './banque'
  import { dateCourte, instant, pluriel } from './formats'
  import { tirelire } from './tirelire.svelte'

  let { retour = null }: { retour?: Retour | null } = $props()

  let choix = $state(false)
  let recherche = $state('')
  let suppression = $state<number | null>(null)
  $effect(() => { if (choix) return fermableParRetour(annulerChoix) })
  const liaisons = $derived(tirelire.liaisons)
  const liste = $derived(filtrer(tirelire.banques ?? [], recherche))
  let revenue = $state<Retour | null>(null)
  const message = $derived(revenue ? RETOURS[revenue] : null)

  async function ouvrirChoix() {
    choix = true
    await tirelire.chargerBanques()
  }

  function annulerChoix() {
    choix = false
    recherche = ''
  }

  async function relier(banque: string) {
    const url = await tirelire.lier(banque)
    if (url) ouvrirLien(url)
  }

  async function supprimer(l: Liaison) {
    const ok = await confirmer({
      titre: `Délier ${l.bank} ?`,
      message: 'Tirelire arrête de lire tes opérations et ferme l’accès chez Enable Banking. Les opérations déjà synchronisées restent.',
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
    router.remplacer(hrefs.tirelire('import'))
    if (revenue === 'liee') void untrack(() => tirelire.attendrePremiereSynchro())
  })
</script>

{#if !liaisons}
  {#if tirelire.erreurBanque}
    <section class="tir-carte" aria-label="Banque">
      <h2>Banque</h2>
      <p class="tir-alerte" role="alert"><Icon name="alerte" size={18} />{tirelire.erreurBanque}</p>
      <button class="tir-bouton" onclick={() => void tirelire.chargerLiaisons()}>Réessayer</button>
    </section>
  {:else}
    <Loader />
  {/if}
{:else if liaisons.enabled || liaisons.links.length}
  <section class="tir-carte" aria-label="Banque">
    <h2>Banque</h2>
    {#if message}<p class={message.ok ? 'tir-note' : 'tir-alerte'} role="status">{#if !message.ok}<Icon name="alerte" size={18} />{/if}{message.texte}</p>{/if}
    {#if tirelire.erreurBanque}<p class="tir-alerte" role="alert"><Icon name="alerte" size={18} />{tirelire.erreurBanque}</p>{/if}
    {#if tirelire.ajoutees !== null}<p class="tir-note" role="status">{tirelire.ajoutees ? pluriel(tirelire.ajoutees, 'opération ajoutée', 'opérations ajoutées') : 'Aucune nouvelle opération.'}</p>{/if}

    {#if liaisons.links.length}
      <ul class="tir-liaisons" aria-label="Banques reliées">
        {#each liaisons.links as l (l.id)}
          <li class="tir-liaison">
            <div class="tir-liaison-tete">
              <span class="tir-fort">{l.bank}</span>
              <span class="tir-etq" class:tir-etq--ok={l.state === 'active'} class:tir-etq--danger={l.state !== 'active'}>{ETATS[l.state]}</span>
            </div>
            <span class="tir-note">{l.synced_at ? `Synchronisée le ${instant(l.synced_at)}` : 'Première synchronisation en cours…'} · accès jusqu’au {dateCourte(l.valid_until.slice(0, 10))}</span>
            {#if l.accounts.length}
              <ul class="tir-releves">
                {#each l.accounts as c (c.id)}
                  <li><div><span class="tir-fort">{c.name || 'Compte'}</span><span class="tir-note">{ibanCourt(c.iban)} · {pluriel(c.operations, 'opération', 'opérations')}</span></div></li>
                {/each}
              </ul>
            {/if}
            <div class="tir-liaison-actions">
              {#if aReconnecter(l)}
                <button class="tir-bouton tir-bouton--plein" disabled={tirelire.liaison} onclick={() => void relier(l.bank)}>Reconnecter</button>
              {:else}
                <button class="tir-bouton" disabled={tirelire.synchro !== null} onclick={() => void tirelire.synchroniser(l.id)}><Icon name="actualise" size={16} />{tirelire.synchro === l.id ? 'Synchronisation…' : 'Synchroniser'}</button>
              {/if}
              <button class="tir-ib tir-bouton--danger" disabled={suppression !== null} onclick={() => void supprimer(l)} aria-label="Délier {l.bank}" title="Délier"><Icon name="corbeille" size={18} /></button>
            </div>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="tir-note">Relie ta banque : Tirelire lit tes opérations toutes les 6 heures, en lecture seule, par Enable Banking. Plus besoin d’importer tes relevés.</p>
    {/if}

    {#if liaisons.enabled}
      {#if choix}
        <div class="tir-choix-banque">
          <label class="tir-etiquette" for="tir-banque-recherche">Ta banque</label>
          <input id="tir-banque-recherche" class="tir-champ" type="search" placeholder="Rechercher" autocomplete="off" bind:value={recherche} />
          {#if tirelire.erreurBanques}
            <p class="tir-alerte" role="alert"><Icon name="alerte" size={18} />{tirelire.erreurBanques}</p>
          {:else if !tirelire.banques}
            <Loader />
          {:else if !liste.length}
            <p class="tir-note">Aucune banque ne correspond.</p>
          {:else}
            <ul class="tir-banques" aria-label="Banques disponibles">
              {#each liste as b (b.name)}
                <li><button class="tir-banque" disabled={tirelire.liaison} onclick={() => void relier(b.name)}><span>{b.name}</span>{#if b.beta}<span class="tir-etq">bêta</span>{/if}<Icon name="droite" size={16} /></button></li>
              {/each}
            </ul>
          {/if}
          <button class="tir-bouton" onclick={annulerChoix}>Annuler</button>
        </div>
      {:else}
        <button class="tir-bouton tir-bouton--plein" onclick={() => void ouvrirChoix()}>{liaisons.links.length ? 'Relier une autre banque' : 'Relier ma banque'}</button>
      {/if}
      <p class="tir-note" style:font-size="13px">Tu t’identifies chez ta banque : Tirelire ne voit jamais tes identifiants. Le relevé PDF importé fait foi sur sa période.</p>
      <p class="tir-pied" style:padding="0"><a href="{TIRELIRE_URL}/privacy" target="_blank" rel="noopener noreferrer">Confidentialité</a> · <a href="{TIRELIRE_URL}/terms" target="_blank" rel="noopener noreferrer">Conditions</a></p>
    {/if}
  </section>
{/if}

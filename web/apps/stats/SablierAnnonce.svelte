<script lang="ts">
  import { Modal, Bouton } from '@plbls/ui-svelte'
  import { router } from '../../socle/lib/route.svelte'
  import { hrefStats } from './adresses'
  import { notify } from '../../socle/lib/ui'
  import { deMois, jourLong, valeur } from './formats'
  import SablierMedaille from './SablierMedaille.svelte'
  import { sablier } from './sablier.svelte'
  import { estExploit, textePalier } from './stats'

  let envoi = $state(false)
  const plusieurs = $derived(sablier.annonces.length > 1)
  const trophee = $derived(sablier.annonces[0])
  const recap = $derived(trophee ? null : sablier.recapAnnonce)

  const toutVu = () => void sablier.tropheesVus(sablier.annonces.map((t) => t.id))

  function voirCollection() {
    toutVu()
    router.go(hrefStats('trophees'))
  }

  async function afficher() {
    if (!trophee || envoi) return
    envoi = true
    const { id, name } = trophee
    try {
      await sablier.partager({ trophies: { [id]: true } })
      sablier.annonces = sablier.annonces.map((t) => (t.id === id ? { ...t, shared: true } : t))
      notify.ok(`« ${name} » est affiché sur ton profil.`)
    } catch (e) {
      notify.error(e, 'Le trophée n’a pas pu être affiché sur ton profil')
    } finally {
      envoi = false
    }
  }

  function regarder() {
    if (!recap) return
    const { id } = recap
    sablier.remettreRecap()
    router.go(hrefStats('recaps', id))
  }
</script>

{#if plusieurs}
  <Modal title="{sablier.annonces.length} trophées débloqués" onclose={toutVu}>
    <div class="sab-annonce" data-annonce="trophees">
      <ul class="sab-medailles">
        {#each sablier.annonces as t (t.id)}<li class="sab-gagne"><SablierMedaille icone={t.icon} taille="g" pose /><span>{t.name}</span></li>{/each}
      </ul>
      <p class="sab-note">Ils sont privés tant que tu ne les affiches pas sur ton profil.</p>
      <div class="sab-annonce-actions"><Bouton onclick={voirCollection}>Voir ma collection</Bouton></div>
    </div>
  </Modal>
{:else if trophee}
  {#key trophee.id}
    <Modal title="Trophée débloqué" onclose={toutVu}>
      <div class="sab-annonce" data-annonce="trophee">
        <SablierMedaille icone={trophee.icon} taille="xl" pose />
        <h3 class="sab-h1"><span class="sab-hl sab-hl--pose">{trophee.name}</span></h3>
        {#if !estExploit(trophee)}<div class="sab-pal" role="img" aria-label={textePalier(trophee)}>{#each { length: trophee.tiers } as _, i (i)}<i class:on={i < trophee.tier}></i>{/each}</div>{/if}
        <p>{trophee.description}{trophee.progress ? ` Prochain palier à ${valeur(trophee.progress.next_threshold, trophee.progress.unit)}.` : ''}</p>
        <p class="sab-note">Débloqué le {jourLong(trophee.unlocked_at)}. {trophee.shared ? 'Affiché sur ton profil.' : 'Privé tant que tu ne l’affiches pas sur ton profil.'}</p>
        <div class="sab-annonce-actions">
          {#if !trophee.shared}<Bouton variante="contour" disabled={envoi} onclick={afficher}>L’afficher sur mon profil</Bouton>{/if}
          <Bouton onclick={toutVu}>Fermer</Bouton>
        </div>
      </div>
    </Modal>
  {/key}
{:else if recap}
  <Modal title="Nouveau récap" onclose={() => sablier.remettreRecap()}>
    <div class="sab-annonce" data-annonce="recap">
      <SablierMedaille icone="histoire" taille="xl" pose />
      {#if recap.kind === 'year'}
        <h3 class="sab-h1">Ton année <span class="sab-hl sab-hl--pose">{recap.period.slice(0, 4)}</span> est prête</h3>
        <p>Quelques écrans pour revoir ton année&nbsp;: ce que tu as regardé, écouté et écrit.</p>
      {:else}
        {@const de = deMois(`${recap.period}-01`)}
        <h3 class="sab-h1">Ton mois {de.startsWith('d’') ? 'd’' : 'de '}<span class="sab-hl sab-hl--pose">{de.slice(de.startsWith('d’') ? 2 : 3)}</span> est prêt</h3>
        <p>Quelques écrans pour revoir ton mois&nbsp;: ce que tu as regardé, écouté et écrit.</p>
      {/if}
      <p class="sab-note">Il reste dans « Récaps », tu peux le regarder plus tard.</p>
      <div class="sab-annonce-actions">
        <Bouton variante="contour" onclick={() => sablier.remettreRecap()}>Plus tard</Bouton>
        <Bouton onclick={regarder}>Le regarder</Bouton>
      </div>
    </div>
  </Modal>
{/if}

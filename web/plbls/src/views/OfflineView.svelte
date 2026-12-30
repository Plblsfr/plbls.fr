<script lang="ts">
  import { Icon, Bouton } from '@plbls/ui-svelte'
  import { app } from '../../../apps/estompe/lib/store.svelte'
  import { hrefs, router } from '../../../socle/lib/route.svelte'
  import { platform } from '../../../socle/lib/platform'
  import { ESPACE_IA } from '../../../apps/ia/ia'
  import { serviceInscrit, servicesInscrits } from '../../../socle/registre'

  const r = $derived(router.current)
  const offres = servicesInscrits().flatMap((s) => (s.horsLigne ? [{ id: s.id, configure: s.configure(), rien: s.horsLigne.rien, Liste: s.horsLigne.Liste, nombre: s.horsLigne.nombre() }] : []))
  const garnies = offres.filter((o) => o.nombre)
  const nombre = garnies.reduce((n, o) => n + o.nombre, 0)
  const service = $derived(r.name === 'service' ? serviceInscrit(r.service)?.horsLigne : undefined)
  const demande = $derived(r.name === 'service' ? service?.demande(r.section, r.id) : undefined)
  let present = $state.raw<{ id: string; oui: boolean } | null>(null)
  let echec = $state(false)
  let occupe = $state(false)
  const trouve = $derived(present?.id === demande ? present?.oui : undefined)

  $effect(() => {
    const id = demande
    if (id) void service!.contient(id).then((oui) => { if (id === demande) present = { id, oui } })
  })

  async function reconnecter() {
    echec = false
    occupe = true
    await app.reconnecter()
    occupe = false
    echec = app.phase === 'offline'
  }
</script>

{#if service && demande && trouve}
  <service.Page id={demande} />
{:else}
  <div class="hors-ligne">
    <header class="main-head hors-ligne-barre"><Icon name="plbls" size={22} /><span>Plbls</span></header>
    <main class="hors-ligne-corps" class:hors-ligne-corps--long={nombre > 2}>
      <section class="hors-ligne-etat">
        <span class="hors-ligne-loup" aria-hidden="true">
          <Icon name="plbls" size={136} />
          <svg viewBox="0 0 256 256"><path d="M86 130Q96 140 106 130M150 130Q160 140 170 130" /></svg>
        </span>
        <h1>Hors ligne</h1>
        <p>Plbls n’arrive pas à joindre le serveur. {#if nombre}Ce que tu as enregistré ici reste consultable.{:else}{offres.filter((o) => o.configure).map((o) => o.rien).join(' ')}{/if}</p>
        {#if service && trouve === false}<p role="status">{service.absent}</p>{/if}
        <Bouton {occupe} onclick={reconnecter}><Icon name="actualise" size={18} />{occupe ? 'Connexion…' : 'Se reconnecter'}</Bouton>
        <p class="hors-ligne-note" role="status">{echec ? 'Toujours pas de réponse du serveur. Réessaie dans un moment.' : 'Plbls se reconnecte tout seul dès que le réseau revient.'}</p>
      </section>
      {#if nombre || platform.ia}
        <section class="hors-ligne-dispo" aria-labelledby="hors-ligne-dispo">
          <h2 id="hors-ligne-dispo">Disponible sur cet appareil</h2>
          {#each garnies as { id, Liste } (id)}<Liste />{/each}
          {#if platform.ia}
            <a class="hors-ligne-ia" href={hrefs.space(ESPACE_IA)}>
              <Icon name="ia" size={36} />
              <span class="grow"><strong>IA locale</strong><span class="hors-ligne-note">Tourne sur cet ordinateur, sans réseau.</span></span>
              <Icon name="droite" size={18} />
            </a>
          {/if}
        </section>
      {/if}
    </main>
  </div>
{/if}

<style>
  .hors-ligne { height: 100%; display: flex; flex-direction: column; overflow-y: auto; }
  .hors-ligne-barre { box-shadow: none; font-size: 14px; font-weight: 600; }
  .hors-ligne-corps { flex: 1 0 auto; display: flex; flex-wrap: wrap; align-items: center; align-content: center; justify-content: center; gap: 48px 88px; width: 100%; max-width: 1160px; margin: 0 auto; padding: 24px 32px 72px; }
  .hors-ligne-etat { flex: 1 1 280px; max-width: 340px; display: flex; flex-direction: column; align-items: flex-start; gap: 18px; }
  .hors-ligne-etat p { margin: 0; font-size: 16px; line-height: 1.5; color: var(--encre-2); text-wrap: pretty; }
  .hors-ligne-etat h1 { margin: 0; font: 700 44px/1.05 var(--font-titre); letter-spacing: -0.03em; }
  .hors-ligne-corps--long { align-items: flex-start; align-content: flex-start; }
  .hors-ligne-corps--long .hors-ligne-etat { position: sticky; top: 24px; }
  .hors-ligne-loup { position: relative; }
  .hors-ligne-loup :global(circle) { display: none; }
  .hors-ligne-loup > svg { position: absolute; inset: 0; width: 100%; height: 100%; fill: none; stroke: #101010; stroke-width: 5; stroke-linecap: round; }
  .hors-ligne-etat .hors-ligne-note, .hors-ligne-note { font-size: 14px; line-height: 1.45; color: var(--gris); }
  .hors-ligne-dispo { flex: 999 1 420px; min-width: 0; display: flex; flex-direction: column; gap: 14px; }
  .hors-ligne-dispo h2 { margin: 0; font: 700 20px/1.2 var(--font-titre); letter-spacing: -0.03em; }
  .hors-ligne-ia { border-radius: var(--rayon-l); background: var(--surface); color: inherit; text-decoration: none; transition: box-shadow var(--duree); }
  .hors-ligne-ia:hover { box-shadow: var(--o3); }
  .hors-ligne-ia { display: flex; align-items: center; gap: 14px; min-height: 72px; padding: 12px 18px 12px 16px; box-shadow: var(--o1); }
  .hors-ligne-ia > .grow { display: flex; flex-direction: column; gap: 2px; }
  .hors-ligne-ia strong { font-size: 16px; font-weight: 600; }
  @media (max-width: 900px) {
    .hors-ligne-barre { padding-left: 20px; }
    .hors-ligne-corps--long .hors-ligne-etat { position: static; }
    .hors-ligne-corps { flex-direction: column; flex-wrap: nowrap; align-items: stretch; justify-content: flex-start; gap: 32px; padding: 8px 20px 32px; }
    .hors-ligne-etat, .hors-ligne-dispo { flex: none; max-width: none; }
    .hors-ligne-etat { gap: 14px; }
    .hors-ligne-etat :global(.plbls-button) { width: 100%; min-height: 48px; }
    .hors-ligne-etat h1 { font-size: 34px; }
    .hors-ligne-loup { width: 88px; height: 88px; }
    .hors-ligne-loup :global(.icon) { width: 100%; height: 100%; }
  }
</style>

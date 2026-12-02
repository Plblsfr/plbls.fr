<script lang="ts">
  import Icon from '../../components/Icon.svelte'
  import Loader from '../../components/Loader.svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { messageOf, notify } from '../../lib/ui'
  import { COMMUN, filtrerEnregistrements, modeDns, quaiApi, sourceIp, ttlDns, type EnregistrementsZone, type InfoDns } from './quai'

  let { zone }: { zone?: string } = $props()

  let info = $state.raw<InfoDns | null>(null)
  let contenu = $state.raw<EnregistrementsZone | null>(null)
  let erreurZone = $state('')
  let failed = $state(false)
  let loading = $state(false)
  let requete = $state('')
  let geres = $state(false)

  const choisie = $derived(info?.zones.find((z) => z.name === zone)?.name ?? info?.zones[0]?.name ?? '')
  const visibles = $derived(contenu ? filtrerEnregistrements(contenu.records, requete, geres) : [])
  const cle = $derived(info?.token_key.split('/').at(-1) ?? 'QUAI_CLOUDFLARE_API_TOKEN')

  async function load() {
    loading = true
    try {
      info = await quaiApi.dns()
      failed = false
    } catch (e) { failed = true; notify.error(e, 'L’état du DNS est indisponible') } finally { loading = false }
  }

  async function chargerZone(z: string) {
    erreurZone = ''
    try {
      const c = await quaiApi.dnsEnregistrements(z)
      if (z === choisie) contenu = c
    } catch (e) { if (z === choisie) { contenu = null; erreurZone = messageOf(e, 'Les enregistrements de la zone sont indisponibles.') } }
  }

  $effect(() => { void load() })
  $effect(() => { if (info?.configured && choisie) void chargerZone(choisie) })
</script>

<div class="film-page qa-page">
  <a class="qa-retour" href={hrefs.quai()}>← Vue d’ensemble</a>
  {#if !info}
    {#if failed}
      <div class="v-empty"><Icon name="alerte" size={28} /><p class="v-note">L’état du DNS n’a pas pu être lu.</p><button class="plbls-button plbls-button--compact plbls-button--contour" onclick={() => void load()}>Réessayer</button></div>
    {:else}
      <Loader />
    {/if}
  {:else}
    <header class="qa-tete">
      <div class="qa-tete-texte">
        <h2 class="v-titre qa-grand">DNS</h2>
        <div class="qa-puces">
          <span class="qa-puce">Fournisseur : {info.provider === 'cloudflare' ? 'Cloudflare' : info.provider}</span>
          <span class="qa-puce v-mono">IPv4 {info.ip.v4 ?? 'aucune'}</span>
          <span class="qa-puce v-mono">IPv6 {info.ip.v6 ?? 'aucune'}</span>
          <span class="qa-puce">IP {sourceIp(info.ip.source)}</span>
        </div>
      </div>
      <button class="plbls-button plbls-button--contour" disabled={loading} onclick={() => void load()}><Icon name="actualise" size={16} /> Actualiser</button>
    </header>

    {#if !info.configured}
      <div class="qa-carte qa-pile">
        <h3 class="v-titre qa-petit-titre">Fournisseur DNS non configuré</h3>
        <p class="qa-sous">Créez le secret commun <span class="v-mono">{cle}</span> (jeton d’API Cloudflare, permission Zone · DNS · Edit sur les zones utiles) dans Variables et secrets, puis appliquez le brouillon.</p>
        <div><a class="plbls-button plbls-button--compact plbls-button--contour" href={hrefs.quai('coffre', COMMUN)}>Ouvrir les variables communes</a></div>
      </div>
    {:else}
      {#if info.error}
        <div class="qa-alerte qa-alerte--dgr"><Icon name="alerte" size={20} /><div class="grow"><strong>Cloudflare</strong> · {info.error}</div></div>
      {/if}
      {#if info.ip.source === 'none'}
        <div class="qa-alerte"><Icon name="alerte" size={20} /><div class="grow">L’IP du VPS est inconnue : Quai ne peut pas créer d’enregistrement A ou AAAA.</div></div>
      {/if}
      {#if !info.zones.length}
        {#if !info.error}<p class="v-note">Le jeton ne donne accès à aucune zone.</p>{/if}
      {:else}
        <section aria-labelledby="qa-titre-zone" class="qa-bloc">
          <div class="qa-bloc-tete">
            {#if info.zones.length > 1}
              <label class="qa-filtre"><span id="qa-titre-zone">Zone</span>
                <select class="plbls-select" value={choisie} onchange={(e) => router.go(hrefs.quai('dns', (e.currentTarget as HTMLSelectElement).value))}>
                  {#each info.zones as z (z.id)}<option value={z.name}>{z.name}</option>{/each}
                </select>
              </label>
            {:else}
              <h3 id="qa-titre-zone" class="v-titre qa-moyen">{choisie}</h3>
            {/if}
            <div class="qa-filtres">
              <label class="plbls-checkbox">
                <input class="plbls-checkbox__input" type="checkbox" bind:checked={geres} />
                <span class="plbls-checkbox__case"></span>
                <span class="plbls-checkbox__texte">Gérés par Quai seulement</span>
              </label>
              <label class="qa-filtre">Filtrer <input class="plbls-input" type="search" placeholder="nom, type, contenu" bind:value={requete} /></label>
            </div>
          </div>
          {#if erreurZone}
            <div class="qa-alerte qa-alerte--dgr"><Icon name="alerte" size={20} /><div class="grow">{erreurZone}</div></div>
          {:else if !contenu || contenu.zone.name !== choisie}
            <Loader />
          {:else}
            <div class="qa-table-cadre">
              <table class="qa-table qa-dns">
                <thead><tr><th scope="col">Type</th><th scope="col">Nom</th><th scope="col">Contenu</th><th scope="col">Proxy</th><th scope="col">TTL</th><th scope="col">Services</th></tr></thead>
                <tbody>
                  {#each visibles as r (r.id)}
                    {@const mode = modeDns(r.proxied)}
                    <tr>
                      <td class="v-mono">{r.type}</td>
                      <td><span class="v-mono qa-casse">{r.name}</span>{#if r.managed} <span class="v-tag ok" title={r.kind === 'acme' ? 'Défi ACME géré par Quai' : 'Géré par Quai'}>Quai{r.kind === 'acme' ? ' · ACME' : ''}</span>{/if}{#if r.comment}<div class="qa-petit">{r.comment}</div>{/if}</td>
                      <td class="v-mono qa-casse">{r.content}</td>
                      <td>{#if r.proxied === null}<span class="v-mute">—</span>{:else}<span class="v-tag {mode.tone}">{mode.label}</span>{/if}</td>
                      <td class="v-mono">{ttlDns(r.ttl)}</td>
                      <td>{#each r.services as s, i (s)}{i ? ', ' : ''}<a href={hrefs.quai('service', s)}>{s}</a>{:else}<span class="v-mute">—</span>{/each}</td>
                    </tr>
                  {:else}
                    <tr><td colspan="6" class="v-note">{contenu.records.length ? 'Aucun enregistrement ne correspond.' : 'Aucun enregistrement dans cette zone.'}</td></tr>
                  {/each}
                </tbody>
              </table>
            </div>
          {/if}
        </section>
      {/if}
    {/if}
  {/if}
</div>

<style>
  .qa-retour { font-size: 14px; color: var(--rose-texte); text-decoration: none; }
  .qa-retour:hover { text-decoration: underline; }
  .qa-tete { display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: flex-end; justify-content: space-between; }
  .qa-tete-texte { display: flex; flex-direction: column; gap: var(--espace-2); min-width: 0; }
  .qa-grand { font-size: clamp(28px, 5vw, 40px); }
  .qa-sous { margin: 0; color: var(--encre-2); font-size: 15px; line-height: 1.5; }
  .qa-puces { display: flex; flex-wrap: wrap; gap: var(--espace-2); font-size: 13px; }
  .qa-puce { padding: 4px 10px; border-radius: var(--r-p); background: var(--papier-2); color: var(--encre-2); overflow-wrap: anywhere; }
  .qa-pile { display: flex; flex-direction: column; gap: var(--espace-3); }
  .qa-alerte { display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: center; padding: 14px 18px; border-radius: var(--r-l); background: var(--attention-fond); color: var(--attention); }
  .qa-alerte strong { color: inherit; }
  .qa-alerte--dgr { background: var(--danger-fond); color: var(--danger); }
  .qa-bloc { display: flex; flex-direction: column; gap: 14px; }
  .qa-bloc-tete { display: flex; flex-wrap: wrap; gap: var(--espace-3); align-items: center; justify-content: space-between; }
  .qa-filtres { display: flex; flex-wrap: wrap; gap: var(--espace-4); align-items: center; }
  .qa-filtre { display: flex; gap: var(--espace-2); align-items: center; font-size: 14px; color: var(--encre-2); }
  .qa-filtre input { width: min(220px, 100%); border-radius: var(--r-p); }
  .qa-dns { min-width: 760px; }
  .qa-casse { overflow-wrap: anywhere; }
</style>

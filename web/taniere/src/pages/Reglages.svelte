<script lang="ts">
  import { Alerte, Attente } from '@plbls/ui-svelte'
  import { Lecture } from '$plbls/lib/lecture.svelte'
  import Avatar from '../components/Avatar.svelte'
  import LimitesAdmin from '../components/limites/LimitesAdmin.svelte'
  import { api } from '../lib/api'
  import { hrefs } from '../lib/route.svelte'
  import { app } from '../lib/store.svelte'

  let { onglet }: { onglet: string } = $props()
  const apercu = new Lecture(() => api.adminOverview())
  $effect(() => { if (onglet === 'configuration') void apercu.lire(); else if (onglet === 'administrateurs') void app.relireGens().catch(() => {}) })
  const administrent = $derived(app.gens.filter((g) => g.admin))
  const pret = (b: boolean) => (b ? 'Configuré' : 'Pas configuré')
  const mo = (n: number) => `${Math.round(n / (1 << 20))} Mo`
  const lignes = $derived.by((): [string, string][] => {
    if (!apercu.data) return []
    const { config: c, version } = apercu.data
    const s = c.settings
    return [
      ['Version de Tanière', __APP_VERSION__], ['Version du serveur de Plbls', version],
      ['Notifications du site', pret(s.push_web)], ['Notifications Android', pret(s.push_android)], ['Recherche de GIF', pret(s.giphy)], ['Mesures', s.metrics ? 'Activées' : 'Désactivées'],
      ['Appels et partage d’écran', `${s.livekit_url}, ${c.max_participants} personnes au plus, caméra et écran ${s.allow_video ? 'autorisés' : 'désactivés'}`],
      ['Stockage', `${Math.round(s.max_storage / (1 << 30))} Go, fichiers de ${mo(c.max_file_size)} au plus`],
      ['Adresses autorisées', (s.origins ?? []).join(', ') || 'Aucune'],
    ]
  })
</script>

<div class="ad-page">
  {#if onglet === 'administrateurs'}
    <Alerte icone="cle">Le rôle administrateur se donne et se retire dans Keycloak, nulle part ailleurs. Chaque administrateur entre ici avec la double authentification.</Alerte>
    <ul class="ad-carte">
      {#each administrent as g (g.id)}
        <li><a class="ad-l b" href={g.sub ? hrefs.personne(g.sub) : hrefs.page('personnes')}><Avatar nom={g.name || g.pseudo} userId={g.id} /><span class="t"><b>{g.name || g.pseudo}</b><small>{g.sub === app.moi?.sub ? 'C’est toi' : `@${g.pseudo}`}</small></span></a></li>
      {:else}<li class="ad-l ad-doux">Personne pour le moment.</li>{/each}
    </ul>
    <p class="v-note">Une personne apparaît ici après sa première connexion à Plbls avec ce rôle.</p>
  {:else if onglet === 'configuration'}
    {#if apercu.data}
      <dl class="ad-carte">{#each lignes as [nom, valeur] (nom)}<div class="ad-l"><dt class="t">{nom}</dt><dd class="ad-doux">{valeur}</dd></div>{/each}</dl>
      <p class="v-note">Ces réglages se changent dans les variables de chaque service, sur Coolify.</p>
    {:else}<Attente erreur={apercu.erreur} reessayer={apercu.lire} />{/if}
  {:else if onglet === 'composants'}
    {#await import('@plbls/ui-svelte/vitrine')}<Attente reessayer={() => {}} />{:then { default: Vitrine }}<Vitrine />{:catch}<Attente erreur="Les composants n’ont pas pu s’ouvrir." reessayer={() => location.reload()} />{/await}
  {:else}<LimitesAdmin />{/if}
</div>

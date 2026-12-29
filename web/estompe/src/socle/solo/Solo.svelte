<script lang="ts">
  import { Alerte, Attente, Bouton, ConfirmModal, ContextMenu, Icon } from '@plbls/ui-svelte'
  import { onMount } from 'svelte'
  import LiensLegaux from '../../components/LiensLegaux.svelte'
  import { loginUrl, logout, registerUrl } from '../../lib/auth'
  import { config } from '../../lib/config'
  import { prefs } from '../../lib/prefs.svelte'
  import { router } from '../../lib/route.svelte'
  import { messageOf } from '../../lib/ui'
  import { ApiError, setUnauthorizedHandler } from '../http'
  import type { MoiService, ServiceInscrit } from '../registre'
  import Cadre from './Cadre.svelte'

  let { service }: { service: ServiceInscrit } = $props()
  let phase = $state<'lecture' | 'connexion' | 'refus' | 'ouvert'>('lecture')
  let moi = $state.raw<MoiService | null>(null)
  let erreur = $state('')
  const perdue = $derived(phase === 'connexion' && moi !== null)

  async function entrer() {
    try {
      const m = await service.moi()
      const ouvert = m.permissions.access
      service.apresAcces?.(m, ouvert)
      moi = m
      erreur = ''
      phase = ouvert ? 'ouvert' : 'refus'
    } catch (e) {
      if (e instanceof ApiError && e.status === 401) phase = 'connexion'
      else if (phase !== 'ouvert') erreur = messageOf(e, `${service.nom} ne répond pas pour le moment.`)
    }
  }
  onMount(() => {
    void entrer()
    setUnauthorizedHandler(() => void entrer())
    return () => setUnauthorizedHandler(null)
  })
  $effect(() => { if (router.current.name !== 'service') router.remplacer(service.adresse) })
  $effect(() => {
    const racine = document.documentElement
    racine.setAttribute('data-theme', prefs.theme)
    document.querySelector('meta[name="theme-color"]')?.setAttribute('content', getComputedStyle(racine).getPropertyValue('--papier').trim())
  })
</script>

{#if phase === 'ouvert' && moi}
  <Cadre {service} {moi} />
{:else if phase === 'lecture'}
  <div class="acces"><Attente titre="{service.nom} ne répond pas" texte="Ouverture de {service.nom}…" {erreur} reessayer={entrer} /></div>
{:else}
  <main class="acces">
    <div class="acces-carte">
      <Icon name={service.icone} size={64} />
      {#if phase === 'connexion'}
        <h1>{service.nom}</h1>
        {#if perdue}<Alerte>Ta session a expiré. Reconnecte-toi pour continuer.</Alerte>{/if}
        <p class="acces-texte">Connecte-toi avec ton compte Plbls pour retrouver tes {service.quoi}.</p>
        <a class="plbls-button plbls-button--block" href={loginUrl()}>Se connecter</a>
        <a class="plbls-button plbls-button--contour plbls-button--block" href={registerUrl()}>Créer un compte</a>
      {:else}
        <h1>Tu n'as pas encore accès à {service.nom}</h1>
        <p class="acces-texte">Demande l'accès depuis Plbls, puis reviens ici.</p>
        <a class="plbls-button plbls-button--block" href="{config.webUrl}/{service.adresse}">Demander l'accès dans Plbls</a>
        <Bouton variante="contour" bloc onclick={entrer}>J'ai reçu l'accès</Bouton>
        <Bouton variante="discret" bloc onclick={() => logout(location.origin + location.pathname)}>Changer de compte</Bouton>
      {/if}
      <LiensLegaux />
    </div>
  </main>
{/if}
<ContextMenu />
<ConfirmModal />

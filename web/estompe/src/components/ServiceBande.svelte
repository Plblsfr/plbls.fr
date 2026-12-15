<script lang="ts">
  import { Icon, menuFrom, type MenuItem, BoutonIcone } from '@plbls/ui-svelte'
  import { router } from '../lib/route.svelte'
  import { app } from '../lib/store.svelte'
  import { notify } from '../lib/ui'
  import { ongletsService } from '../lib/ongletsservice'
  import { entracte } from '../sections/entracte/entracte.svelte'
  import { lecteur } from '../sections/sillon/sillon.svelte'
  import { QUALITES, type Qualite } from '../sections/sillon/sillon'

  let { onmenu }: { onmenu: () => void } = $props()

  const route = $derived(router.current)
  const service = $derived(route.name === 'films' && route.section === 'watch' && route.id ? undefined : ongletsService(route))

  const changerQualite = (q: Qualite) => void lecteur.changerQualite(q).then(() => notify.ok('Qualité de lecture enregistrée.')).catch((e) => notify.error(e, 'La qualité n’a pas pu être changée'))
  const menuQualite = (): MenuItem[] => QUALITES.map((q) => ({ label: q.label, checked: (lecteur.qualite ?? 'originale') === q.id, run: () => changerQualite(q.id) }))
  const notifier = async () => {
    if (await entracte.enablePush().catch(() => false)) notify.ok('Tu seras prévenu de l’avancée de tes demandes.')
    else notify.fail('Les notifications ne sont pas disponibles sur cet appareil ou ont été refusées.')
  }
</script>

{#if service}
  <header class="svc">
    <div class="svc-tete">
      <BoutonIcone icone="menu" label="Menu" class="burger" onclick={onmenu} />
      <span class="svc-ico" aria-hidden="true"><Icon name={service.icon} size={17} /></span>
      <p class="svc-titre v-ell">{service.titre}</p>
      {#if route.name === 'films' && app.entracteMe?.permissions.request && entracte.push === 'off'}
        <BoutonIcone icone="cloche" label="Être prévenu de mes demandes" onclick={() => void notifier()} />
      {/if}
      {#if route.name === 'musique' && app.musique}
        <BoutonIcone icone="curseurs" label="Qualité de lecture" onclick={(e) => menuFrom(e.currentTarget, menuQualite())} aria-haspopup="menu" />
      {/if}
    </div>
  </header>
{/if}

<style>
  .svc { flex: none; display: flex; flex-direction: column; padding: env(safe-area-inset-top) var(--espace-6) 0; background: var(--papier-2); box-shadow: inset 0 -1px 0 var(--trait); }
  .svc-tete { display: flex; align-items: center; gap: 10px; min-height: 56px; }
  .svc-ico { display: grid; place-items: center; flex: none; width: 30px; height: 30px; border-radius: var(--r-s); background: var(--rose); color: var(--encre); }
  .svc-titre { flex: 1; min-width: 0; margin: 0; font-family: var(--f-titre); font-size: 18px; font-weight: 700; letter-spacing: -0.03em; }
  @media (max-width: 900px) {
    .svc { padding-left: var(--espace-2); padding-right: var(--espace-3); }
    .svc-tete { gap: 6px; }
  }
</style>

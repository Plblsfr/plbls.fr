<script lang="ts">
  import { EtatVide, Icon, confirmer, ctx } from '@plbls/ui-svelte'
  import { hrefs, router } from '../../lib/route.svelte'
  import { ESPACE_IA, type ResumeConversation } from './ia'
  import { ia, texteErreur } from './ia.svelte'
  import { atelier } from './atelier.svelte'
  import type { ResumeSession } from './atelier'
  import { notify } from '../../lib/ui'

  const section = $derived(router.current.name === 'space' ? router.current.section : undefined)
  const lien = (s?: string) => hrefs.space(ESPACE_IA, s)

  async function supprimer(c: ResumeConversation) {
    if (!(await confirmer({ titre: 'Supprimer la discussion', message: `Supprimer définitivement « ${c.titre} » ?`, action: 'Supprimer', destructif: true }))) return
    await ia.supprimerConversation(c.id).catch((e) => notify.fail(texteErreur(e)))
    if (section === `c-${c.id}`) router.go(lien())
  }

  $effect(() => {
    if (ia.ouvert && ia.etat?.outils && !atelier.etat) void atelier.charger().catch(() => {})
  })

  async function supprimerSession(s: ResumeSession) {
    if (!(await confirmer({ titre: 'Supprimer la session', message: `Supprimer « ${s.titre} » de l’Atelier ? Les fichiers du projet ne sont pas touchés.`, action: 'Supprimer', destructif: true }))) return
    await atelier.supprimer(s.id).catch((e) => notify.fail(texteErreur(e)))
    if (section === `a-${s.id}`) router.go(lien('atelier'))
  }
</script>

<div class="side-head"><h2>IA locale</h2></div>
<div class="side-list">
  {#if ia.ouvert}
    <a class="nav-item" class:active={!section} href={lien()} aria-current={!section ? 'page' : undefined}><Icon name="plus" size={18} /><span class="grow v-ell">Nouvelle discussion</span></a>
    <div class="side-title">Discussions</div>
    {#each ia.index.conversations as c (c.id)}
      <a class="nav-item" class:active={section === `c-${c.id}`} href={lien(`c-${c.id}`)} aria-current={section === `c-${c.id}` ? 'page' : undefined} use:ctx={() => [{ label: 'Supprimer la discussion', danger: true, run: () => void supprimer(c) }]}><Icon name="bulle" size={18} /><span class="grow v-ell">{c.titre}</span>{#if ia.enCours[c.id]}<span class="ia-actif" title="Réponse en cours"></span>{/if}</a>
    {:else}
      <EtatVide discret>Aucune discussion.</EtatVide>
    {/each}
    {#if ia.etat?.outils && atelier.etat?.disponible}
      <div class="side-title">Atelier</div>
      <a class="nav-item" class:active={section === 'atelier'} href={lien('atelier')} aria-current={section === 'atelier' ? 'page' : undefined}><Icon name="commande" size={18} /><span class="grow v-ell">Nouvelle session</span></a>
      <a class="nav-item" class:active={section === 'securite'} href={lien('securite')} aria-current={section === 'securite' ? 'page' : undefined}><Icon name="bouclier" size={18} /><span class="grow v-ell">Mission de sécurité</span></a>
      {#each atelier.index.sessions as s (s.id)}
        <a class="nav-item" class:active={section === `a-${s.id}`} href={lien(`a-${s.id}`)} aria-current={section === `a-${s.id}` ? 'page' : undefined} title={s.dossier} use:ctx={() => [{ label: 'Supprimer la session', danger: true, run: () => void supprimerSession(s) }]}><Icon name={s.mission ? 'bouclier' : 'dossier'} size={18} /><span class="grow v-ell">{s.titre}</span>{#if atelier.vives[s.id]?.occupe}<span class="ia-actif" title="Session au travail"></span>{/if}</a>
      {/each}
    {/if}
    <div class="ia-outils">
      {#if ia.etat?.images.disponible}
        <a class="nav-item" class:active={section === 'images'} href={lien('images')} aria-current={section === 'images' ? 'page' : undefined}><Icon name="image" size={18} /><span class="grow v-ell">Images</span></a>
        <a class="nav-item" class:active={section === 'videos'} href={lien('videos')} aria-current={section === 'videos' ? 'page' : undefined}><Icon name="film" size={18} /><span class="grow v-ell">Vidéos</span>{#if ia.video}<span class="ia-actif" title="Vidéo en cours"></span>{/if}</a>
      {/if}
      <a class="nav-item" class:active={section === 'modeles'} href={lien('modeles')} aria-current={section === 'modeles' ? 'page' : undefined}><Icon name="telecharge" size={18} /><span class="grow v-ell">Modèles</span></a>
      <a class="nav-item" class:active={section === 'parametres'} href={lien('parametres')} aria-current={section === 'parametres' ? 'page' : undefined}><Icon name="reglages" size={18} /><span class="grow v-ell">Paramètres</span></a>
      <button class="nav-item" onclick={() => ia.verrouiller()}><Icon name="cadenas" size={18} /><span class="grow v-ell">Verrouiller</span></button>
    </div>
  {:else}
    <EtatVide discret>Espace verrouillé : tout reste chiffré sur cet appareil.</EtatVide>
  {/if}
</div>

<style>
  button.nav-item { text-align: left; cursor: pointer; }
  .ia-actif { flex: none; width: 7px; height: 7px; border-radius: 999px; background: var(--rose-fonce); }
  .ia-outils { margin-top: auto; padding-top: var(--espace-3); display: flex; flex-direction: column; gap: 1px; }
</style>

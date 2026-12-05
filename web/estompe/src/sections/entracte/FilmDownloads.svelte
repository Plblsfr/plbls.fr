<script lang="ts">
  import { onMount } from 'svelte'
  import { hrefs } from '../../lib/route.svelte'
  import { confirmer } from '../../lib/confirm.svelte'
  import { notify } from '../../lib/ui'
  import Icon from '../../components/Icon.svelte'
  import { fullTitle, percent } from './films'
  import { horsLigne } from './telechargements.svelte'
  import { etatLisible, lisible, taille, type Telechargement } from './telechargements'

  let maintenant = $state(Date.now())
  let libre = $state<number | null>(null)
  let affiches = $state<Record<string, string>>({})

  const liste = $derived(horsLigne.tries)
  const occupe = $derived(horsLigne.liste.reduce((s, t) => s + (t.etat === 'pret' ? (t.taille ?? 0) : t.recu), 0))
  const pct = (t: Telechargement) => {
    const total = t.taille ?? t.estimee
    return t.etat === 'telechargement' && total > 0 ? (t.recu / total) * 100 : t.avancement * 100
  }

  async function supprimer(t: Telechargement) {
    const ok = await confirmer({ titre: `Supprimer « ${fullTitle(t.item)} » de cet appareil ?`, message: t.etat === 'pret' ? `${taille(t.taille)} seront libérés.` : 'Le téléchargement en cours sera abandonné.', action: 'Supprimer', destructif: true })
    if (ok) await horsLigne.retirer(t.id)
  }

  onMount(() => {
    const minute = setInterval(() => (maintenant = Date.now()), 60_000)
    void horsLigne.libre().then((v) => (libre = v))
    const urls: string[] = []
    void (async () => {
      for (const t of horsLigne.liste.filter((x) => x.affiche)) {
        const u = await horsLigne.affiche(t.id)
        if (u) { urls.push(u); affiches = { ...affiches, [t.id]: u } }
      }
    })()
    return () => { clearInterval(minute); urls.forEach((u) => URL.revokeObjectURL(u)) }
  })
</script>

<div class="film-page">
  <div class="film-dl-tete">
    <h2 class="v-titre">Téléchargements</h2>
    <span class="v-mono v-mute">{taille(occupe) || '0 Mo'} sur cet appareil{libre !== null ? ` · ${taille(libre)} libres` : ''}</span>
  </div>
  {#if !liste.length}
    <p class="v-note">Rien de téléchargé sur cet appareil. Sur la fiche d’un film ou d’une série, « Télécharger » le garde ici pour le regarder sans connexion, pendant 30 jours renouvelés à chaque connexion.</p>
  {:else}
    <ul class="film-dl-liste">
      {#each liste as t (t.id)}
        {@const ok = lisible(t, maintenant)}
        <li class="film-dl-ligne">
          <a class="film-dl-lien" href={ok ? hrefs.films('offline', t.id) : undefined} aria-disabled={!ok || undefined}>
            <span class="film-dl-affiche">{#if affiches[t.id]}<img src={affiches[t.id]} alt="" />{:else}<Icon name={t.item.kind === 'episode' ? 'tele' : 'film'} size={22} />{/if}</span>
            <span class="grow film-dl-corps">
              <strong class="truncate">{fullTitle(t.item)}</strong>
              <span class="v-note">{t.quality === 'original' ? 'Originale' : t.quality} · {etatLisible(t, maintenant)}</span>
              {#if t.etat === 'telechargement' || t.etat === 'preparation'}<span class="film-bar"><span style="width:{pct(t)}%"></span></span>
              {:else if ok && t.position > 0 && t.item.duration > 0}<span class="film-bar"><span style="width:{percent({ position: t.position, duration: t.item.duration, seen: false })}"></span></span>{/if}
            </span>
            {#if ok}<Icon name="lecture" size={18} />{/if}
          </a>
          {#if t.etat === 'erreur'}<button class="watch-btn" onclick={() => void horsLigne.reessayer(t.id).catch((e) => notify.error(e, 'Nouvel essai impossible'))} aria-label="Réessayer {fullTitle(t.item)}"><Icon name="suivant" size={18} /></button>{/if}
          <button class="watch-btn" onclick={() => supprimer(t)} aria-label="Supprimer {fullTitle(t.item)} de cet appareil"><Icon name="corbeille" size={18} /></button>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .film-dl-tete { display: flex; align-items: baseline; flex-wrap: wrap; gap: var(--espace-2) var(--espace-3); margin-bottom: var(--espace-3); }
  .film-dl-liste { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--espace-2); }
  .film-dl-ligne { display: flex; align-items: center; gap: var(--espace-1); }
  .film-dl-lien { flex: 1; min-width: 0; display: flex; align-items: center; gap: var(--espace-3); padding: var(--espace-2); border-radius: var(--rayon-2, 8px); color: inherit; text-decoration: none; }
  .film-dl-lien[href]:hover { background: var(--fond-survol, rgb(127 127 127 / 12%)); }
  .film-dl-lien[aria-disabled] { cursor: default; }
  .film-dl-affiche { flex: none; width: 48px; height: 72px; border-radius: 6px; overflow: hidden; display: grid; place-items: center; background: rgb(127 127 127 / 15%); }
  .film-dl-affiche img { width: 100%; height: 100%; object-fit: cover; }
  .film-dl-corps { min-width: 0; display: flex; flex-direction: column; gap: 4px; }
</style>

<script lang="ts">
  import { ChampRecherche, Icon, Modal, sansAccents, type IconName } from '@plbls/ui-svelte'
  import { enc, lire, nomPersonne, type CompteResume, type PageComptes } from '../lib/acces.svelte'
  import { PAGES } from '../lib/menu'
  import { hrefs } from '../lib/route.svelte'

  let { onclose, aller }: { onclose: () => void; aller: (href: string) => void } = $props()
  type Lien = { href: string; nom: string; detail: string; icone: IconName }
  let q = $state('')
  let champ = $state<HTMLInputElement>()
  let gens = $state.raw<CompteResume[]>([])
  const pages: Lien[] = PAGES.flatMap((p) => [
    { href: p.id === 'accueil' ? hrefs.accueil() : hrefs.page(p.id), nom: p.nom, detail: 'Page', icone: p.icone },
    ...(p.onglets ?? []).map(([id, nom]) => ({ href: hrefs.page(p.id, id), nom, detail: p.nom, icone: p.icone })),
  ])
  const mots = $derived(sansAccents(q).split(/\s+/).filter(Boolean))
  const liens = $derived([
    ...pages.filter((p) => mots.every((m) => sansAccents(`${p.nom} ${p.detail}`).includes(m))),
    ...(mots.length ? gens.map((c): Lien => ({ href: hrefs.personne(c.sub), nom: nomPersonne(c), detail: c.email ?? 'Personne', icone: 'gens' })) : []),
  ].slice(0, 40))

  $effect(() => { champ?.focus() })
  $effect(() => {
    const t = q.trim()
    if (t.length < 2) { gens = []; return }
    let perime = false
    const h = setTimeout(() => lire<PageComptes>(`/accounts?q=${enc(t)}&limit=10`).then((p) => { if (!perime) gens = p.accounts }, () => {}), 200)
    return () => { perime = true; clearTimeout(h) }
  })
</script>

<Modal title="Rechercher" {onclose}>
  <form class="ad-col" onsubmit={(e) => { e.preventDefault(); if (liens[0]) aller(liens[0].href) }}>
    <ChampRecherche label="Rechercher une page ou une personne" placeholder="Une page, une personne…" bind:valeur={q} bind:element={champ} />
    <ul class="ad-resultats">
      {#each liens as l (l.href)}
        <li><a class="ad-l b" href={l.href} onclick={(e) => { e.preventDefault(); aller(l.href) }}><Icon name={l.icone} size={18} /><span class="t"><b>{l.nom}</b></span><small>{l.detail}</small></a></li>
      {:else}<li class="v-note">Rien ne correspond.</li>{/each}
    </ul>
  </form>
</Modal>

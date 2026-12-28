// @ts-expect-error pas de @types/node dans le projet : le test tourne sous Node via vitest
import { readFileSync } from 'node:fs'
import { expect, it } from 'vitest'

it('barre d’actions tactile : toucher un message ne l’ouvre pas dans le fil', () => {
  const css = readFileSync('src/styles/messagerie.css', 'utf8')
  const barre = css.split('\n').filter((l: string) => l.includes('.msg-tools') && l.includes('opacity: 1'))
  expect(barre).toHaveLength(2)
  for (const l of barre) expect(l).toMatch(/@media \(hover: hover\)|:focus-visible/)
  expect(css).not.toMatch(/\.msg-tools \{[^}]*position: static/)
})

it('barre d’actions à la souris : au survol ou au clavier, pas après un clic', () => {
  const css = readFileSync('src/styles/messagerie.css', 'utf8')
  const barre = css.split('\n').filter((l: string) => l.includes('.msg-tools') && l.includes('opacity: 1')).join('\n')
  expect(barre).toContain('.msg:hover .msg-tools')
  expect(barre).toContain(':focus-visible')
  expect(barre).not.toContain('focus-within')
})

// Sans overflow-x, `overflow-y: auto` rend la liste défilable à l'horizontale dès qu'un élément déborde (EST-16).
it('liste des messages : pas de défilement horizontal', () => {
  const css = readFileSync('src/styles/messagerie.css', 'utf8')
  const rule = css.split('\n').find((l: string) => l.startsWith('.messages {'))
  expect(rule).toContain('overflow-x: hidden')
})

it('zone de saisie : bouton plus, champ extensible et envoi rond sur une ligne', () => {
  const css = readFileSync('src/styles/messagerie.css', 'utf8')
  const rule = (sel: string) => css.split('\n').find((l: string) => l.startsWith(sel + ' {')) ?? ''
  expect(rule('.composer-ligne')).toContain('align-items: flex-end')
  expect(rule('.composer-box')).toContain('flex: 1')
  expect(rule('.composer-box')).toContain('min-width: 0')
  expect(rule('.composer-ligne > .composer-send')).toContain('width: 44px')
  const mobile = css.slice(css.indexOf('@media (max-width: 900px)'))
  expect(mobile).not.toContain('order: -1')
})

// Sans colonne explicite, une citation non coupée élargit la colonne et pousse la réponse hors écran (EST-19).
it('colonne du message : bornée à la largeur, citation limitée à deux lignes', () => {
  const css = readFileSync('src/styles/messagerie.css', 'utf8')
  const col = css.split('\n').find((l: string) => l.startsWith('.msg-col {'))
  expect(col).toContain('grid-template-columns: minmax(0, 1fr)')
  const ref = css.split('\n').find((l: string) => l.startsWith('.reply-ref .reply-text'))
  expect(ref).toContain('-webkit-line-clamp: 2')
})

// Mobile : le burger est la seule porte vers les serveurs et les messages privés, il doit avoir une vraie zone tactile (EST-22).
it('burger : visible sous 900 px, zone tactile de 44 px', () => {
  const css = readFileSync('src/styles/gabarit.css', 'utf8')
  const mobile = css.slice(css.indexOf('@media (max-width: 900px)'))
  expect(mobile).toContain('.burger { display: inline-grid; }')
  const kit = readFileSync('../../packages/ui-svelte/src/styles/kit.css', 'utf8')
  expect(kit.slice(kit.indexOf('@media (pointer: coarse)'))).toContain('.v-ib:not(.lg) { width: 44px; height: 44px; }')
})

it('paramètres : taille fixe, défilement vertical seulement', () => {
  const css = readFileSync('src/styles/parametres.css', 'utf8')
  expect(readFileSync('../../packages/ui-svelte/src/composants/PanneauReglages.svelte', 'utf8')).toMatch(/\.p-corps \{[^}]*min-height: 0; overflow-x: hidden; overflow-y: auto;/)
  expect(css).toMatch(/\.p-corps \.row \{ flex-wrap: wrap;/)
})

// Badge BOT : pilule à hauteur fixe à droite du pseudo, qui se tronque sans masquer le badge (EST-74).
it('badge BOT : sur la ligne du pseudo, hauteur fixe, contraste AA via les jetons du thème', () => {
  const line = (file: string, start: string) => readFileSync(file, 'utf8').split('\n').find((l: string) => l.startsWith(start))
  expect(line('src/styles/messagerie.css', '.msg-head {')).toContain('display: flex')
  const badge = line('src/styles/gabarit.css', '.role-badge {')
  expect(badge).toContain('flex: none')
  expect(badge).toContain('height: 20px')
  expect(badge).toContain('background: var(--info-fond); color: var(--info)')
})

// Une activité ne doit ni écraser le pseudo, ni faire passer la durée à la ligne, ni changer la hauteur de la ligne (EST-87).
it('liste des membres : hauteur fixe, pseudo borné', () => {
  const css = readFileSync('src/components/MembersPanel.svelte', 'utf8')
  const rule = (sel: string) => css.split('\n').map((l: string) => l.trim()).find((l: string) => l.startsWith(sel + ' {')) ?? ''
  expect(rule('.membre-id')).toContain('min-height: 52px')
  expect(rule('.membre-pseudo')).toMatch(/min-width: \d+ch/)
  expect(rule('.membre-corps')).toContain('min-width: 0')
})

// EST-93 : la barre d'actions déborde au-dessus du message au lieu d'en cacher le texte.
it('barre d’actions : ancrée au-dessus du message, dessous si pas de place', () => {
  const css = readFileSync('src/styles/messagerie.css', 'utf8')
  expect(css.split('\n').find((l: string) => l.startsWith('.msg-tools {'))).toContain('bottom: 100%')
  expect(css).toContain('.msg-tools.below { bottom: auto; top: 100%; }')
})

// Une vidéo jointe se charge depuis l'API : sans elle dans media-src, le lecteur reste noir à 0:00 (miniature <img> visible).
it('CSP : media-src autorise l’API (web et app Windows)', () => {
  const media = (csp: string) => csp.split(';').map((d: string) => d.trim()).find((d: string) => d.startsWith('media-src'))
  const tauri = JSON.parse(readFileSync('../../apps/estompe/windows/src-tauri/tauri.conf.json', 'utf8')).app.security.csp
  expect(media(tauri)).toContain('https://api.plbls.fr')
  expect(media(readFileSync('plateforme/docker/40-estompe-config.sh', 'utf8').match(/CSP="([^"]*)"/)![1])).toContain('$API_URL')
})

// « Regarder ensemble » (EST-149) : les lecteurs de YouTube, Twitch, Vimeo et Dailymotion sont des iframes pilotées par postMessage ; aucun de leurs scripts ne s'exécute dans la page. Médias et requêtes restent limités aux hôtes connus.
it('CSP : lecteurs en iframe seulement, médias et requêtes sans joker (web, Windows et Android)', () => {
  const dir = (csp: string, name: string) => csp.split(';').map((d: string) => d.trim()).find((d: string) => d.startsWith(name)) ?? ''
  const tauri = JSON.parse(readFileSync('../../apps/estompe/windows/src-tauri/tauri.conf.json', 'utf8')).app.security.csp
  const android = JSON.parse(readFileSync('../../apps/estompe/android/src-tauri/tauri.conf.json', 'utf8')).app.security.csp
  const web = readFileSync('plateforme/docker/40-estompe-config.sh', 'utf8').match(/CSP="([^"]*)"/)![1]
  for (const csp of [tauri, android, web]) {
    expect(dir(csp, 'script-src')).toBe("script-src 'self' 'wasm-unsafe-eval'")
    for (const h of ['https://player.twitch.tv', 'https://clips.twitch.tv', 'https://player.vimeo.com', 'https://www.dailymotion.com', 'https://www.youtube-nocookie.com']) expect(dir(csp, 'frame-src')).toContain(h)
    for (const d of ['media-src', 'connect-src']) expect(dir(csp, d).split(' ').filter((h: string) => /^(https?|wss?):$|\*/.test(h))).toEqual([])
  }
  expect(dir(web, 'connect-src')).toContain('$GATEWAY_URL')
  for (const csp of [tauri, android]) expect(dir(csp, 'connect-src')).toContain('https://plbls.fr')
  for (const d of ['media-src', 'connect-src']) {
    expect(dir(web, d)).toContain('$ENTRACTE_PUBLIC_URL')
    for (const csp of [tauri, android]) expect(dir(csp, d)).toContain('https://api.plbls.fr')
  }
  expect(dir(web, 'connect-src')).toContain('$REGIE_PUBLIC_URL')
  for (const csp of [tauri, android]) expect(dir(csp, 'connect-src')).toContain('https://api.plbls.fr')
  expect(dir(web, 'connect-src')).toContain('$SABLIER_PUBLIC_URL')
  for (const csp of [tauri, android]) expect(dir(csp, 'connect-src')).toContain('https://api.plbls.fr')
  expect(dir(web, 'connect-src')).toContain('$TIRELIRE_PUBLIC_URL')
  for (const csp of [tauri, android]) expect(dir(csp, 'connect-src')).toContain('https://api.plbls.fr')
  expect(dir(web, 'connect-src')).toContain('$GRIFFON_PUBLIC_URL')
  for (const csp of [tauri, android]) expect(dir(csp, 'connect-src')).toContain('https://api.plbls.fr')
  for (const d of ['img-src', 'media-src', 'connect-src']) expect(dir(web, d)).toContain('$PELLICULE_PUBLIC_URL')
  expect(dir(web, 'connect-src')).toContain('$ESCALE_PUBLIC_URL')
  expect(dir(web, 'connect-src')).toContain('$VIGIE_PUBLIC_URL')
  expect(dir(web, 'connect-src')).toContain('$GRENIER_PUBLIC_URL')
  expect(dir(web, 'connect-src')).toContain('$SENTINELLE_PUBLIC_URL')
  for (const csp of [tauri, android]) expect(dir(csp, 'connect-src')).toContain('https://status.plbls.fr')
  for (const csp of [tauri, android]) expect(dir(csp, 'connect-src')).toContain('https://api.plbls.fr')
})

it('apps : le navigateur système n’ouvre que des liens https, mailto et tel', () => {
  for (const f of ['windows/src-tauri/capabilities/default.json', 'android/src-tauri/capabilities/mobile.json']) {
    const cap = JSON.parse(readFileSync(`../../apps/estompe/${f}`, 'utf8'))
    const opener = cap.permissions.find((p: { identifier?: string }) => p.identifier === 'opener:allow-open-url')
    for (const { url } of opener.allow as { url: string }[]) expect(url).toMatch(/^(https:\/\/|mailto:|tel:)/)
  }
})

// Le voile du tiroir mobile doit rester sous le tiroir, sinon il capte les clics (salons et serveurs inaccessibles).
it('tiroir mobile : le voile est sous le tiroir', () => {
  const css = readFileSync('src/styles/gabarit.css', 'utf8')
  const mobile = css.slice(css.indexOf('@media (max-width: 900px)'))
  expect(mobile).toMatch(/\.nav-drawer \{[^}]*z-index: var\(--z-barre\);/)
  expect(mobile).toMatch(/\.scrim \{[^}]*z-index: calc\(var\(--z-barre\) - 1\);/)
})

// Colonnes explicites : sans minmax(0, 1fr), un titre ou une miniature large élargit la carte et la fait déborder (EST-166).
it('carte de vidéo : colonnes bornées, miniature 16:9 recadrée sans bandes', () => {
  const css = readFileSync('src/styles/vocal.css', 'utf8')
  const rule = (sel: string) => css.split('\n').find((l: string) => l.startsWith(sel + ' {')) ?? ''
  expect(rule('.vbody-wrap')).toContain('grid-template-columns: minmax(0, 1fr)')
  expect(rule('.vcard')).toContain('grid-template-columns: minmax(0, 1fr)')
  expect(rule('.vthumb')).toContain('aspect-ratio: 16 / 9')
  expect(rule('.vthumb img')).toContain('object-fit: cover')
})

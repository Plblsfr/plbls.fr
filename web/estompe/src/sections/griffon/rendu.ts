import { Marked, type Tokens } from 'marked'
import createDOMPurify from 'dompurify'

const echapper = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')

export const LIEN_NOTE = '#/griffon/lien/'
export const LIEN_TAG = '#/griffon/tag/'

const moteur = new Marked({ gfm: true, breaks: true })
moteur.use({
  renderer: {
    html: ({ text }: Tokens.HTML | Tokens.Tag) => echapper(text),
    image: ({ href, text }: Tokens.Image) => `<a href="${echapper(href)}">${echapper(text || href)}</a>`,
    link({ href, tokens }: Tokens.Link) {
      const texte = this.parser.parseInline(tokens)
      if (href.startsWith(LIEN_TAG)) return `<a class="grf-tag" href="${echapper(href)}">${texte}</a>`
      if (href.startsWith(LIEN_NOTE)) return `<a class="grf-lien" href="${echapper(href)}">${texte}</a>`
      return `<a href="${echapper(href)}">${texte}</a>`
    },
  },
})

let purge: ReturnType<typeof createDOMPurify> | null = null

function purificateur() {
  if (purge) return purge
  purge = createDOMPurify(window)
  purge.addHook('afterSanitizeAttributes', (n) => {
    if (n.tagName === 'A') {
      const href = n.getAttribute('href') ?? ''
      if (href.startsWith('#/griffon/')) n.removeAttribute('target')
      else {
        n.setAttribute('target', '_blank')
        n.setAttribute('rel', 'noopener noreferrer nofollow')
      }
    }
    const c = n.getAttribute('class')
    if (c && c !== 'grf-tag' && c !== 'grf-lien' && c !== 'grf-lien grf-absent') n.removeAttribute('class')
  })
  return purge
}

export function preparer(texte: string): string {
  let sortie = ''
  let i = 0
  while (i < texte.length) {
    const c = texte[i]
    if (c === '`') {
      const m = /^(`+)[\s\S]*?\1/.exec(texte.slice(i)) ?? /^`+/.exec(texte.slice(i))
      sortie += m![0]
      i += m![0].length
      continue
    }
    if (texte.startsWith('[[', i)) {
      const f = texte.indexOf(']]', i + 2)
      const interieur = f > 0 ? texte.slice(i + 2, f) : ''
      const [cible, alias] = interieur.split('|')
      const nom = (cible ?? '').split('#')[0].trim()
      if (f > 0 && nom && !/[[\n]/.test(interieur)) {
        const libelle = (alias ?? cible).trim().replace(/[[\]\\]/g, '\\$&')
        sortie += `[${libelle}](${LIEN_NOTE}${encodeURIComponent(nom)})`
        i = f + 2
        continue
      }
    }
    if (c === '#' && (i === 0 || /[\s(,;]/.test(texte[i - 1]))) {
      const m = /^[\p{L}\p{N}_\-/]+/u.exec(texte.slice(i + 1))
      const mot = m ? m[0].replace(/[/-]+$/, '') : ''
      if (mot && /\p{L}/u.test(mot) && [...mot].length <= 64) {
        sortie += `[#${mot}](${LIEN_TAG}${encodeURIComponent(mot.toLowerCase())})`
        i += 1 + mot.length
        continue
      }
    }
    sortie += c
    i++
  }
  return sortie
}

export function rendreEnLigne(texte: string, existe?: (titre: string) => boolean): string {
  const html = moteur.parseInline(preparer(texte), { async: false }) as string
  const propre = purificateur().sanitize(html, {
    ALLOWED_TAGS: ['strong', 'em', 'del', 'code', 'a', 'br', 'span', 'mark'],
    ALLOWED_ATTR: ['href', 'class', 'rel', 'target'],
    ALLOWED_URI_REGEXP: /^(?:https?:|mailto:|#\/griffon\/)/i,
    ALLOW_DATA_ATTR: false,
  }) as string
  if (!existe) return propre
  return propre.replace(/<a class="grf-lien" href="#\/griffon\/lien\/([^"]*)"/g, (tout, nom: string) => {
    let titre = nom
    try { titre = decodeURIComponent(nom) } catch { return tout }
    return existe(titre) ? tout : `<a class="grf-lien grf-absent" href="${LIEN_NOTE}${nom}"`
  })
}

export function rendreBloc(texte: string, existe?: (titre: string) => boolean): string {
  return texte.split('\n').map((l) => rendreEnLigne(l, existe)).join('<br>')
}

export function surligner(extrait: string, debut = '\u{e000}', fin = '\u{e001}'): { texte: string; trouve: boolean }[] {
  const morceaux: { texte: string; trouve: boolean }[] = []
  let reste = extrait
  while (reste) {
    const d = reste.indexOf(debut)
    if (d < 0) { morceaux.push({ texte: reste, trouve: false }); break }
    if (d > 0) morceaux.push({ texte: reste.slice(0, d), trouve: false })
    const f = reste.indexOf(fin, d)
    if (f < 0) { morceaux.push({ texte: reste.slice(d + debut.length), trouve: true }); break }
    morceaux.push({ texte: reste.slice(d + debut.length, f), trouve: true })
    reste = reste.slice(f + fin.length)
  }
  return morceaux.filter((m) => m.texte)
}

export function rendreBrut(texte: string): string {
  const html = moteur.parse(preparer(texte), { async: false }) as string
  return purificateur().sanitize(html, {
    ALLOWED_TAGS: ['table', 'thead', 'tbody', 'tr', 'th', 'td', 'p', 'br', 'strong', 'em', 'del', 'code', 'a', 'span'],
    ALLOWED_ATTR: ['href', 'class', 'rel', 'target', 'align'],
    ALLOWED_URI_REGEXP: /^(?:https?:|mailto:|#\/griffon\/)/i,
    ALLOW_DATA_ATTR: false,
  }) as string
}

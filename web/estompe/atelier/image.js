const enDonnees = async (adresse) => {
  const b = await (await fetch(adresse)).blob()
  return new Promise((ok, ko) => { const l = new FileReader(); l.onload = () => ok(l.result); l.onerror = ko; l.readAsDataURL(b) })
}

async function remplacer(texte, motif, base) {
  const adresses = [...new Set([...texte.matchAll(motif)].map((m) => m[1]).filter((u) => !/^(data:|#)/.test(u)))]
  const paires = await Promise.all(adresses.map(async (u) => [u, await enDonnees(new URL(u, base).href).catch(() => 'data:,')]))
  return paires.reduce((t, [u, d]) => t.replaceAll(u, d), texte)
}

export async function stylesDe(doc) {
  const polices = new Set([...doc.fonts].filter((f) => f.status === 'loaded').map((f) => f.family.replace(/["']/g, '') + f.unicodeRange))
  const plages = (r) => r.style.getPropertyValue('unicode-range') || 'U+0-10FFFF'
  let css = ''
  for (const feuille of doc.styleSheets) {
    const base = feuille.href ?? doc.baseURI
    let texte = ''
    for (const r of feuille.cssRules) {
      if (r.constructor.name === 'CSSFontFaceRule' && !polices.has(r.style.getPropertyValue('font-family').replace(/["']/g, '') + plages(r))) continue
      texte += r.cssText + '\n'
    }
    css += await remplacer(texte, /url\(["']?([^"')]+)["']?\)/g, base)
  }
  return css.replace(/:root\b/g, 'html:nth-child(n)')
}

function preparer(racine) {
  const copie = racine.cloneNode(true)
  copie.querySelectorAll('link, script, style, base, #at-repere > i, source').forEach((e) => e.remove())
  copie.querySelectorAll('[data-defile]').forEach((e) => {
    const [y, x] = e.dataset.defile.split(',').map(Number)
    for (const c of e.children) { const [u = '0px', v = '0px'] = c.style.translate.replace('none', '').split(' ').filter(Boolean); c.style.translate = `calc(${u} - ${x}px) calc(${v} - ${y}px)` }
  })
  copie.querySelectorAll('[data-modale]').forEach((e) => { e.setAttribute('open', ''); e.style.cssText += ';position:fixed;inset:0;margin:auto;z-index:99' })
  copie.querySelectorAll('[popover]').forEach((e) => { e.dataset.bulle !== undefined || e.id === 'at-repere' ? e.removeAttribute('popover') : e.remove() })
  return copie
}

export async function imageDe(racine, css, largeur, hauteur, base) {
  const copie = preparer(racine)
  await Promise.all([...copie.querySelectorAll('img[src], image[href]')].map(async (e) => {
    const n = e.localName === 'img' ? 'src' : 'href', u = e.getAttribute(n)
    e.removeAttribute('srcset'); e.removeAttribute('loading')
    if (!u.startsWith('data:')) e.setAttribute(n, await enDonnees(new URL(u, base).href).catch(() => 'data:,'))
  }))
  const style = document.createElement('style')
  style.textContent = css
  copie.querySelector('head').append(style)
  const html = await remplacer(new XMLSerializer().serializeToString(copie), /url\((?:&quot;|')?((?:blob:|https?:|\/)[^"')&]+)(?:&quot;|')?\)/g, base)
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${largeur}" height="${hauteur}"><foreignObject width="100%" height="100%">${html}</foreignObject></svg>`
  const image = new Image()
  image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`
  await image.decode()
  const toile = document.createElement('canvas')
  toile.width = largeur; toile.height = hauteur
  toile.getContext('2d').drawImage(image, 0, 0)
  return new Promise((ok, ko) => toile.toBlob((b) => (b ? ok(b) : ko(new Error('image vide'))), 'image/jpeg', 0.85))
}

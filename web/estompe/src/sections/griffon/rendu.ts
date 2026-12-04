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

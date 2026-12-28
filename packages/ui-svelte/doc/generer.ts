import { FAMILLES, type Fiche, FICHES } from './fiches'

const ancre = (nom: string) => nom.toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '').replace(/[^a-z0-9 -]/g, '').trim().replace(/ /g, '-')

function fiche(f: Fiche): string {
  const lignes = [`### ${f.nom}`, '', f.resume, '']
  if (f.remplace) lignes.push(`**Remplace** : ${f.remplace}`, '')
  if (f.preferer) lignes.push(`**À préférer** : \`${f.preferer}\``, '')
  if (f.props.length) {
    lignes.push('| Prop | Type | Défaut | Rôle |', '|---|---|---|---|')
    for (const p of f.props) lignes.push(`| \`${p.nom}\` | ${p.type.includes('`') ? p.type : `\`${p.type}\``} | ${p.defaut ? `\`${p.defaut}\`` : ''} | ${p.role} |`)
    lignes.push('')
  }
  lignes.push(f.html ? '```html' : '```svelte', f.exemple, '```', '')
  if (f.accessibilite) lignes.push(`**Accessibilité** : ${f.accessibilite}`, '')
  return lignes.join('\n')
}

export function genererDoc(): string {
  const parties = [
    '# Composants de @plbls/ui-svelte',
    '',
    'Fichier généré depuis `doc/fiches.ts` : ne pas le modifier à la main. Après un changement de fiche : `DOC=1 npm test --workspace packages/ui-svelte`.',
    'Les familles « Classes » décrivent le CSS de `@plbls/ui` (`plbls-*`) et du kit (`v-*`) : à utiliser quand aucun composant ne convient.',
    'Chaque composant a une démonstration dans la vitrine (`npm run vitrine --workspace packages/ui-svelte`).',
    '',
    '## Sommaire',
    '',
  ]
  for (const famille of FAMILLES) {
    const liste = FICHES.filter((f) => f.famille === famille)
    if (liste.length) parties.push(`- **${famille}** : ${liste.map((f) => `[${f.nom}](#${ancre(f.nom)})`).join(', ')}`)
  }
  parties.push('')
  for (const famille of FAMILLES) {
    const liste = FICHES.filter((f) => f.famille === famille)
    if (!liste.length) continue
    parties.push(`## ${famille}`, '')
    for (const f of liste) parties.push(fiche(f))
  }
  return `${parties.join('\n').trimEnd()}\n`
}

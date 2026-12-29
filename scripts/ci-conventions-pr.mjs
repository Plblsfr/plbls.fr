import { fileURLToPath } from 'node:url';
import { erreursLivraison } from './livraison.mjs';

const types = ['feat', 'fix', 'chore', 'docs', 'ci'];
const slug = '[a-z0-9]+(?:-[a-z0-9]+)*';
const version = 'v\\d+\\.\\d+\\.\\d+';
const formats = [
  new RegExp(`^(?:${types.join('|')})/${slug}$`),
  new RegExp(`^release/api-${version}-app-${version}$`),
  new RegExp(`^release/[a-z0-9-]+-${version}$`),
];

export function erreursBranche(branche, base = 'develop') {
  if (base === 'main') return branche === 'develop' ? [] : [`main n’accepte que des PR de develop : viser develop avec « ${branche} »`];
  if (!formats.some((re) => re.test(branche))) {
    return [
      `branche « ${branche} » hors convention : <type>/<slug-court>, type parmi ${types.join(', ')} ` +
        '(ex. feat/sondages-multiples), slug en minuscules séparé par des tirets ; ' +
        'release/api-vA.B.C-app-vX.Y.Z ou release/<composant>-vX.Y.Z pour une release',
    ];
  }
  if (/(?:^|[/-])est-?\d+(?:-|$)/.test(branche)) {
    return [`branche « ${branche} » : pas de numéro de ticket dans le nom (le numéro d’issue va dans la PR : Closes #<n>)`];
  }
  return [];
}

export function erreursDescription(description) {
  let texte = description ?? '';
  for (let avant = ''; avant !== texte; ) {
    avant = texte;
    texte = texte.replace(/<!--[\s\S]*?-->/g, '');
  }
  return texte.trim() ? [] : ['la PR n’a pas de description : contenu, vérifications faites et ce qui n’a pas été vérifié'];
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { BRANCHE = '', BASE, DESCRIPTION } = process.env;
  const erreurs = [...erreursBranche(BRANCHE, BASE), ...(BASE === 'main' ? erreursLivraison(DESCRIPTION) : erreursDescription(DESCRIPTION))];
  for (const e of erreurs) console.log(`::error::${e}`);
  if (erreurs.length) process.exit(1);
  console.log(`Branche ${BRANCHE} et description conformes`);
}

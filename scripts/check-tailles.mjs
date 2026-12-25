import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const MINIMUM = 12;
const EN_PX = { px: 1, rem: 16, pt: 4 / 3 };

export const ignore = (fichier) => /(^|\/)(vendor|mediapipe)\/|src-tauri\/gen\/|^apps\/virage\/|\.test\.[jt]s$/.test(fichier);

export function tropPetites(texte) {
  const trouvees = [];
  texte.split('\n').forEach((ligne, i) => {
    for (const [regle] of ligne.matchAll(/\bfont(?:-size|Size)?['"]?\s*[:=]\s*(?:"[^"]*"|'[^']*'|[^;}]*)/g)) {
      const tailles = [...regle.replace(/\/\s*[\d.]+(px|rem|pt)/g, '').matchAll(/(?<![\w.-])(\d*\.?\d+)(px|rem|pt)\b/g)];
      if (tailles.some(([, n, unite]) => Number(n) > 0 && Number(n) * EN_PX[unite] < MINIMUM)) trouvees.push({ ligne: i + 1, regle: regle.trim() });
    }
  });
  return trouvees;
}

function main() {
  const fichiers = execFileSync('git', ['ls-files', '-z', '--', '*.css', '*.scss', '*.svelte', '*.html', '*.ts', '*.js'], { cwd: root, encoding: 'utf8' })
    .split('\0')
    .filter((f) => f && !ignore(f) && existsSync(join(root, f)));
  const problemes = fichiers.flatMap((f) => tropPetites(readFileSync(join(root, f), 'utf8')).map(({ ligne, regle }) => `${f}:${ligne} : ${regle}`));
  if (problemes.length) {
    console.error(`Texte sous ${MINIMUM} px, écrire var(--t-min) :\n${problemes.map((p) => `  ${p}`).join('\n')}`);
    process.exit(1);
  }
  console.log(`Tailles de texte : ${fichiers.length} fichiers vérifiés`);
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) main();

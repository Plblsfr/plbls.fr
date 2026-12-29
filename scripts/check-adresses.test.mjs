import assert from 'node:assert/strict'
import { test } from 'node:test'
import { adressesEnDur, EXCEPTIONS, ignore, valeursDeSecours, verifier, verifierSecours } from './check-adresses.mjs'

const refusees = (texte, rust) => adressesEnDur(texte, 'exemple.fr', rust).map((a) => a.ligne)

test('le dépôt n\'écrit aucune adresse de production hors de plbls.env', () => {
  assert.deepEqual(verifier(), [])
})

test('refuse le domaine, ses sous-domaines et ses adresses e-mail', () => {
  for (const code of ['url("https://exemple.fr")', 'let h = "administration.exemple.fr";', 'domain: ${X:-turn.exemple.fr}', 'wss://voix.exemple.fr:7881', 'https://*.exemple.fr', "host === 'exemple.fr'", 'cookie_domain = ".exemple.fr"', 'mailto:admin@exemple.fr'])
    assert.deepEqual(refusees(code), [1], code)
})

test('refuse l\'adresse interne d\'un service, pas celle du poste de dev', () => {
  for (const code of ['env("AEGIS_URL", "http://aegis:8080")', 'url: ws://estompe-dictee:8080/x']) assert.deepEqual(refusees(code), [1], code)
  for (const code of ['http://localhost:5173', 'http://127.0.0.1:8080', 'https://api.open-meteo.com']) assert.deepEqual(refusees(code), [], code)
})

test('accepte le nom du site dans un texte, les commentaires et les autres domaines', () => {
  for (const code of ['<p>Ton compte exemple.fr est prêt</p>', '# ex. https://api.exemple.fr', '  // https://exemple.fr', 'https://github.com/moi/exemple.fr', 'https://monexemple.fr', 'https://exemple.fr.test'])
    assert.deepEqual(refusees(code), [], code)
  assert.deepEqual(refusees('#[doc(url = "https://exemple.fr")]'), [1])
})

test('en Rust, les tests du fichier sont laissés de côté, pas le code qui les précède', () => {
  const code = 'const A: &str = "https://exemple.fr";\n#[cfg(test)]\nmod tests {\n    const B: &str = "https://exemple.fr";\n}'
  assert.deepEqual(refusees(code, true), [1])
  assert.deepEqual(refusees(code.replace('mod tests', 'pub(super) mod tests'), true), [1])
  assert.deepEqual(refusees('#[cfg(test)]\npub fn aide() {}\nconst A: &str = "https://exemple.fr";', true), [3])
})

test('refuse une valeur de secours pour une variable, pas une valeur vide', () => {
  assert.deepEqual(verifierSecours(), [])
  for (const code of ['env("LISTEN_ADDR", ":8080")', 'env("X_FFMPEG").unwrap_or_else(|| "ffmpeg".into())', 'get("X_JOURS")\n    .and_then(|v| v.parse().ok())\n    .unwrap_or(30)', 'std::env::var("X_DIR").unwrap_or_else(|_| "/data".into())'])
    assert.deepEqual(valeursDeSecours(code).map((a) => a.ligne), [1], code)
  for (const code of ['requise(&get, "LISTEN_ADDR")?', 'get("X_JETON").unwrap_or_default()', 'get("X_JOURS").unwrap_or(0)', '("X_NOM", "valeur")', 'let a = get("X_A")?; b.unwrap_or(3)', '#[cfg(test)]\nmod tests {\n    env("LISTEN_ADDR", ":8080")\n}'])
    assert.deepEqual(valeursDeSecours(code), [], code)
})

test('les fichiers de code sont vérifiés, chaque exception a sa raison', () => {
  for (const f of ['api/taniere/src/config.rs', 'deploy/web/docker-compose.web.yml', 'web/estompe/src/lib/config.ts', '.github/workflows/ci.yml', 'api/security/config/default.toml']) assert.ok(!ignore(f), f)
  for (const f of ['plbls.env', 'docs/a.md', 'web/estompe/src/lib/a.test.ts', 'api/taniere/src/testutil.rs']) assert.ok(ignore(f), f)
  assert.ok(EXCEPTIONS.every((e) => e.raison && e.fichier && e.ligne))
})

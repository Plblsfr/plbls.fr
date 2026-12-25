import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const script = join(dirname(fileURLToPath(import.meta.url)), 'ci-tags.sh');

async function depot(t) {
  const racine = await mkdtemp(join(tmpdir(), 'plbls-tags-'));
  t.after(() => rm(racine, { recursive: true }));
  const distant = join(racine, 'distant.git');
  const dir = join(racine, 'depot');
  execFileSync('git', ['init', '-q', '--bare', distant]);
  execFileSync('git', ['init', '-q', '-b', 'main', dir]);
  const git = (...args) => execFileSync('git', args, { cwd: dir, encoding: 'utf8' }).trim();
  git('config', 'user.email', 'test@plbls.fr');
  git('config', 'user.name', 'test');
  git('remote', 'add', 'origin', distant);
  const fusionner = async (branche, versions) => {
    git('switch', '-qc', branche);
    await writeFile(join(dir, '.version'), JSON.stringify(versions));
    git('add', '.');
    git('commit', '-qm', branche);
    git('switch', '-q', 'main');
    git('merge', '-q', '--no-ff', '-m', `Merge pull request #1 from Plblsfr/${branche}`, '-m', 'titre', branche);
    git('branch', '-qD', branche);
    return git('rev-parse', 'HEAD');
  };
  git('commit', '-q', '--allow-empty', '-m', 'base');
  return {
    git,
    fusionner,
    lancer: () => execFileSync('bash', [script], { cwd: dir, env: { ...process.env, GITHUB_REPOSITORY_OWNER: 'Plblsfr' }, stdio: ['ignore', 'ignore', 'ignore'] }),
    tags: () => Object.fromEntries(execFileSync('git', ['for-each-ref', 'refs/tags', '--format=%(refname:short) %(objecttype) %(*objectname)'], { cwd: distant, encoding: 'utf8' })
      .split('\n').filter(Boolean).map((l) => l.split(' ')).map(([nom, type, commit]) => [nom, `${type} ${commit}`])),
  };
}

test('fusion de la PR de version : un tag annoté par version nouvelle, sur le commit de fusion, sans toucher aux autres', async (t) => {
  const d = await depot(t);
  const ancienne = await d.fusionner('ci/version', { api: '1.0.0', app: '1.0.0', sablier: '1.0.0' });
  d.lancer();
  assert.deepEqual(d.tags(), {
    'estompe-api-v1.0.0': `tag ${ancienne}`, 'estompe-app-v1.0.0': `tag ${ancienne}`, 'sablier-v1.0.0': `tag ${ancienne}`,
  });
  const nouvelle = await d.fusionner('ci/version', { api: '1.0.0', app: '1.1.0', sablier: '1.0.0' });
  d.lancer();
  d.lancer();
  assert.deepEqual(d.tags(), {
    'estompe-api-v1.0.0': `tag ${ancienne}`, 'estompe-app-v1.0.0': `tag ${ancienne}`, 'estompe-app-v1.1.0': `tag ${nouvelle}`, 'sablier-v1.0.0': `tag ${ancienne}`,
  });
});

test('autre fusion : aucun tag, même si elle change .version', async (t) => {
  const d = await depot(t);
  await d.fusionner('feat/majeure', { app: '2.0.0' });
  d.lancer();
  assert.deepEqual(d.tags(), {});
});

test('run annulé par la file d’attente : la fusion suivante pose les tags sur la fusion de la PR de version', async (t) => {
  const d = await depot(t);
  const fusion = await d.fusionner('ci/version', { virage: '0.5.0' });
  await d.fusionner('feat/suite', { virage: '9.9.9' });
  d.lancer();
  assert.deepEqual(d.tags(), { 'virage-v0.5.0': `tag ${fusion}` });
});

test('tag refusé par le dépôt distant : le script échoue', async (t) => {
  const d = await depot(t);
  await d.fusionner('ci/version', { virage: '0.5.0' });
  d.git('remote', 'set-url', 'origin', '/nulle/part');
  assert.throws(d.lancer);
});

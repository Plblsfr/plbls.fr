import { test } from 'node:test'
import assert from 'node:assert/strict'
import { utilisable } from './ci-artefact.mjs'

test('seul un artefact du dépôt, construit sur develop ou main et encore présent, est repris', () => {
  const run = { repository_id: 1, head_repository_id: 1, head_branch: 'develop' }
  assert.ok(utilisable({ expired: false, workflow_run: run }))
  assert.ok(utilisable({ expired: false, workflow_run: { ...run, head_branch: 'main' } }))
  assert.ok(!utilisable({ expired: true, workflow_run: run }))
  assert.ok(!utilisable({ expired: false, workflow_run: { ...run, head_repository_id: 2 } }))
  assert.ok(!utilisable({ expired: false, workflow_run: { ...run, head_branch: 'feat/x' } }))
})

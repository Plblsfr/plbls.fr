import { describe, expect, it } from 'vitest'
import { INDEX_ATELIER_VIDE, ajouterUsage, appliquer, avancement, nomModele, texteActivite, type EtatOrchestre, basculerRole, changerEditeur, editeurDepuis, problemeRoles, rolesConnus, terminerTour, texteDuree, vitesse, commandeArret, commandeModele, commandePrompt, groupesModeles, lireCleModele, nomProjet, resumeOutil, resumerSession, texteResultat, type Flux, type SessionAtelier, type Tour } from './atelier'

const nouveau = (): { tours: Tour[]; flux: Flux } => ({ tours: [{ role: 'user', blocs: [{ genre: 'texte', texte: 'liste' }] }, { role: 'assistant', blocs: [] }], flux: { base: 0 } })

describe('Pi', () => {
  it('reconstruit texte, réflexion et appel d’outil avec son résultat', () => {
    const { tours, flux } = nouveau()
    const evs = [
      { type: 'message_start', message: { role: 'assistant', content: [] } },
      { type: 'message_update', assistantMessageEvent: { type: 'thinking_delta', contentIndex: 0, delta: 'je ' } },
      { type: 'message_update', assistantMessageEvent: { type: 'thinking_delta', contentIndex: 0, delta: 'regarde' } },
      { type: 'message_update', assistantMessageEvent: { type: 'toolcall_start', contentIndex: 1, id: 'c1', toolName: 'bash' } },
      { type: 'message_update', assistantMessageEvent: { type: 'toolcall_delta', contentIndex: 1, delta: '{"command":' } },
      { type: 'message_end', message: { role: 'assistant', stopReason: 'toolUse', content: [{ type: 'thinking', thinking: 'je regarde' }, { type: 'toolCall', id: 'c1', name: 'bash', arguments: { command: 'ls' } }] } },
      { type: 'tool_execution_end', toolCallId: 'c1', toolName: 'bash', result: { content: [{ type: 'text', text: 'a.txt' }] }, isError: false },
      { type: 'message_start', message: { role: 'assistant', content: [] } },
      { type: 'message_update', assistantMessageEvent: { type: 'text_delta', contentIndex: 0, delta: 'Un fichier.' } },
      { type: 'message_end', message: { role: 'assistant', stopReason: 'stop', content: [{ type: 'text', text: 'Un fichier.' }] } },
    ]
    for (const ev of evs) expect(appliquer('pi', tours, flux, ev)).toEqual({})
    expect(tours).toHaveLength(2)
    expect(tours[1].blocs).toEqual([
      { genre: 'reflexion', texte: 'je regarde' },
      { genre: 'outil', id: 'c1', nom: 'bash', entree: '{"command":"ls"}', sortie: 'a.txt', erreur: false },
      { genre: 'texte', texte: 'Un fichier.' },
    ])
    expect(appliquer('pi', tours, flux, { type: 'agent_settled', aborted: false })).toEqual({ fin: true })
  })

  it('remonte l’erreur du modèle, l’efface à la reprise et lit les réponses', () => {
    const { tours, flux } = nouveau()
    appliquer('pi', tours, flux, { type: 'message_end', message: { role: 'assistant', stopReason: 'error', errorMessage: 'Connection error.', content: [] } })
    expect(tours[1].erreur).toBe('Connection error.')
    appliquer('pi', tours, flux, { type: 'message_start', message: { role: 'assistant' } })
    expect(tours[1].erreur).toBeUndefined()
    expect(appliquer('pi', tours, flux, { type: 'response', command: 'get_state', success: true, data: { sessionId: 's1', model: { provider: 'estompe', id: 'q.gguf', name: 'Q' } } })).toEqual({ reprise: 's1', modele: { provider: 'estompe', id: 'q.gguf', name: 'Q' } })
    expect(appliquer('pi', tours, flux, { type: 'response', command: 'get_state', success: true, data: { sessionId: 's1', model: { provider: 'unknown', id: 'unknown' } } }).modele).toBeUndefined()
    expect(appliquer('pi', tours, flux, { type: 'response', command: 'get_available_models', success: true, data: { models: [{ provider: 'a', id: 'b' }] } })).toEqual({ modeles: [{ provider: 'a', id: 'b', name: undefined }] })
    expect(appliquer('pi', tours, flux, { type: 'response', command: 'prompt', success: false, error: 'refus' })).toEqual({ erreur: 'refus', fin: true })
  })
})

describe('Claude Code', () => {
  it('suit le flux partiel, les appels d’outils et le résultat', () => {
    const { tours, flux } = nouveau()
    expect(appliquer('claude', tours, flux, { type: 'system', subtype: 'init', session_id: 'abc', model: 'claude-opus-5-5' })).toEqual({ reprise: 'abc', modele: { provider: 'anthropic', id: 'claude-opus-5-5' } })
    const evs = [
      { type: 'stream_event', event: { type: 'message_start' } },
      { type: 'stream_event', event: { type: 'content_block_start', index: 0, content_block: { type: 'text', text: '' } } },
      { type: 'stream_event', event: { type: 'content_block_delta', index: 0, delta: { type: 'text_delta', text: 'Je lis.' } } },
      { type: 'stream_event', event: { type: 'content_block_start', index: 1, content_block: { type: 'tool_use', id: 't1', name: 'Read' } } },
      { type: 'stream_event', event: { type: 'content_block_delta', index: 1, delta: { type: 'input_json_delta', partial_json: '{"file_path"' } } },
      { type: 'assistant', message: { content: [{ type: 'tool_use', id: 't1', name: 'Read', input: { file_path: 'a.rs' } }] } },
      { type: 'user', message: { content: [{ type: 'tool_result', tool_use_id: 't1', content: [{ type: 'text', text: 'fn main() {}' }], is_error: false }] } },
      { type: 'stream_event', event: { type: 'message_start' } },
      { type: 'stream_event', event: { type: 'content_block_start', index: 0, content_block: { type: 'text', text: '' } } },
      { type: 'stream_event', event: { type: 'content_block_delta', index: 0, delta: { type: 'text_delta', text: 'Fini.' } } },
      { type: 'assistant', message: { content: [{ type: 'text', text: 'Fini.' }] } },
    ]
    for (const ev of evs) appliquer('claude', tours, flux, ev)
    expect(tours[1].blocs).toEqual([
      { genre: 'texte', texte: 'Je lis.' },
      { genre: 'outil', id: 't1', nom: 'Read', entree: '{"file_path":"a.rs"}', sortie: 'fn main() {}', erreur: false },
      { genre: 'texte', texte: 'Fini.' },
    ])
    expect(appliquer('claude', tours, flux, { type: 'result', subtype: 'success', is_error: false, result: 'Fini.' })).toEqual({ fin: true })
    expect(appliquer('claude', tours, flux, { type: 'result', subtype: 'error_during_execution', is_error: true })).toEqual({ fin: true })
    expect(tours[1].erreur).toBe('error_during_execution')
  })

  it('garde un texte envoyé sans flux partiel', () => {
    const { tours, flux } = nouveau()
    appliquer('claude', tours, flux, { type: 'assistant', message: { content: [{ type: 'text', text: 'API Error: 401' }] } })
    expect(tours[1].blocs).toEqual([{ genre: 'texte', texte: 'API Error: 401' }])
  })
})

describe('commun', () => {
  it('signale l’arrêt du processus avec ses erreurs seulement s’il a échoué', () => {
    const { tours, flux } = nouveau()
    expect(appliquer('pi', tours, flux, { type: 'estompe_fin', code: 1, erreurs: 'boum\n' })).toEqual({ fin: true, arret: true, erreur: 'boum' })
    expect(appliquer('claude', tours, flux, { type: 'estompe_fin', code: 0, erreurs: 'bavard' })).toEqual({ fin: true, arret: true, erreur: undefined })
  })

  it('écrit les commandes de chaque moteur', () => {
    expect(commandePrompt('pi', 'salut', false)).toEqual({ type: 'prompt', message: 'salut' })
    expect(commandePrompt('pi', 'stop', true)).toEqual({ type: 'prompt', message: 'stop', streamingBehavior: 'steer' })
    expect(commandePrompt('claude', 'salut', true)).toEqual({ type: 'user', message: { role: 'user', content: 'salut' } })
    expect(commandeArret('pi', 'x')).toEqual({ type: 'abort' })
    expect(commandeArret('claude', 'x')).toEqual({ type: 'control_request', request_id: 'x', request: { subtype: 'interrupt' } })
  })

  it('résume outils, résultats, projets et index', () => {
    expect(resumeOutil({ genre: 'outil', id: '', nom: 'bash', entree: '{"command":"cargo  test"}' })).toBe('cargo test')
    expect(resumeOutil({ genre: 'outil', id: '', nom: 'x', entree: '{"comm' })).toBe('{"comm')
    expect(texteResultat([{ type: 'text', text: 'a' }, { type: 'image' }, 'b'])).toBe('a\n[image]\nb')
    expect(texteResultat({ content: 'c' })).toBe('c')
    expect(nomProjet('E:\\plbls\\plbls.fr\\')).toBe('plbls.fr')
    const s: SessionAtelier = { id: '1', titre: 'T', harnais: 'pi', dossier: 'D', modele: '', toutAutoriser: false, tours: [], maj: 5 }
    const index = resumerSession({ ...INDEX_ATELIER_VIDE, sessions: [{ id: '2', titre: 'U', harnais: 'claude', dossier: 'D', maj: 9 }, { id: '1', titre: 'vieux', harnais: 'pi', dossier: 'D', maj: 1 }] }, s)
    expect(index.sessions.map((x) => [x.id, x.titre])).toEqual([['2', 'U'], ['1', 'T']])
  })

  it('regroupe les modèles et écrit le changement de modèle', () => {
    const groupes = groupesModeles([{ valeur: 'llama.cpp/qwen', label: 'Qwen' }], [{ provider: 'llama.cpp', id: 'qwen' }, { provider: 'anthropic', id: 'claude-x', name: 'Claude X' }, { provider: 'openai', id: 'gpt' }, { provider: 'anthropic', id: 'claude-y' }])
    expect(groupes).toEqual([
      { groupe: 'Sur cet ordinateur', options: [{ valeur: 'llama.cpp/qwen', label: 'Qwen' }] },
      { groupe: 'anthropic', options: [{ valeur: 'anthropic/claude-x', label: 'Claude X' }, { valeur: 'anthropic/claude-y', label: 'claude-y' }] },
      { groupe: 'openai', options: [{ valeur: 'openai/gpt', label: 'gpt' }] },
    ])
    expect(lireCleModele('openrouter/meta/llama-4')).toEqual({ provider: 'openrouter', id: 'meta/llama-4' })
    expect(lireCleModele('')).toBeNull()
    expect(commandeModele('pi', 'llama.cpp/qwen', 'r')).toEqual({ type: 'set_model', provider: 'llama.cpp', modelId: 'qwen' })
    expect(commandeModele('pi', '', 'r')).toBeNull()
    expect(commandeModele('claude', 'opus', 'r')).toEqual({ type: 'control_request', request_id: 'r', request: { subtype: 'set_model', model: 'opus' } })
    expect(commandeModele('claude', '', 'r')).toEqual({ type: 'control_request', request_id: 'r', request: { subtype: 'set_model' } })
  })

  it('mesure durée, jetons écrits et vitesse de chaque réponse', () => {
    const pi = nouveau()
    pi.tours[1].debut = 1000
    appliquer('pi', pi.tours, pi.flux, { type: 'message_start', message: { role: 'assistant' } }, 2000)
    appliquer('pi', pi.tours, pi.flux, { type: 'message_end', message: { role: 'assistant', stopReason: 'toolUse', content: [], usage: { output: 40 }, durationMs: 2000 } }, 9000)
    appliquer('pi', pi.tours, pi.flux, { type: 'message_start', message: { role: 'assistant' } }, 10000)
    appliquer('pi', pi.tours, pi.flux, { type: 'message_end', message: { role: 'assistant', stopReason: 'stop', content: [], usage: { output: 60 } } }, 12000)
    terminerTour(pi.tours, 13500)
    expect(pi.tours[1].mesures).toEqual({ sortie: 100, generation: 4000, duree: 12500 })
    expect(vitesse(pi.tours[1].mesures)).toBe(25)
    const claude = nouveau()
    appliquer('claude', claude.tours, claude.flux, { type: 'result', subtype: 'success', is_error: false, duration_api_ms: 8000, usage: { output_tokens: 400 } })
    expect(vitesse(claude.tours[1].mesures)).toBe(50)
    expect(vitesse({ sortie: 0, generation: 10 })).toBeNull()
    expect(vitesse(undefined)).toBeNull()
    terminerTour([{ role: 'user', blocs: [] }])
    expect(texteDuree(4250)).toBe('4,3 s')
    expect(texteDuree(42000)).toBe('42 s')
    expect(texteDuree(125000)).toBe('2 min 05')
  })
})

describe('mode orchestré', () => {
  const locaux = ['llama.cpp/qwen', 'llama.cpp/gemma']
  const vide = { dev: [], review: [], controle: [] }

  it('devine l’éditeur depuis le nom du GGUF', () => {
    expect(editeurDepuis('Qwen3-Coder-30B-A3B-Instruct-Q4_K_M.gguf')).toBe('Qwen')
    expect(editeurDepuis('Devstral-Small-2507-Q4_K_M.gguf')).toBe('Mistral')
    expect(editeurDepuis('gemma-3-12b-it-Q4_0.gguf')).toBe('Google')
    expect(editeurDepuis('Meta-Llama-3.1-8B.gguf')).toBe('Meta')
    expect(editeurDepuis('gpt-oss-20b.gguf')).toBe('OpenAI')
    expect(editeurDepuis('inconnu.gguf')).toBe('')
  })

  it('bascule les rôles et renomme l’éditeur partout', () => {
    let r = basculerRole(vide, 'dev', 'llama.cpp/qwen', 'Qwen')
    r = basculerRole(r, 'review', 'llama.cpp/qwen', 'Qwen')
    expect(r.dev).toEqual([{ modele: 'llama.cpp/qwen', editeur: 'Qwen' }])
    r = changerEditeur(r, 'llama.cpp/qwen', 'Alibaba')
    expect([r.dev[0].editeur, r.review[0].editeur]).toEqual(['Alibaba', 'Alibaba'])
    expect(basculerRole(r, 'dev', 'llama.cpp/qwen', 'x').dev).toEqual([])
  })

  it('exige les trois rôles et un relecteur d’un autre éditeur', () => {
    const qwen = { modele: 'llama.cpp/qwen', editeur: 'Qwen' }
    const gemma = { modele: 'llama.cpp/gemma', editeur: 'Google' }
    expect(problemeRoles(vide, locaux)).toMatch(/rôle Écriture/)
    expect(problemeRoles({ dev: [qwen], review: [{ ...qwen, editeur: ' qwen ' }], controle: [gemma] }, locaux)).toMatch(/autre éditeur que Qwen/)
    expect(problemeRoles({ dev: [qwen], review: [gemma], controle: [{ ...gemma, editeur: '' }] }, locaux)).toMatch(/éditeur de gemma/)
    expect(problemeRoles({ dev: [qwen], review: [gemma], controle: [gemma] }, locaux)).toBe('')
    expect(problemeRoles({ dev: [qwen], review: [gemma], controle: [gemma] }, ['llama.cpp/qwen'])).toMatch(/rôle Relecture/)
    expect(rolesConnus({ dev: [qwen], review: [gemma], controle: [] }, ['llama.cpp/qwen'])).toEqual({ dev: [qwen], review: [], controle: [] })
  })

  it('parle à Claude Code comme une session Claude', () => {
    expect(commandePrompt('orchestre', 'go', false)).toEqual({ type: 'user', message: { role: 'user', content: 'go' } })
    expect(commandeArret('orchestre', 'r1')).toEqual({ type: 'control_request', request_id: 'r1', request: { subtype: 'interrupt' } })
  })
})

describe('suivi', () => {
  it('lit les limites de l’abonnement et additionne l’usage tour par tour', () => {
    const { tours, flux } = nouveau()
    const r = appliquer('orchestre', tours, flux, { type: 'rate_limit_event', rate_limit_info: { status: 'allowed', unifiedWindows: { five_hour: { utilization: 0.13, resetsAt: 1797775800, status: 'allowed' }, seven_day: { utilization: 0.58, resetsAt: 1797843600, status: 'allowed' } } } }, 5)
    expect(r.abonnement).toEqual({ statut: 'allowed', maj: 5, fenetres: [{ nom: 'five_hour', utilisation: 0.13, reprise: 1797775800000, statut: 'allowed' }, { nom: 'seven_day', utilisation: 0.58, reprise: 1797843600000, statut: 'allowed' }] })
    expect(appliquer('orchestre', tours, flux, { type: 'system', subtype: 'init', session_id: 's', apiKeySource: 'none' }).source).toBe('none')
    const usage = appliquer('orchestre', tours, flux, { type: 'result', modelUsage: { 'claude-opus-5-5': { inputTokens: 2, outputTokens: 10, cacheReadInputTokens: 100, costUSD: 0.5 } } }).usage
    const cumul = ajouterUsage(ajouterUsage({}, usage), { 'claude-opus-5-5': { outputTokens: 5, costUSD: 0.25 } })
    expect(cumul).toEqual({ 'claude-opus-5-5': { entree: 2, sortie: 15, cache: 100, cout: 0.75, tours: 2 } })
  })

  it('résume l’avancement et l’activité', () => {
    const t = (id: string, statut: EtatOrchestre['taches'][string]['statut']) => ({ id, consigne: '', modele: 'llama.cpp/qwen', editeur: 'Qwen', tours: 0, statut, relecteur: null })
    const etat: EtatOrchestre = { taches: { t1: t('t1', 'ok'), t2: t('t2', 'dev'), t3: t('t3', 'a_corriger'), t4: t('t4', 'fusionnee') }, ordre: ['t1', 't2', 't3', 't4'], activite: { outil: 'developper', tache: 't2', modele: 'llama.cpp/qwen3-coder', role: 'dev', debut: 0 }, modeles: {}, usageClaude: {}, controles: [] }
    expect(avancement(etat)).toMatchObject({ total: 4, validees: 2, enCours: 1, aCorriger: 1, echecs: 0 })
    expect(avancement(null).total).toBe(0)
    expect(texteActivite(etat.activite!)).toBe('qwen3-coder code t2')
    expect(nomModele('claude-opus-5-5')).toBe('Opus 5.5')
    expect(nomModele('claude/haiku')).toBe('Haiku')
  })
})

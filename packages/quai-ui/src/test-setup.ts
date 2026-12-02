import { clientFetch, messageErreur } from './client'
import { installerHoteQuai, type ComposantsQuai } from './hote'

installerHoteQuai({
  client: clientFetch({ base: '', credentials: 'include' }),
  notifications: { ok: () => {}, info: () => {}, error: () => {}, fail: () => {} },
  confirmer: async () => true,
  messageErreur,
  navigation: { lien: (section, id) => `#/quai${section ? `/${section}` : ''}${id ? `/${encodeURIComponent(id)}` : ''}`, aller: () => {} },
  composants: {} as ComposantsQuai,
})

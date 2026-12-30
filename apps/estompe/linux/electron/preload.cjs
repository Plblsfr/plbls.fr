const { contextBridge, ipcRenderer } = require('electron')

contextBridge.exposeInMainWorld('__TAURI_INTERNALS__', {
  async invoke(commande, args, options) {
    const { resultat, erreur } = await ipcRenderer.invoke('commande', commande, args, options)
    if (erreur !== undefined) throw erreur
    return resultat
  },
})
contextBridge.exposeInMainWorld('plblsLinux', {
  wayland: process.env.XDG_SESSION_TYPE === 'wayland',
  ecouter(nom, rappel) {
    const recevoir = (_, evenement, donnees) => { if (evenement === nom) rappel(donnees) }
    ipcRenderer.on('evenement', recevoir)
    return () => { ipcRenderer.off('evenement', recevoir) }
  },
})

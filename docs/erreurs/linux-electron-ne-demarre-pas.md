# App Linux : fenêtre jamais ouverte

- **Symptôme** : le processus tourne, aucune fenêtre ne s'ouvre, aucun message.
- **Cause** : `await app.whenReady()` au premier niveau d'un module. Electron attend la fin du module pour être prêt.
- **À faire** : `app.whenReady().then(…)`.
- **Contrôle** : `apps/estompe/linux/scripts/essai.mjs`.
- **Où** : `apps/estompe/linux/electron/main.mjs`

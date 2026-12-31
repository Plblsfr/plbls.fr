# Tanière ne répond pas dans l'appli Android, alors que Tailscale est connecté

- **Symptôme** : « Tanière ne répond pas » dans l'appli, alors que le site s'ouvre dans le navigateur du même téléphone.
- **Cause** : pas encore trouvée. L'appli cachait la raison donnée par Android. Un profil professionnel sans Tailscale donne le même écran, car un VPN ne sert que son profil.
- **À faire** : lire la dernière ligne de l'écran (adresse et raison) avant de chercher. Ne jamais remplacer une erreur par une supposition.
- **Contrôle** : `AbsenceTest.kt` pour le choix du message
- **Où** : `apps/taniere/android/app/src/main/java/fr/plbls/taniere/{Absence,Ecran}.kt`

# Tanière ne répond pas dans l'appli Android, alors que Tailscale est connecté

- **Symptôme** : « Tanière ne répond pas » dans l'appli, avec la clé du VPN et une mallette dans la barre d'état. Le site s'ouvre dans le navigateur.
- **Cause** : l'appli est dans le profil professionnel, Tailscale est connecté dans le profil personnel. Un VPN ne sert que son profil ; la clé s'affiche dès qu'un des deux en a un.
- **À faire** : mettre l'appli et Tailscale dans le même profil. Dans le code, dire ce qui manque au lieu de supposer.
- **Contrôle** : `AbsenceTest.kt`
- **Où** : `apps/taniere/android/app/src/main/java/fr/plbls/taniere/{Absence,Ecran}.kt`

# Tanière ne répond pas dans l'appli Android, alors que Tailscale est connecté

- **Symptôme** : « Tanière ne répond pas », `net::ERR_CONNECTION_RESET`, en 5G. Le site s'ouvre dans Firefox sur le même téléphone.
- **Cause** : le téléphone reçoit deux adresses, une IPv6 publique puis l'IPv4 de Tailscale. L'appli prend la première, hors de Tailscale, et la connexion est coupée.
  Origine la plus probable : le DNS64 de l'opérateur, qui fabrique une IPv6 pour tout nom qui n'a qu'une IPv4. Sinon : un enregistrement AAAA public.
- **À faire** : dans Tailscale › DNS, un serveur de noms public limité au domaine (split DNS), et aucun AAAA public sur les noms privés. Dans l'appli, lire la dernière ligne de l'écran avant de chercher.
- **Contrôle** : aucun automatique ; `AbsenceTest.kt` pour le choix du message
- **Où** : console de Tailscale ; `apps/taniere/android/app/src/main/java/fr/plbls/taniere/{Absence,Ecran}.kt`

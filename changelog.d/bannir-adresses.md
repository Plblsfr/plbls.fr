- [x] Bannir une adresse IP depuis Tanière. Un bouton dans le Journal et la page Sécurité, une liste pour débannir ; Cloudflare bloque les sites, CrowdSec le reste du VPS. Non vérifié : le vrai Cloudflare et le vrai CrowdSec.

## Note
Rien

## Déploiement
- Avant : créer un jeton Cloudflare « Zone › Firewall Services › Edit », limité au domaine
- Après : mettre à jour l'agent du VPS, en `root`, depuis une copie du dépôt à jour
  ```bash
  install -m 755 scripts/sentinelle/vps.sh /opt/sentinelle-vps/vps.sh
  install -m 644 scripts/sentinelle/vps.jq /opt/sentinelle-vps/vps.jq
  systemctl start sentinelle-vps.service && systemctl status sentinelle-vps.service --no-pager
  ```

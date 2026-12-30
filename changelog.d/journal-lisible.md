- [x] Journal de Tanière en clair. Chaque ligne est une phrase, rangée par jour ; une connexion dit l'appareil, le moyen, la durée si l'adresse est nouvelle, et montre ce qui a été fait pendant. Les alertes des dernières 24 heures sont en haut. Non fait : pays d'une adresse. Non vérifié : agent sur le vrai VPS.

## Note
Rien

## Déploiement
- Après : mettre à jour l'agent du VPS, en `root`, depuis une copie du dépôt à jour
  ```bash
  install -m 755 scripts/sentinelle/vps.sh /opt/sentinelle-vps/vps.sh
  install -m 644 scripts/sentinelle/vps.jq /opt/sentinelle-vps/vps.jq
  systemctl start sentinelle-vps.service && systemctl status sentinelle-vps.service --no-pager
  ```

- [x] Sentinelle : agent du VPS avec systemd 259. `journalctl` y refuse `--since` avec `--cursor-file` : le premier envoi échouait. Au premier lancement, le script part de la dernière ligne du journal. Non vérifié : un vrai systemd 259.

## Note
Rien

## Déploiement
- Après : mettre à jour l'agent du VPS, en root, si ce n'est pas déjà fait

  ```bash
  curl -fsSL https://raw.githubusercontent.com/Plblsfr/plbls.fr/main/scripts/sentinelle/vps.sh -o /opt/sentinelle-vps/vps.sh && systemctl start sentinelle-vps.service
  ```

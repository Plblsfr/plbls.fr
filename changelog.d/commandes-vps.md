- [x] Les commandes tapées sur le VPS dans le journal de Tanière. Qui, en tant que qui, dans quel dossier ; aussi dans « Ce qui a été fait pendant ». Les mots de passe reconnus sont masqués. Non fait : les commandes internes du shell, comme `cd`. Non vérifié : agent sur le vrai VPS.

## Note
Rien

## Déploiement
- Après : sur le VPS, en `root`, depuis une copie du dépôt à jour
  ```bash
  apt install auditd
  install -m 755 scripts/sentinelle/vps.sh /opt/sentinelle-vps/vps.sh
  install -m 644 scripts/sentinelle/{vps,commandes}.jq /opt/sentinelle-vps/
  install -m 640 deploy/sentinelle/vps/sentinelle-vps.rules /etc/audit/rules.d/ && augenrules --load
  systemctl start sentinelle-vps.service && systemctl status sentinelle-vps.service --no-pager
  ```

# `ausearch --checkpoint` saute des évènements

- **Symptôme** : Des commandes sont dans `/var/log/audit/audit.log`, mais n'arrivent jamais dans le journal de Tanière.
- **Cause** : `auditd` écrit par paquets, et le repère d'`ausearch` avance au-delà d'évènements encore jamais rendus.
- **À faire** : Relire depuis une heure un peu avant le dernier évènement reçu, et écarter ceux déjà lus par leur identifiant.
- **Contrôle** : Aucun automatique, il faut un vrai `auditd` : plusieurs connexions SSH de suite, un relevé après chacune, chaque commande reçue une seule fois.
- **Où** : `scripts/sentinelle/vps.sh` (`commandes`), `scripts/sentinelle/commandes.jq` (`vus`, `dernier`)

# Configurer le VPS

Un seul script, pour un serveur vierge, une installation interrompue ou un serveur en production. Ubuntu, en root.

```sh
git clone --depth 1 --filter=blob:none --sparse https://github.com/Plblsfr/plbls.fr.git && cd plbls.fr
git sparse-checkout set deploy scripts/vps scripts/sentinelle   # 3 Mo au lieu de 67
sudo scripts/vps/configurer.sh               # regarde, ne change rien
sudo scripts/vps/configurer.sh --appliquer   # pose ce qui manque
```

Le script seul ne suffit pas : il pose des fichiers du dépôt et lit les réseaux dans les composes.

Il s'arrête à la première erreur. Relancer la même commande reprend où il en était : chaque étape regarde l'état réel du serveur.

```mermaid
flowchart LR
  A[Étape] --> B{Déjà bon ?}
  B -->|oui| S[Suivante]
  B -->|non| C{Un conteneur autre que Coolify existe ?}
  C -->|non, serveur neuf| P[Posé]
  C -->|oui, en service| D{Peut gêner ?}
  D -->|non| P
  D -->|un peu| Q[Demandé, non par défaut]
  D -->|beaucoup| V[Seulement signalé]
```

| Étape | Serveur neuf | En service |
|---|---|---|
| Paquets absents, réseaux Docker, agent de Sentinelle | posé | posé |
| Docker, Coolify, Tailscale, NAS, CrowdSec, outils privés | posé | demandé |
| Fichier différent de celui du dépôt | montré, demandé | montré, demandé |
| Pare-feu UFW, verrou Cloudflare | posé | signalé |
| Connexion SSH par clé seulement | demandé | signalé |
| Dossiers et volumes de données | posé | ignoré : un volume vide cacherait une perte |

- **Valeurs du serveur** : demandées une fois, gardées dans `/etc/plbls-vps.conf`, lisible par root. Le jeton de Sentinelle n'est que dans `/etc/sentinelle-vps.env`.
- **Pare-feu** : il se coupe seul au bout de cinq minutes si une deuxième connexion SSH n'est pas confirmée.
- **Fichier remplacé** : l'ancien est dans `/var/backups/plbls-vps`.
- Adresses des installeurs et réglages publics : [`vps.env`](vps.env).

## Ensuite, sur un serveur neuf

Le script ne crée pas les ressources de Coolify et ne restaure aucune donnée.

1. Créer le compte de Coolify : `ssh -L 8000:localhost:8000 <serveur>`, puis `http://localhost:8000`.
2. Proxy de Coolify : certificats par le DNS de Cloudflare (`certResolver` nommé `letsencrypt`), adresses de Cloudflare dans `forwardedHeaders.trustedIPs`, réseau `prive-net` ajouté.
3. Relancer le script : il pose alors les routes privées.
4. Vault, puis `socle/`, restaurer les bases ([`BACKUP.md`](../../docs/estompe/BACKUP.md)), `medias/` et `applis/`. Les noms choisis pendant le script (`/etc/plbls-vps.conf`) sont à recopier dans les variables des ressources.
5. Relancer le script une dernière fois : Sentinelle répond, il pose son agent et demande `SENTINELLE_TOKEN`. Avant, ou avec une Sentinelle trop ancienne, il laisse l'agent tel quel.

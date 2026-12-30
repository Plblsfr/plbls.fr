# Vigie

Page d'état publique : ce qui marche, ce qui est en panne, 90 jours de disponibilité. Les surveillances se règlent dans [Tanière](../taniere/README.md), Machines. Logo : [`logo/vigie.svg`](logo/vigie.svg).

```mermaid
stateDiagram-v2
  [*] --> EnLigne
  EnLigne --> Doute : 1 échec
  Doute --> EnLigne : réussite
  Doute --> EnPanne : 2e échec, incident daté du premier
  EnPanne --> EnLigne : réussite, fin de l'incident
```

Code : [`api/vigie`](../../api/vigie/README.md) et [`web/vigie`](../../web/vigie). Routes : [`openapi.yaml`](openapi.yaml).

| Réglage | Valeurs |
|---|---|
| Type | site ou API, ou port TCP (`hôte:port`) |
| Fréquence, délai | 30 secondes à 1 heure ; 1 à 30 secondes |
| Code attendu | vide : tout 2xx, après 3 redirections au plus ; un 3xx est vérifié sans être suivi |
| Texte attendu | dans le premier Mio, facultatif |
| Visibilité | page publique, ou administration seulement |

- La page publique ne montre jamais une adresse ni le détail d'une erreur.
- Changer l'adresse ou le type, ou mettre en pause, remet l'état à zéro et garde l'historique. Supprimer efface tout.
- Vigie tourne sur le serveur qu'elle surveille : si le serveur tombe, elle tombe aussi. Elle n'envoie aucune alerte.

## Mise en service

1. Base `vigie` sur le PostgreSQL partagé (les tables sont créées au démarrage).
2. `TANIERE_TOKEN` (`secret/commun`) dans les variables de la stack.
3. Domaine `status.plbls.fr` vers `vigie` port 8080 (enregistrement DNS et reverse proxy).

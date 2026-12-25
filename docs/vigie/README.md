# Vigie

Page d'état des services de plbls.fr, sur `https://status.plbls.fr` : ce qui fonctionne, ce qui est en panne, la disponibilité jour par
jour sur 90 jours et les derniers incidents. Les surveillances se gèrent dans l'Administration d'Estompe, sur plbls.fr.

## Page publique

Ouverte à tous, sans compte. Elle ne montre que les surveillances marquées visibles, avec leur nom, leur groupe et leur temps de réponse,
jamais leur adresse ni le détail d'une erreur. Elle se met à jour toutes les 30 secondes.

## Administration

La section « surveillances » de l'Administration d'Estompe (`https://plbls.fr/#/admin/vigie`) apparaît avec la permission aegis `vigie:admin`
(« Administrer les surveillances », fermée par défaut), si l'image web a `VIGIE_PUBLIC_URL`. On y ajoute, modifie,
met en pause et supprime les surveillances :

| Réglage | Valeurs |
|---|---|
| Type | site ou API (`http://`, `https://`), port TCP (`hôte:port`) |
| Fréquence | de 30 secondes à 1 heure |
| Délai maximal | 1 à 30 secondes, au-delà la vérification échoue |
| Code HTTP attendu | un code précis ; vide : tout code 2xx, après 3 redirections au plus ; un code 3xx : la redirection elle-même est vérifiée, sans être suivie |
| Texte attendu | cherché dans le premier Mio de la réponse, facultatif |
| Visibilité | page publique, ou administration seulement |

Une adresse interne à la stack est acceptée (`http://aegis:8080/healthz`) : seuls les administrateurs peuvent en ajouter.

## Règles

- Un service est « en panne » après 2 échecs de suite ; l'incident commence au premier. Il se termine à la première réussite.
- La disponibilité est la part des vérifications réussies. Les jours suivent le fuseau Europe/Paris ; un jour sans mesure reste vide.
- Changer l'adresse ou le type, mettre en pause ou reprendre remet l'état à zéro et clôt l'incident en cours. L'historique est gardé.
- Supprimer une surveillance efface son historique.

## Limites

- Vigie tourne sur le même serveur que les services qu'elle surveille : si le serveur ou son réseau tombe, la page tombe avec lui.
- Aucune alerte n'est envoyée en cas de panne.

## Mise en service

1. Base `vigie` sur le PostgreSQL partagé (les tables sont créées au démarrage).
2. `AEGIS_TOKEN_VIGIE` dans Vault (`secret/vigie`) et dans les variables de la stack, lue par Vigie et par aegis : redéployer les deux.
3. Domaine `status.plbls.fr` vers `vigie` port 8080 (enregistrement DNS et reverse proxy).
4. Donner la permission `vigie:admin` dans Administration › accès d'Estompe.

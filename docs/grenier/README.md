# Grenier

Suivi du serveur de stockage de plbls.fr (le NAS, une Raspberry Pi 4), que plusieurs services peuvent utiliser. Le NAS envoie ses mesures,
Grenier les garde 30 jours, l'Administration d'Estompe les affiche. Routes : [`openapi.yaml`](openapi.yaml). Code : [`api/grenier`](../../api/grenier/README.md).

## Envoi

Le NAS appelle `POST https://api.plbls.fr/grenier/measurements` toutes les 60 s avec `Authorization: Bearer <GRENIER_NAS_TOKEN>`. Une mesure est
datée à sa réception : l'horloge du NAS peut être fausse après un démarrage. Le script du NAS n'est pas dans ce dépôt.

## Affichage

La section « NAS » de l'Administration (`https://plbls.fr/#/admin/grenier`) apparaît avec la permission aegis `grenier:admin` (« Voir l'état du
NAS », fermée par défaut), si l'image web a `GRENIER_PUBLIC_URL`. Elle se met à jour toutes les 60 s tant que la page est visible.
Code : `web/estompe/src/sections/grenier`.

| Couleur | Causes |
|---|---|
| Orange | Pi à 70 °C ou plus, ou bridée en ce moment ; disque à 45 °C ou plus, ou avec des secteurs réalloués ou en attente ; volume plein à plus de 85 % ; onduleur sur secteur dans un état autre que `OL` seul (`OL CHRG`) ; valeur illisible |
| Rouge | disque à 50 °C ou plus, ou refusé par SMART ; erreur btrfs ; onduleur qui n'est plus sur secteur ; aucune mesure depuis 5 minutes |

Chaque appareil a sa ligne : état, valeur, petite courbe avec sa limite en pointillés. Une ligne en orange ou en rouge s'ouvre d'elle-même ;
les autres au toucher, avec le détail et la grande courbe.

Les courbes montrent les températures et la place libre sur 24 h (un point par 5 min) ou 30 jours (un point par 2 h), avec la température la
plus haute et la place libre la plus basse de chaque intervalle. Grenier n'envoie aucune alerte : le NAS envoie lui-même ses mails.

## Mise en service

1. Base `grenier` sur le PostgreSQL partagé (les tables sont créées au démarrage).
2. `AEGIS_TOKEN_GRENIER` et `GRENIER_NAS_TOKEN` dans Vault (`secret/grenier`) et dans les variables de la stack. Le premier est lu aussi par
   aegis : redéployer aegis et Grenier.
3. Route `api.plbls.fr/grenier` vers `grenier-api` port 8080, chemin retiré avant de transmettre.
4. Permission `grenier:admin` dans Administration › accès d'Estompe.
5. La valeur de `GRENIER_NAS_TOKEN` dans le script du NAS.

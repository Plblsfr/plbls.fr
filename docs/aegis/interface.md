# Interface d'administration

Les droits se règlent dans [Tanière](../taniere/README.md), ouverte par le rôle Keycloak `administrateur`. Tanière appelle directement
`/v1/admin/*` d'aegis, avec son jeton.

| Page | Contenu |
| --- | --- |
| **Droits** | Un rôle à la fois : qui le porte, un interrupteur par service, le détail des permissions d'un service ouvert. Purge des permissions obsolètes |
| **Personnes** | Annuaire (e-mail, nom ou sub), d'abord les comptes qui ne peuvent pas entrer |
| Personnes › fiche | Ce que la personne peut utiliser et d'où ça vient, rôles, exceptions qui ne concernent qu'elle, historique, copie des droits d'un autre compte, suspension, retrait de tous les droits |

Le refus l'emporte toujours ([fonctionnement.md](fonctionnement.md), « Règle de calcul »). Les groupes existants gardent leur effet, mais ne se gèrent plus ici.

Dans Plbls, l'interface masque ce que le compte n'a pas : bouton GIF, création ou adhésion à un serveur, avatar, dessin ; les droits de
serveur renvoyés par l'API sont déjà plafonnés (partage d'écran, caméra, envoi…).

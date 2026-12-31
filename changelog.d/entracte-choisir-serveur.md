- [x] Entracte sur Android : chacun choisit son serveur. L'appli est livrée sans adresse d'Entracte. Un autre serveur que celui de Plbls a sa propre connexion et ne reçoit jamais le jeton Plbls. Le site et les applis d'ordinateur ne changent pas. Non vérifié : sur un vrai téléphone.

## Note
- Nouveauté : Entracte sur Android : à la première ouverture, indiquez l'adresse de votre serveur pour retrouver vos films.

## Déploiement
- Avant : redéployer Entracte avant de livrer l'appli Android, qui appelle sa nouvelle route `/connexion`
- Après : donner aux utilisateurs Android l'adresse du serveur Entracte à saisir (`ENTRACTE_PUBLIC_URL`)

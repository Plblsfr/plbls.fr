# aegis : « la passerelle a répondu 400 » toutes les 15 minutes

- **Symptôme** : L'annuaire des comptes n'est plus synchronisé.
- **Cause** : `GATEWAY__INTERNAL__LIST_ALL` manquait, la passerelle refusait la liste complète.
- **À faire** : Garder cette variable à `true` dans `plbls.env`. Si l'erreur devient 502, donner `view-users` au compte de service de la passerelle.
- **Où** : PR 818

# « Coolify ne répond pas » alors qu'il refuse

- **Symptôme** : Machines › Serveur et l'essai des sauvegardes échouent, Déploiement et Variables marchent.
- **Cause** : l'interface remplaçait la raison de toute erreur 502 par une phrase vague. Cause probable du refus : un jeton limité à des projets, que Coolify bloque sur `/servers` et `/s3-storages`.
- **À faire** : lire la raison affichée. Donner au jeton de `COOLIFY_TOKEN` toutes les ressources de l'équipe.
- **Contrôle** : `un_jeton_limite_a_des_projets_se_dit`, `web/socle/lib/ui.test.ts`
- **Où** : `web/socle/lib/ui.ts`, `api/taniere/src/coolify.rs`

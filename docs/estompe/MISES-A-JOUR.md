# Mettre à jour une image tierce

LiveKit, Redis et speaches sont épinglés par version **et** empreinte (`image:tag@sha256:…`), pour qu'une version piégée en amont ne s'exécute pas. Renovate propose les mises à jour.

À la main :

1. Choisir la version et lire son empreinte : `docker manifest inspect <image>:<tag>`.
2. Changer les deux ensemble dans `deploy/{applis,medias,socle}/`.
3. Redéployer, puis vérifier le vocal, la connexion et la transcription.

En production, fixer `ESTOMPE_TAG` et `WEB_TAG` sur une version plutôt que `latest`. PostgreSQL se met à jour dans `deploy/socle/postgres.yml`. S'il passe sur une autre machine, ajouter `?sslmode=verify-full` à `DATABASE_URL`.

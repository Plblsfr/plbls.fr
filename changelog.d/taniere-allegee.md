- [x] Tanière ne dépend plus d'Estompe ni de Sablier. Leur administration revient dans Plbls et dans Stats. Tanière garde les droits, les demandes d'accès et les signalements. Suspendre un compte y vaut maintenant pour tout Plbls. Non fait : reprise automatique des anciens signalements, demandes d'accès et suspensions ; les anciennes tables d'Estompe restent ; une app pas à jour ne peut plus envoyer de signalement. Non vérifié : vrai Keycloak, apps natives, production.

## Note
- Amélioration : Signalements : la réponse à votre signalement se lit dans « Mes signalements ». Mettez l'application à jour pour en envoyer.

## Déploiement
- Avant : ouvrir au public le port 8081 de `taniere`, au chemin `/taniere` des API, préfixe retiré (le port 8080 reste derrière Tailscale)
- Après : copier les demandes d'accès d'Estompe vers aegis (relancer ne crée pas de doublon)
  ```sh
  PG=$(docker ps --format '{{.Names}}' | grep '^postgres-')
  docker exec "$PG" psql -U plbls -d estompe -c "COPY (SELECT id, sub, CASE service WHEN 'films' THEN 'entracte' WHEN 'stats' THEN 'sablier' WHEN 'voyages' THEN 'escale' ELSE service END || ':access', name, created_at, refused_at FROM access_requests) TO STDOUT" | docker exec -i "$PG" psql -U plbls -d aegis -c "CREATE TEMP TABLE t (id uuid, sub text, permission text, name text, created_at timestamptz, refused_at timestamptz)" -c "COPY t FROM STDIN" -c "INSERT INTO access_requests (id, sub, permission, name, created_at, refused_at) SELECT * FROM t ON CONFLICT DO NOTHING"
  ```
- Après : copier les signalements d'Estompe vers Tanière, sans leurs images (relancer ne crée pas de doublon)
  ```sh
  PG=$(docker ps --format '{{.Names}}' | grep '^postgres-')
  docker exec "$PG" psql -U plbls -d estompe -c "COPY (SELECT r.id, u.keycloak_sub, u.pseudo, r.created_at, 'estompe', r.title, r.description, r.category, r.platform, r.tech, r.logs, r.status, r.duplicate_of, r.notes, r.replies, r.seen FROM reports r JOIN users u ON u.id = r.author_id) TO STDOUT" | docker exec -i "$PG" psql -U plbls -d taniere -c "CREATE TEMP TABLE t (LIKE signalements)" -c "COPY t FROM STDIN" -c "INSERT INTO signalements SELECT * FROM t ON CONFLICT DO NOTHING"
  ```
- Après : lister les comptes suspendus dans Estompe, puis les suspendre de nouveau dans Tanière (d'ici là, ils peuvent revenir)
  ```sh
  PG=$(docker ps --format '{{.Names}}' | grep '^postgres-')
  docker exec "$PG" psql -U plbls -d estompe -c "SELECT pseudo, suspended_at FROM users WHERE suspended_at IS NOT NULL"
  ```

ALTER TABLE generiques ADD COLUMN estime boolean NOT NULL DEFAULT false;

UPDATE intros_saisons s SET etat = 'en_file', demande_le = now(), maj = now()
WHERE s.etat IN ('trouvee', 'rien')
  AND EXISTS (
    SELECT 1 FROM titres t JOIN fichiers_titres l ON l.titre_id = t.id
    WHERE t.genre = 'episode' AND t.serie_id = s.serie_id AND t.saison = s.saison
      AND (NOT EXISTS (SELECT 1 FROM intros i WHERE i.titre_id = t.id)
        OR NOT EXISTS (SELECT 1 FROM generiques g WHERE g.titre_id = t.id)));

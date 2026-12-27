UPDATE titres t SET genres = (
    SELECT array_agg(c.commun ORDER BY g.rang, c.rang)
    FROM unnest(t.genres) WITH ORDINALITY g(nom, rang),
         LATERAL unnest(CASE g.nom
             WHEN 'Action & Adventure' THEN ARRAY['Action', 'Aventure']
             WHEN 'Science-Fiction & Fantastique' THEN ARRAY['Science-Fiction', 'Fantastique']
             WHEN 'War & Politics' THEN ARRAY['Guerre', 'Politique']
             WHEN 'Kids' THEN ARRAY['Enfants']
             WHEN 'News' THEN ARRAY['Actualités']
             WHEN 'Reality' THEN ARRAY['Téléréalité']
             WHEN 'Talk' THEN ARRAY['Débats']
             ELSE ARRAY[g.nom]
         END) WITH ORDINALITY c(commun, rang)
)
WHERE genres && ARRAY['Action & Adventure', 'Science-Fiction & Fantastique', 'War & Politics', 'Kids', 'News', 'Reality', 'Talk'];

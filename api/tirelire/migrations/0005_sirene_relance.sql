DELETE FROM sirene_cache WHERE NOT trouve OR naf = '70.10Z';

UPDATE commercants SET naf = NULL, suggestion = NULL WHERE naf = '70.10Z' AND categorie IS NULL;

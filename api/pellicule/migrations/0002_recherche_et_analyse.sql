ALTER TABLE medias ADD COLUMN analyse_le timestamptz;

CREATE INDEX medias_a_analyser ON medias (proprietaire, pris_le DESC)
    WHERE etat = 'pret' AND analyse_le IS NULL AND supprime_le IS NULL;
CREATE INDEX medias_lieux ON medias (proprietaire) WHERE latitude IS NOT NULL AND supprime_le IS NULL;

CREATE TABLE etiquettes (
    media_id uuid NOT NULL REFERENCES medias (id) ON DELETE CASCADE,
    etiquette text NOT NULL,
    cle text NOT NULL,
    score real NOT NULL,
    PRIMARY KEY (media_id, etiquette)
);

CREATE INDEX etiquettes_cle ON etiquettes (cle text_pattern_ops);

CREATE TABLE personnes (
    id uuid PRIMARY KEY,
    proprietaire text NOT NULL,
    nom text,
    cle text,
    cree_le timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX personnes_proprietaire ON personnes (proprietaire);

CREATE TABLE visages (
    id uuid PRIMARY KEY,
    media_id uuid NOT NULL REFERENCES medias (id) ON DELETE CASCADE,
    proprietaire text NOT NULL,
    personne_id uuid REFERENCES personnes (id) ON DELETE SET NULL,
    x real NOT NULL,
    y real NOT NULL,
    largeur real NOT NULL,
    hauteur real NOT NULL,
    empreinte real[] NOT NULL
);

CREATE INDEX visages_media ON visages (media_id);
CREATE INDEX visages_personne ON visages (personne_id);
CREATE INDEX visages_proprietaire ON visages (proprietaire);

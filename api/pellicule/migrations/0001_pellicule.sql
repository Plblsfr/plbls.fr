CREATE SEQUENCE revision;

CREATE TABLE medias (
    id uuid PRIMARY KEY,
    proprietaire text NOT NULL,
    sha256 text NOT NULL,
    nom text NOT NULL,
    mime text NOT NULL,
    genre text NOT NULL CHECK (genre IN ('photo', 'video')),
    taille bigint NOT NULL,
    largeur integer,
    hauteur integer,
    duree_ms bigint,
    pris_le timestamptz NOT NULL,
    date_fiable boolean NOT NULL DEFAULT false,
    latitude double precision,
    longitude double precision,
    appareil_photo text,
    source_appareil text,
    source_id text,
    favori boolean NOT NULL DEFAULT false,
    archive boolean NOT NULL DEFAULT false,
    rotation smallint NOT NULL DEFAULT 0 CHECK (rotation IN (0, 90, 180, 270)),
    etat text NOT NULL DEFAULT 'traitement' CHECK (etat IN ('traitement', 'pret')),
    sel bytea,
    taille_miniature bigint,
    taille_apercu bigint,
    taille_video bigint,
    video_directe boolean NOT NULL DEFAULT false,
    essais integer NOT NULL DEFAULT 0,
    prochain_essai timestamptz NOT NULL DEFAULT now(),
    revision bigint NOT NULL DEFAULT nextval('revision'),
    cree_le timestamptz NOT NULL DEFAULT now(),
    supprime_le timestamptz,
    UNIQUE (proprietaire, sha256)
);

CREATE INDEX medias_chronologie ON medias (proprietaire, pris_le DESC, id DESC);
CREATE INDEX medias_revision ON medias (proprietaire, revision);
CREATE INDEX medias_source ON medias (proprietaire, source_appareil, source_id);
CREATE INDEX medias_a_traiter ON medias (prochain_essai) WHERE etat = 'traitement';
CREATE INDEX medias_corbeille ON medias (supprime_le) WHERE supprime_le IS NOT NULL;

CREATE TABLE envois (
    id uuid PRIMARY KEY,
    proprietaire text NOT NULL,
    sha256 text NOT NULL,
    nom text NOT NULL,
    mime text NOT NULL,
    taille bigint NOT NULL,
    recu bigint NOT NULL DEFAULT 0,
    pris_le timestamptz,
    source_appareil text,
    source_id text,
    cree_le timestamptz NOT NULL DEFAULT now(),
    UNIQUE (proprietaire, sha256)
);

CREATE TABLE albums (
    id uuid PRIMARY KEY,
    proprietaire text NOT NULL,
    nom text NOT NULL,
    couverture uuid REFERENCES medias (id) ON DELETE SET NULL,
    cree_le timestamptz NOT NULL DEFAULT now(),
    modifie_le timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX albums_proprietaire ON albums (proprietaire);

CREATE TABLE album_medias (
    album_id uuid NOT NULL REFERENCES albums (id) ON DELETE CASCADE,
    media_id uuid NOT NULL REFERENCES medias (id) ON DELETE CASCADE,
    ajoute_par text NOT NULL,
    ajoute_le timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (album_id, media_id)
);

CREATE INDEX album_medias_media ON album_medias (media_id);

CREATE TABLE album_partages (
    id uuid PRIMARY KEY,
    album_id uuid NOT NULL REFERENCES albums (id) ON DELETE CASCADE,
    email text NOT NULL,
    role text NOT NULL CHECK (role IN ('read', 'add')),
    cree_le timestamptz NOT NULL DEFAULT now(),
    UNIQUE (album_id, email)
);

CREATE INDEX album_partages_email ON album_partages (email);

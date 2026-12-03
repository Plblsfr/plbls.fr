CREATE SEQUENCE revisions;

CREATE TABLE dossiers (
    id uuid PRIMARY KEY,
    proprietaire text NOT NULL,
    parent_id uuid REFERENCES dossiers (id) ON DELETE CASCADE,
    nom text NOT NULL,
    revision bigint NOT NULL DEFAULT nextval('revisions'),
    cree_le timestamptz NOT NULL DEFAULT now(),
    modifie_le timestamptz NOT NULL DEFAULT now(),
    supprime_le timestamptz,
    CHECK (parent_id IS DISTINCT FROM id)
);

CREATE INDEX dossiers_proprietaire ON dossiers (proprietaire, revision);
CREATE INDEX dossiers_parent ON dossiers (parent_id);

CREATE TABLE notes (
    id uuid PRIMARY KEY,
    proprietaire text NOT NULL,
    dossier_id uuid REFERENCES dossiers (id) ON DELETE CASCADE,
    titre text NOT NULL,
    contenu text NOT NULL DEFAULT '',
    tags text[] NOT NULL DEFAULT '{}',
    liens text[] NOT NULL DEFAULT '{}',
    version integer NOT NULL DEFAULT 1,
    revision bigint NOT NULL DEFAULT nextval('revisions'),
    modifie_par text NOT NULL,
    cree_le timestamptz NOT NULL DEFAULT now(),
    modifie_le timestamptz NOT NULL DEFAULT now(),
    supprime_le timestamptz,
    recherche tsvector GENERATED ALWAYS AS (
        setweight(to_tsvector('french', titre), 'A') || setweight(to_tsvector('french', contenu), 'B')
    ) STORED
);

CREATE INDEX notes_proprietaire ON notes (proprietaire, revision);
CREATE INDEX notes_dossier ON notes (dossier_id);
CREATE INDEX notes_recherche ON notes USING gin (recherche);
CREATE INDEX notes_tags ON notes USING gin (tags);
CREATE INDEX notes_liens ON notes USING gin (liens);
CREATE INDEX notes_corbeille ON notes (supprime_le) WHERE supprime_le IS NOT NULL;

CREATE TABLE partages (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    proprietaire text NOT NULL,
    proprietaire_nom text NOT NULL DEFAULT '',
    note_id uuid REFERENCES notes (id) ON DELETE CASCADE,
    dossier_id uuid REFERENCES dossiers (id) ON DELETE CASCADE,
    email text NOT NULL,
    role text NOT NULL CHECK (role IN ('read', 'write')),
    cree_le timestamptz NOT NULL DEFAULT now(),
    CHECK ((note_id IS NULL) <> (dossier_id IS NULL)),
    UNIQUE (note_id, email),
    UNIQUE (dossier_id, email)
);

CREATE INDEX partages_email ON partages (email);
CREATE INDEX partages_proprietaire ON partages (proprietaire);

CREATE TABLE fichiers (
    id uuid PRIMARY KEY,
    note_id uuid NOT NULL REFERENCES notes (id) ON DELETE CASCADE,
    proprietaire text NOT NULL,
    nom text NOT NULL,
    type text NOT NULL,
    taille bigint NOT NULL,
    sha256 text NOT NULL,
    cree_le timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX fichiers_note ON fichiers (note_id);

CREATE FUNCTION acces_dossiers(moi text, courriel text)
RETURNS TABLE (id uuid, rang integer)
LANGUAGE sql STABLE AS $$
    WITH RECURSIVE partages_recus (id, rang, profondeur) AS (
        SELECT d.id, CASE p.role WHEN 'write' THEN 2 ELSE 1 END, 0
        FROM partages p JOIN dossiers d ON d.id = p.dossier_id
        WHERE p.email = courriel AND d.supprime_le IS NULL AND d.proprietaire <> moi
        UNION ALL
        SELECT d.id, r.rang, r.profondeur + 1
        FROM dossiers d JOIN partages_recus r ON d.parent_id = r.id
        WHERE d.supprime_le IS NULL AND r.profondeur < 64
    )
    SELECT d.id, 3 FROM dossiers d WHERE d.proprietaire = moi
    UNION ALL
    SELECT r.id, max(r.rang) FROM partages_recus r GROUP BY r.id
$$;

CREATE FUNCTION acces_notes(moi text, courriel text)
RETURNS TABLE (id uuid, rang integer)
LANGUAGE sql STABLE AS $$
    SELECT n.id, 3 FROM notes n WHERE n.proprietaire = moi
    UNION ALL
    SELECT x.id, max(x.rang) FROM (
        SELECT n.id, CASE p.role WHEN 'write' THEN 2 ELSE 1 END AS rang
        FROM partages p JOIN notes n ON n.id = p.note_id
        WHERE p.email = courriel AND n.supprime_le IS NULL AND n.proprietaire <> moi
        UNION ALL
        SELECT n.id, a.rang
        FROM acces_dossiers(moi, courriel) a JOIN notes n ON n.dossier_id = a.id
        WHERE a.rang < 3 AND n.supprime_le IS NULL AND n.proprietaire <> moi
    ) x GROUP BY x.id
$$;

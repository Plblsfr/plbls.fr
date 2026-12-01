DROP TABLE IF EXISTS recurrents, regles, variantes, operations, commercants, categories, releves, comptes, personnes CASCADE;

CREATE TABLE personnes (
    sub text PRIMARY KEY,
    periode text NOT NULL DEFAULT 'calendaire' CHECK (periode IN ('calendaire', 'jour', 'paie')),
    jour_debut integer CHECK (jour_debut BETWEEN 1 AND 28),
    cree_le timestamptz NOT NULL DEFAULT now(),
    CHECK (periode <> 'jour' OR jour_debut IS NOT NULL)
);

CREATE TABLE comptes (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    sub text NOT NULL REFERENCES personnes (sub) ON DELETE CASCADE,
    banque text NOT NULL,
    iban text NOT NULL,
    bic text NOT NULL DEFAULT '',
    numero text NOT NULL DEFAULT '',
    reference text NOT NULL DEFAULT '',
    titulaire text NOT NULL DEFAULT '',
    epargne boolean NOT NULL DEFAULT false,
    cree_le timestamptz NOT NULL DEFAULT now(),
    UNIQUE (sub, banque, iban)
);

CREATE TABLE releves (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    compte_id bigint NOT NULL REFERENCES comptes (id) ON DELETE CASCADE,
    sub text NOT NULL,
    numero integer NOT NULL,
    annee integer NOT NULL,
    debut date NOT NULL,
    date_arrete date NOT NULL,
    ancien_solde bigint NOT NULL,
    nouveau_solde bigint NOT NULL,
    total_debits bigint NOT NULL,
    total_credits bigint NOT NULL,
    pages integer NOT NULL,
    empreinte text NOT NULL,
    controle jsonb NOT NULL,
    importe_le timestamptz NOT NULL DEFAULT now(),
    UNIQUE (compte_id, annee, numero, date_arrete)
);

CREATE INDEX releves_sub_empreinte ON releves (sub, empreinte);
CREATE INDEX releves_sub_date ON releves (sub, date_arrete);

CREATE TABLE commercants (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    sub text NOT NULL REFERENCES personnes (sub) ON DELETE CASCADE,
    cle text NOT NULL,
    nom text NOT NULL,
    categorie text CHECK (categorie IN ('logement', 'courses', 'restaurants', 'transport', 'sante', 'abonnements',
        'loisirs', 'shopping', 'impots_banque', 'divers', 'revenus', 'epargne')),
    ambigu boolean NOT NULL DEFAULT false,
    suggestion text CHECK (suggestion IN ('logement', 'courses', 'restaurants', 'transport', 'sante', 'abonnements',
        'loisirs', 'shopping', 'impots_banque', 'divers', 'revenus', 'epargne')),
    naf text,
    cree_le timestamptz NOT NULL DEFAULT now(),
    UNIQUE (sub, cle)
);

CREATE TABLE operations (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    sub text NOT NULL,
    compte_id bigint NOT NULL REFERENCES comptes (id) ON DELETE CASCADE,
    releve_id bigint NOT NULL REFERENCES releves (id) ON DELETE CASCADE,
    rang integer NOT NULL,
    page integer NOT NULL,
    date_operation date NOT NULL,
    date_valeur date NOT NULL,
    date_achat date,
    date_comptee date GENERATED ALWAYS AS (COALESCE(date_achat, date_operation)) STORED,
    type text NOT NULL,
    section text NOT NULL,
    libelle text NOT NULL,
    details text[] NOT NULL DEFAULT '{}',
    commercant_brut text,
    montant bigint NOT NULL CHECK (montant >= 0),
    sens text NOT NULL CHECK (sens IN ('debit', 'credit')),
    commercant_id bigint REFERENCES commercants (id) ON DELETE SET NULL,
    categorie text CHECK (categorie IN ('logement', 'courses', 'restaurants', 'transport', 'sante', 'abonnements',
        'loisirs', 'shopping', 'impots_banque', 'divers', 'revenus', 'epargne')),
    origine text CHECK (origine IN ('manuelle', 'commercant', 'type', 'sirene')),
    UNIQUE (releve_id, rang),
    CHECK ((categorie IS NULL) = (origine IS NULL))
);

CREATE INDEX operations_sub_date ON operations (sub, date_comptee, id);
CREATE INDEX operations_commercant ON operations (commercant_id) WHERE commercant_id IS NOT NULL;
CREATE INDEX operations_sub_categorie ON operations (sub, categorie, date_comptee) WHERE categorie IS NOT NULL;
CREATE INDEX operations_a_confirmer ON operations (sub, date_comptee, id) WHERE categorie IS NULL;

CREATE TABLE sirene_cache (
    requete text PRIMARY KEY,
    trouve boolean NOT NULL,
    siret text,
    nom text,
    naf text,
    commune text,
    cherche_le timestamptz NOT NULL DEFAULT now()
);

ALTER TABLE medias
    ADD COLUMN rendu uuid,
    ADD COLUMN taille_rendu bigint,
    ADD COLUMN taille_rendu_miniature bigint;

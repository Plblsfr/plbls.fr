# Changelog par PR

Chaque PR ajoute **un fichier** `changelog.d/<sujet>.md` (le même que le nom de la branche sans préfixe, ex. `sondages-multiples.md`) :
un fichier par PR évite les conflits de fusion. La CI échoue sinon ; seules les branches `ci/…`, `docs/…` et `release/…` en sont dispensées.

Contenu : une entrée au format de `CHANGELOG.md`, avec le numéro de l'issue GitHub traitée (`- [x] Titre (#190). Ce qui change. Non fait : … Non vérifié : …`).
Sans issue, l'entrée omet la référence (`- [x] Titre. Ce qui change. …`).
Les fichiers sont regroupés par la PR de version (`ci/version`, job `estompe-version` de `livraison.yml`, script `scripts/estompe/changelog.mjs`) :
elle ajoute sous « Non publié » de `CHANGELOG.md` une section `## api A.B.C / applis X.Y.Z - AAAA-MM-JJ` aux versions qu'elle pose, avec toutes les entrées
en attente dans l'ordre des fusions, et supprime les fichiers. Une section par PR de version fusionnée ; ne pas regrouper à la main.
Une entrée fusionnée sans montée de version (fusion qui ne touche que `docs/`, `scripts/`…) attend la PR de version suivante.

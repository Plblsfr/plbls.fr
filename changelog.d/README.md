# Changelog par PR

Chaque PR ajoute **un fichier** `changelog.d/<sujet>.md` (le même que le nom de la branche sans préfixe, ex. `sondages-multiples.md`) :
un fichier par PR évite les conflits de fusion. La CI échoue sinon ; seules les branches `ci/…`, `docs/…` et `release/…` en sont dispensées.

Contenu : une entrée au format de `CHANGELOG.md`, avec le numéro de l'issue GitHub traitée (`- [x] Titre (#190). Ce qui change. Non fait : … Non vérifié : …`).
Sans issue, l'entrée omet la référence (`- [x] Titre. Ce qui change. …`).
Les fichiers sont regroupés sur la PR de livraison (`develop` vers `main`, job `version` de `livraison.yml`, script `scripts/estompe/changelog.mjs`) :
une section `## api A.B.C / applis X.Y.Z - AAAA-MM-JJ` de `CHANGELOG.md`, avec « Nouveautés » (branches `feat/`) puis « Corrections » (les autres), dans l'ordre
des fusions. Une fusion arrivée pendant que la PR est ouverte refait la section ; ne pas la modifier à la main.
Cette section devient le texte de la release GitHub, sans les « Non fait » et « Non vérifié » : la première phrase sert de titre, le reste se lit sans connaître le code.

#!/usr/bin/env bash
set -euo pipefail

sha="$(git rev-parse HEAD)"
grep -q -- '-v[0-9]' <<<"$(git tag --points-at "$sha")" || { echo "aucune version livrée par ce commit"; exit 0; }

existantes="$(gh api "repos/$GITHUB_REPOSITORY/releases?per_page=100" --jq ".[] | select(.target_commitish == \"$sha\" and (.tag_name | startswith(\"livraison-\"))) | \"\(.id) \(.draft)\"")"
while read -r id brouillon; do
  [ -n "$id" ] || continue
  [ "$brouillon" = true ] || { echo "release déjà publiée"; exit 0; }
  gh api -X DELETE "repos/$GITHUB_REPOSITORY/releases/$id"
done <<<"$existantes"

jour="$(TZ=Europe/Paris git log -1 --date=format-local:%Y.%m.%d --format=%cd)"
nom="livraison-$jour"
n="$(git ls-remote --tags --refs origin "refs/tags/$nom" "refs/tags/$nom-*" | sed -E 's/.*livraison-[0-9.]+-?//; s/^$/1/' | sort -n | tail -1)"
n=$((${n:-0} + 1))
[ "$n" = 1 ] || nom="$nom-$n"

mkdir -p natifs release
read -ra fichiers <<<"${FICHIERS:-}"
if [ "${#fichiers[@]}" -gt 0 ]; then node scripts/ci-artefact.mjs natifs "${fichiers[@]}"; cp natifs/release/* release/; fi
for archives in ${ARCHIVES:-}; do "$archives" release; done
mapfile -t joints < <(find release -type f | sort)

node scripts/ci-notes.mjs HEAD^1 > natifs/notes.md
gh release create "$nom" --draft --target "$sha" --title "Livraison du $(TZ=Europe/Paris git log -1 --date=format-local:%d/%m/%Y --format=%cd)$([ "$n" = 1 ] || echo " ($n)")" --notes-file natifs/notes.md "${joints[@]}"
gh release edit "$nom" --draft=false --latest

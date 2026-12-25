#!/usr/bin/env bash
set -euo pipefail

fusion="$(git log -1 --first-parent --format=%H --grep="^Merge pull request #[0-9]* from ${GITHUB_REPOSITORY_OWNER:?}/ci/version$" HEAD)"
[ -n "$fusion" ] || { echo "aucune fusion de la PR de version"; exit 0; }

noms="$(git show "$fusion:.version" | jq -r 'to_entries[] | (if .key == "api" or .key == "app" then "estompe-" else "" end) + .key + "-v" + .value')"
mapfile -t tags <<<"$noms"
for tag in "${tags[@]}"; do
  git rev-parse -q --verify "refs/tags/$tag" >/dev/null && continue
  git tag -a "$tag" -m "$tag" "$fusion"
  git push origin "refs/tags/$tag"
  echo "$tag créé sur $fusion"
done

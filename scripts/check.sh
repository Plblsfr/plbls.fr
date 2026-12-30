#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
base=$(git merge-base "${1:-origin/develop}" HEAD)
modifies=$({ git diff --name-only "$base"; git ls-files --others --exclude-standard; } | sed '/fonctionnalites\.md$/b; /\.md$/d' | sort -u)
touche() { grep -qE "$1" <<< "$modifies"; }

npm run lint
npm run check
npm test
node scripts/check-links.mjs
node scripts/estompe/changelog.mjs --verifier
if command -v shellcheck > /dev/null; then scripts/lint-shell.sh; else echo "shellcheck absent : scripts shell non vérifiés" >&2; fi

if touche '^(api/|Cargo\.|deny\.toml|rust-toolchain\.toml|docs/.*/openapi\.yaml|docs/aegis/fonctionnalites\.md|plbls\.env)'; then
  test -n "${TEST_DATABASE_URL:-}" || { echo "TEST_DATABASE_URL absent : les tests Rust seraient ignorés" >&2; exit 1; }
  cargo fmt --all --check
  cargo clippy --workspace --all-targets --locked -- -D warnings
  paquets=()
  if touche '^(api/commun/|Cargo\.|rust-toolchain\.toml|plbls\.env)'; then
    paquets=(--workspace)
  else
    if touche '^(api/estompe/|docs/estompe/|docs/aegis/fonctionnalites)'; then read -ra paquets <<< "$(scripts/estompe/paquets-cargo.sh)"; fi
    for manifeste in api/*/Cargo.toml; do
      service=$(basename "$(dirname "$manifeste")")
      if touche "^(api|docs)/$service/"; then paquets+=(-p "$(sed -n 's/^name = "\(.*\)"/\1/p' "$manifeste" | head -n 1)"); fi
    done
  fi
  if [ "${#paquets[@]}" -gt 0 ]; then cargo test --locked "${paquets[@]}"; fi
  if command -v cargo-deny > /dev/null; then cargo deny check; else echo "cargo-deny absent : dépendances Rust non vérifiées" >&2; fi
fi
if touche '^apps/'; then echo "Apps natives : lancer aussi apps/<projet>/<plateforme>/ci/verifier.sh" >&2; fi
echo "check.sh : tout passe"

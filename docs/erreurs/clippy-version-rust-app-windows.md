# App Windows : clippy refuse une API récente de Rust

- **Symptôme** : `is_none_or` ou `ErrorKind::StorageFull` passent ailleurs et échouent dans l'app.
- **Cause** : Le crate déclare `rust-version = "1.77"`.
- **À faire** : S'en tenir aux API de cette version.
- **Où** : `apps/estompe/windows/src-tauri/Cargo.toml`

use axum::response::Response;
use serde_json::json;

use crate::http::ok;

pub async fn sante() -> Response {
    ok(&json!({ "status": "ok", "version": env!("CARGO_PKG_VERSION") }))
}

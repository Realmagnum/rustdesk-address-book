use axum::{
    extract::{Query, State},
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::auth::middleware::AuthUser;
use crate::error::ApiError;
use crate::state::AppState;

const DEFAULT_PAGE_SIZE: i64 = 100;
const MAX_PAGE_SIZE: i64 = 500;

#[derive(Debug, Deserialize)]
#[allow(non_snake_case)]
struct AccessiblePeersQuery {
    #[serde(default = "default_current")]
    current: i64,
    #[serde(default = "default_page_size")]
    pageSize: i64,
}

fn default_current() -> i64 {
    1
}

fn default_page_size() -> i64 {
    DEFAULT_PAGE_SIZE
}

fn pagination_bounds(current: i64, page_size: i64) -> (i64, i64) {
    let limit = page_size.clamp(1, MAX_PAGE_SIZE);
    let page = current.max(1);
    let offset = (page - 1).saturating_mul(limit);
    (limit, offset)
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/peers", get(list_peers))
        .route("/api/device-group/accessible", get(list_accessible_groups))
}

fn require_admin(claims: &crate::auth::jwt::Claims) -> Result<(), ApiError> {
    if !claims.is_admin {
        return Err(ApiError::Forbidden(
            "Administrator access required".to_string(),
        ));
    }
    Ok(())
}

/// GET /api/peers — Accessible Devices compatibility endpoint (admin-only).
async fn list_peers(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Query(query): Query<AccessiblePeersQuery>,
) -> Result<Json<Value>, ApiError> {
    require_admin(&claims)?;

    let (limit, offset) = pagination_bounds(query.current, query.pageSize);

    let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM devices")
        .fetch_one(&state.db)
        .await?;

    let devices: Vec<(String, String, String, String, String)> = sqlx::query_as(
        "SELECT rustdesk_id, hostname, os, username, platform
         FROM devices
         ORDER BY rustdesk_id
         LIMIT ? OFFSET ?",
    )
    .bind(limit)
    .bind(offset)
    .fetch_all(&state.db)
    .await?;

    let items: Vec<Value> = devices
        .into_iter()
        .map(|(id, hostname, os, username, platform)| {
            json!({
                "id": id,
                "info": {
                    "device_name": hostname,
                    "username": username,
                    "os": os,
                    "platform": platform
                },
                // 1 = enabled/active device in RustDesk's Accessible Devices schema.
                "status": 1,
                "user": "",
                "user_name": "",
                "device_group_name": "",
                "note": ""
            })
        })
        .collect();

    Ok(Json(json!({ "data": items, "total": total })))
}

/// GET /api/device-group/accessible — Accessible Device Groups compatibility stub (admin-only).
async fn list_accessible_groups(
    AuthUser(claims): AuthUser,
) -> Result<Json<Value>, ApiError> {
    require_admin(&claims)?;
    Ok(Json(json!({ "data": [], "total": 0 })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::jwt::Claims;

    fn sample_claims(is_admin: bool) -> Claims {
        Claims {
            sub: "user".to_string(),
            user_id: 1,
            is_admin,
            exp: 0,
            iat: 0,
        }
    }

    #[test]
    fn require_admin_rejects_non_admin() {
        assert!(require_admin(&sample_claims(true)).is_ok());
        assert!(matches!(
            require_admin(&sample_claims(false)),
            Err(ApiError::Forbidden(_))
        ));
    }

    #[test]
    fn pagination_bounds_clamps_values() {
        assert_eq!(pagination_bounds(1, 100), (100, 0));
        assert_eq!(pagination_bounds(0, 0), (1, 0));
        assert_eq!(pagination_bounds(3, 50), (50, 100));
        assert_eq!(pagination_bounds(2, 10_000), (MAX_PAGE_SIZE, MAX_PAGE_SIZE));
    }
}

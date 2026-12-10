use axum::{
    extract::State,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::auth::jwt::create_token;
use crate::auth::middleware::AuthUser;
use crate::auth::password::{hash_password, verify_password};
use crate::error::ApiError;
use crate::models::user::{LoginRequest, LoginResponse, UserPayload};
use crate::state::AppState;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Brute-force protection: max failed login attempts per username per window.
const LOGIN_MAX_ATTEMPTS: usize = 5;
const LOGIN_WINDOW_SECS: u64 = 60;

/// In-memory sliding-window rate limiter keyed by username.
fn check_rate_limit(
    map: &Arc<Mutex<HashMap<String, Vec<Instant>>>>,
    username: &str,
) -> Result<(), ApiError> {
    let mut attempts = map.lock().unwrap();
    let now = Instant::now();
    let window = Duration::from_secs(LOGIN_WINDOW_SECS);

    let history = attempts.entry(username.to_string()).or_default();
    history.retain(|t| now.duration_since(*t) < window);

    if history.len() >= LOGIN_MAX_ATTEMPTS {
        return Err(ApiError::TooManyRequests(
            "Too many login attempts, try again later".to_string(),
        ));
    }

    history.push(now);
    Ok(())
}

fn reset_rate_limit(
    map: &Arc<Mutex<HashMap<String, Vec<Instant>>>>,
    username: &str,
) {
    if let Ok(mut attempts) = map.lock() {
        attempts.remove(username);
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/login", post(login))
        // Stock 1.4.x clients probe this before rendering optional OIDC login.
        // This OSS implementation deliberately exposes no third-party methods.
        .route("/api/login-options", get(login_options))
        .route("/api/logout", post(logout))
        .route("/api/change-password", post(change_password))
        .route("/api/profile", get(profile))
        .route("/api/change-username", post(change_username))
        // The RustDesk client POSTs to /api/currentUser; GET kept for API consumers.
        .route("/api/currentUser", get(current_user).post(current_user))
}

async fn login_options() -> Json<Vec<String>> {
    Json(Vec::new())
}

async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, ApiError> {
    check_rate_limit(&state.login_attempts, &req.username)?;

    let user = sqlx::query_as::<_, crate::models::user::User>(
        "SELECT * FROM users WHERE username = ? AND status = 1",
    )
    .bind(&req.username)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| {
        ApiError::Unauthorized("Invalid username or password".to_string())
    })?;

    if !verify_password(&req.password, &user.password_hash) {
        return Err(ApiError::Unauthorized(
            "Invalid username or password".to_string(),
        ));
    }

    reset_rate_limit(&state.login_attempts, &req.username);

    let token = create_token(
        &user.username,
        user.id,
        user.is_admin,
        &state.config.jwt_secret,
        state.config.token_expiry_hours,
    )?;

    let ip = req.id.clone();

    sqlx::query(
        "INSERT INTO audit_log (user_id, action, rustdesk_id, ip)
         VALUES (?, 'login', ?, ?)",
    )
    .bind(user.id)
    .bind(&req.id)
    .bind(&ip)
    .execute(&state.db)
    .await
    .ok();

    Ok(Json(LoginResponse {
        access_token: token,
        token_type: "access_token".to_string(),
        user: UserPayload {
            name: if user.name.is_empty() {
                user.username.clone()
            } else {
                user.name
            },
            email: user.email,
            is_admin: user.is_admin,
            note: String::new(),
        },
    }))
}

async fn logout(AuthUser(_claims): AuthUser) -> Json<Value> {
    Json(json!({}))
}

#[derive(Debug, Deserialize)]
struct ChangePasswordRequest {
    current_password: String,
    new_password: String,
}

fn validate_password_change(current_password: &str, new_password: &str) -> Result<(), ApiError> {
    let password_length = new_password.chars().count();

    if password_length < 12 || password_length > 128 {
        return Err(ApiError::BadRequest(
            "Password must contain between 12 and 128 characters".to_string(),
        ));
    }

    if new_password.trim().is_empty() {
        return Err(ApiError::BadRequest(
            "Password cannot be empty".to_string(),
        ));
    }

    if current_password == new_password {
        return Err(ApiError::BadRequest(
            "New password must differ from current password".to_string(),
        ));
    }

    Ok(())
}

fn validate_username(raw: &str) -> Result<&str, ApiError> {
    let new_username = raw.trim();

    // Username: 3-32 ASCII characters.
    // Allowed: letters, digits, dot, underscore and hyphen.
    let mut chars = new_username.bytes();

    let valid_first = chars
        .next()
        .map(|b| b.is_ascii_alphanumeric())
        .unwrap_or(false);

    let valid_rest = chars.all(|b| {
        b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-')
    });

    if new_username.len() < 3
        || new_username.len() > 32
        || !valid_first
        || !valid_rest
        || new_username != raw
    {
        return Err(ApiError::BadRequest(
            "Username must be 3-32 characters, start with a letter or digit, and contain only letters, digits, dot, underscore or hyphen".to_string(),
        ));
    }

    Ok(new_username)
}

/// Changes the password of the currently authenticated user.
async fn change_password(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<ChangePasswordRequest>,
) -> Result<Json<Value>, ApiError> {
    validate_password_change(&req.current_password, &req.new_password)?;

    let user = sqlx::query_as::<_, crate::models::user::User>(
        "SELECT * FROM users WHERE id = ? AND status = 1",
    )
    .bind(claims.user_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| {
        ApiError::Unauthorized("Account is not active".to_string())
    })?;

    check_rate_limit(&state.login_attempts, &user.username)?;

    if !verify_password(&req.current_password, &user.password_hash) {
        return Err(ApiError::BadRequest(
            "Current password is incorrect".to_string(),
        ));
    }

    let password_hash = hash_password(&req.new_password)
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    sqlx::query(
        "UPDATE users
         SET password_hash = ?, updated_at = CURRENT_TIMESTAMP
         WHERE id = ?",
    )
    .bind(&password_hash)
    .bind(user.id)
    .execute(&state.db)
    .await?;

    reset_rate_limit(&state.login_attempts, &user.username);

    sqlx::query("INSERT INTO audit_log (user_id, action) VALUES (?, 'change_password')")
        .bind(user.id)
        .execute(&state.db)
        .await
        .ok();

    Ok(Json(json!({
        "message": "Password changed successfully"
    })))
}

#[derive(Debug, Deserialize)]
struct ChangeUsernameRequest {
    current_password: String,
    new_username: String,
}

/// Returns account information for the web profile.
async fn profile(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> Result<Json<Value>, ApiError> {
    let user = sqlx::query_as::<_, crate::models::user::User>(
        "SELECT * FROM users WHERE id = ? AND status = 1",
    )
    .bind(claims.user_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| ApiError::NotFound("User not found".to_string()))?;

    let display_name = if user.name.is_empty() {
        user.username.clone()
    } else {
        user.name.clone()
    };

    Ok(Json(json!({
        "username": user.username,
        "name": display_name,
        "email": user.email,
        "is_admin": user.is_admin
    })))
}

/// Changes the username of the currently authenticated account.
async fn change_username(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<ChangeUsernameRequest>,
) -> Result<Json<Value>, ApiError> {
    let new_username = validate_username(&req.new_username)?;

    let user = sqlx::query_as::<_, crate::models::user::User>(
        "SELECT * FROM users WHERE id = ? AND status = 1",
    )
    .bind(claims.user_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| {
        ApiError::Unauthorized("Account is not active".to_string())
    })?;

    check_rate_limit(&state.login_attempts, &user.username)?;

    if !verify_password(&req.current_password, &user.password_hash) {
        return Err(ApiError::BadRequest(
            "Current password is incorrect".to_string(),
        ));
    }

    if new_username == user.username {
        return Err(ApiError::BadRequest(
            "New username is the same as the current username".to_string(),
        ));
    }

    // Check uniqueness without regard to letter case.
    let existing: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM users
         WHERE username COLLATE NOCASE = ? AND id <> ?",
    )
    .bind(new_username)
    .bind(user.id)
    .fetch_one(&state.db)
    .await?;

    if existing > 0 {
        return Err(ApiError::Conflict(
            "This username is already taken".to_string(),
        ));
    }

    sqlx::query(
        "UPDATE users
         SET username = ?, updated_at = CURRENT_TIMESTAMP
         WHERE id = ?",
    )
    .bind(new_username)
    .bind(user.id)
    .execute(&state.db)
    .await
    .map_err(|e| match e {
        sqlx::Error::Database(ref db_err) if db_err.message().contains("UNIQUE") => {
            ApiError::Conflict("This username is already taken".to_string())
        }
        other => ApiError::from(other),
    })?;

    // Issue a new token containing the updated username after persistence succeeds.
    let token = create_token(
        new_username,
        user.id,
        user.is_admin,
        &state.config.jwt_secret,
        state.config.token_expiry_hours,
    )?;

    reset_rate_limit(&state.login_attempts, &user.username);
    reset_rate_limit(&state.login_attempts, new_username);

    let note = format!("{} -> {}", user.username, new_username);
    sqlx::query("INSERT INTO audit_log (user_id, action, note) VALUES (?, 'change_username', ?)")
        .bind(user.id)
        .bind(&note)
        .execute(&state.db)
        .await
        .ok();

    Ok(Json(json!({
        "message": "Username changed successfully",
        "username": new_username,
        "access_token": token,
        "token_type": "access_token"
    })))
}

async fn current_user(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> Result<Json<Value>, ApiError> {
    let user = sqlx::query_as::<_, crate::models::user::User>(
        "SELECT * FROM users WHERE id = ?",
    )
    .bind(claims.user_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| ApiError::NotFound("User not found".to_string()))?;

    Ok(Json(json!({
        "verifier": "",
        "name": if user.name.is_empty() {
            user.username
        } else {
            user.name
        },
        "email": user.email,
        "is_admin": user.is_admin,
        "note": ""
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limit_blocks_after_max_attempts() {
        let map: Arc<Mutex<HashMap<String, Vec<Instant>>>> =
            Arc::new(Mutex::new(HashMap::new()));

        for _ in 0..LOGIN_MAX_ATTEMPTS {
            assert!(check_rate_limit(&map, "admin").is_ok());
        }

        assert!(matches!(
            check_rate_limit(&map, "admin"),
            Err(ApiError::TooManyRequests(_))
        ));

        assert!(check_rate_limit(&map, "other").is_ok());
    }

    #[test]
    fn rate_limit_resets_after_successful_login() {
        let map: Arc<Mutex<HashMap<String, Vec<Instant>>>> =
            Arc::new(Mutex::new(HashMap::new()));

        for _ in 0..LOGIN_MAX_ATTEMPTS {
            let _ = check_rate_limit(&map, "admin");
        }

        assert!(check_rate_limit(&map, "admin").is_err());

        reset_rate_limit(&map, "admin");

        assert!(check_rate_limit(&map, "admin").is_ok());
    }

    #[test]
    fn username_validation_enforces_format() {
        assert_eq!(validate_username("alice_01.dev-2").unwrap(), "alice_01.dev-2");
        assert!(validate_username("ab").is_err());
        assert!(validate_username("a".repeat(33).as_str()).is_err());
        assert!(validate_username(".alice").is_err());
        assert!(validate_username(" alice").is_err());
        assert!(validate_username("alice@home").is_err());
    }

    #[test]
    fn password_change_validation_enforces_rules() {
        assert!(validate_password_change("old-password-12", "short").is_err());
        assert!(validate_password_change("old-password-12", "            ").is_err());
        assert!(validate_password_change("same-password-12", "same-password-12").is_err());
        assert!(validate_password_change("old-password-12", "new-password-1234").is_ok());
    }
}

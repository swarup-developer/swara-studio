//! Swara Studio server (`cargo run --features server`).
//! Provides SQLite-backed Help Center, one-time password setup links,
//! multi-user accounts (owner `titanium`, writers, readers), DMCA/reports, and Contact Us.

use axum::{
    extract::{Json, Path, Query, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    routing::{delete, get, post},
    Router,
};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use swara_studio::{db, music, parser};
use tower_http::{
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
};

#[derive(Clone)]
struct SessionUser {
    #[allow(dead_code)]
    username: String,
    display_name: String,
    role: String, // "owner" | "writer" | "reader"
}

#[derive(Clone)]
struct AppState {
    db: Arc<Mutex<Connection>>,
    rate_limits: Arc<Mutex<HashMap<String, Vec<i64>>>>,
    started_at: i64,
}

#[derive(Deserialize)]
struct ParseRequest {
    notes: String,
    #[serde(default = "default_octave")]
    default_octave: i32,
    #[serde(default = "default_root")]
    sargam_root_midi: u8,
}

fn default_octave() -> i32 {
    4
}
fn default_root() -> u8 {
    60
}

#[derive(Deserialize)]
struct HelpQuery {
    q: Option<String>,
}

#[derive(Deserialize)]
struct SetupQuery {
    token: String,
}

#[derive(Deserialize)]
struct SetupCompleteRequest {
    token: String,
    password: String,
}

#[derive(Deserialize)]
struct LoginRequest {
    username: String,
    password: String,
}

#[derive(Serialize)]
struct LoginResponse {
    ok: bool,
    token: String,
    username: String,
    display_name: String,
    role: String,
}

#[derive(Deserialize)]
struct CreateUserRequest {
    username: String,
    display_name: String,
    role: String, // "writer" | "reader"
}

#[derive(Deserialize)]
struct BlogUpsertRequest {
    slug: Option<String>,
    tag: String,
    title: String,
    excerpt: String,
    body: String,
    author: String,
    #[serde(default)]
    featured: bool,
}

#[derive(Deserialize)]
struct StatusUpdateRequest {
    status: String,
}

#[derive(Deserialize)]
struct SettingsUpdateRequest {
    site_banner: Option<String>,
    site_mode: Option<String>,
    maintenance_message: Option<String>,
    contact_email: Option<String>,
    site_tagline: Option<String>,
}

#[derive(Deserialize)]
struct ArticleUpsertRequest {
    slug: Option<String>,
    category: String,
    title: String,
    summary: String,
    body: String,
    author: String,
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    database: &'static str,
    rate_limit: &'static str,
    uptime_sec: i64,
}

#[derive(Deserialize)]
struct ReportRequest {
    kind: String,
    reporter_name: String,
    reporter_email: String,
    target_ref: String,
    details: String,
    #[serde(default)]
    good_faith_declaration: bool,
}

#[derive(Deserialize)]
struct ContactRequest {
    name: String,
    email: String,
    subject: String,
    message: String,
}

#[derive(Serialize)]
struct SubmitResponse {
    ok: bool,
    id: String,
    message: &'static str,
}

#[derive(Serialize)]
struct PolicyResponse {
    service: &'static str,
    notice: &'static str,
    contact: &'static str,
    accepted_kinds: [&'static str; 4],
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn today_iso() -> String {
    let secs = unix_now();
    let days = secs.div_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}")
}

fn slugify(input: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for c in input.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    out.trim_matches('-').to_string()
}

const SESSION_COOKIE_NAME: &str = "swara_session";

fn session_cookie(token: &str, max_age: i64) -> HeaderValue {
    let val = format!(
        "{SESSION_COOKIE_NAME}={token}; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age={max_age}"
    );
    HeaderValue::from_str(&val).expect("Valid Set-Cookie header")
}

fn clear_session_cookie() -> HeaderValue {
    HeaderValue::from_static("swara_session=; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=0")
}

fn extract_bearer(headers: &HeaderMap) -> Option<String> {
    if let Some(raw) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) {
        if let Some(tok) = raw.strip_prefix("Bearer ").map(|t| t.trim().to_string()) {
            if !tok.is_empty() {
                return Some(tok);
            }
        }
    }
    let cookie_header = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in cookie_header.split(';') {
        if let Some(val) = part.trim().strip_prefix(&format!("{SESSION_COOKIE_NAME}=")) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn require_user(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<SessionUser, (StatusCode, Json<serde_json::Value>)> {
    let token = extract_bearer(headers).ok_or_else(|| {
        (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Please sign in first." })),
        )
    })?;
    let conn = state.db.lock().map_err(|_| internal_error("Database lock failed."))?;
    if let Some((username, display_name, role, _)) =
        db::load_session(&conn, &token, unix_now()).map_err(|_| internal_error("Session lookup failed."))?
    {
        return Ok(SessionUser { username, display_name, role });
    }
    Err((
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({ "error": "Session expired or invalid. Please sign in again." })),
    ))
}

fn internal_error(message: &'static str) -> (StatusCode, Json<serde_json::Value>) {
    (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": message})))
}

fn bad_request(message: &'static str) -> (StatusCode, Json<serde_json::Value>) {
    (StatusCode::BAD_REQUEST, Json(serde_json::json!({"error": message})))
}

fn valid_email(email: &str) -> bool {
    let email = email.trim();
    email.len() <= 254 && email.is_ascii() &&
        email.split_once('@').is_some_and(|(local, domain)| !local.is_empty() && !domain.is_empty() && !domain.contains('@')) &&
        email.bytes().all(|b| b.is_ascii_graphic() && !b",;<>\"()[]:".contains(&b))
}

fn is_staff_role(role: &str) -> bool {
    matches!(role, "owner" | "writer" | "reader")
}

fn check_rate_limit(
    state: &AppState,
    headers: &HeaderMap,
    bucket: &str,
    max_per_min: usize,
) -> Result<(), (StatusCode, Json<serde_json::Value>)> {
    // Only trust the last proxy-supplied address when the operator explicitly
    // configures a trusted reverse proxy (Caddy replaces incoming XFF by default).
    let ip = if std::env::var("SWARA_TRUST_PROXY").as_deref() == Ok("1") {
        headers.get("x-forwarded-for").and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit(',').next())
            .and_then(|v| v.trim().parse::<std::net::IpAddr>().ok())
            .map(|v| v.to_string()).unwrap_or_else(|| "unknown".to_string())
    } else { "local".to_string() };
    let key = format!("{bucket}:{ip}");
    let now = unix_now();
    let mut map = state.rate_limits.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Rate limiter unavailable." })),
        )
    })?;
    map.retain(|_, times| times.iter().any(|&ts| now - ts < 60));
    if map.len() >= 10_000 && !map.contains_key(&key) {
        return Err((StatusCode::TOO_MANY_REQUESTS, Json(serde_json::json!({"error": "Server rate limit reached."}))));
    }
    let global = map.entry(format!("global:{bucket}")).or_default();
    global.retain(|&ts| now - ts < 60);
    if global.len() >= max_per_min * 20 {
        return Err((StatusCode::TOO_MANY_REQUESTS, Json(serde_json::json!({"error": "Server rate limit reached."}))));
    }
    let entry = map.entry(key).or_default();
    entry.retain(|&ts| now - ts < 60);
    if entry.len() >= max_per_min {
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            Json(serde_json::json!({
                "error": "Too many requests. Please wait a minute and try again."
            })),
        ));
    }
    entry.push(now);
    map.entry(format!("global:{bucket}")).or_default().push(now);
    Ok(())
}

fn emit_notification(kind: &str, id: &str, summary: &str) {
    let _ = summary;
    eprintln!("[NOTIFY:{kind}] id={id:?}");
}

async fn health(
    State(state): State<AppState>,
) -> (StatusCode, Json<HealthResponse>) {
    let db_ok = state
        .db
        .lock()
        .ok()
        .and_then(|conn| conn.query_row("SELECT 1", [], |r| r.get::<_, i64>(0)).ok())
        == Some(1);
    if db_ok {
        (
            StatusCode::OK,
            Json(HealthResponse {
                status: "ok",
                database: "sqlite",
                rate_limit: "active",
                uptime_sec: (unix_now() - state.started_at).max(0),
            }),
        )
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(HealthResponse {
                status: "degraded",
                database: "unavailable",
                rate_limit: "active",
                uptime_sec: (unix_now() - state.started_at).max(0),
            }),
        )
    }
}

async fn get_instruments() -> Json<Vec<music::InstrumentInfo>> {
    Json(music::instruments())
}

async fn sample_banks() -> Json<serde_json::Value> {
    let banks: Vec<_> = ["splendid-grand", "sitar"]
        .iter()
        .map(|id| {
            let manifest = format!("frontend/build/samples/{id}/manifest.json");
            serde_json::json!({
                "id": id,
                "available": std::path::Path::new(&manifest).is_file(),
                "manifest": format!("/samples/{id}/manifest.json")
            })
        })
        .collect();
    Json(serde_json::json!({ "banks": banks }))
}

async fn parse_notes(Json(req): Json<ParseRequest>) -> Json<music::ParsedScore> {
    Json(parser::parse_score(
        &req.notes,
        req.default_octave.clamp(0, 8),
        req.sargam_root_midi,
    ))
}

async fn get_help(
    State(state): State<AppState>,
    Query(query): Query<HelpQuery>,
) -> Result<Json<Vec<db::HelpArticle>>, (StatusCode, Json<serde_json::Value>)> {
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    let list = db::list_help_articles(&conn, query.q.as_deref()).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to query help articles." })),
        )
    })?;
    Ok(Json(list))
}

async fn get_help_by_slug(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Json<db::HelpArticle>, (StatusCode, Json<serde_json::Value>)> {
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    match db::get_help_article(&conn, &slug) {
        Ok(Some(article)) => Ok(Json(article)),
        Ok(None) => Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "Article not found." })),
        )),
        Err(_) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to read article." })),
        )),
    }
}

async fn setup_info(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(q): Json<SetupQuery>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    check_rate_limit(&state, &headers, "setup_info", 20)?;
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    match db::find_setup_user(&conn, q.token.trim()) {
        Ok(Some((username, display_name, role))) => Ok(Json(serde_json::json!({
            "valid": true,
            "username": username,
            "display_name": display_name,
            "role": role
        }))),
        Ok(None) => Err((
            StatusCode::GONE,
            Json(serde_json::json!({
                "valid": false,
                "error": "This temporary setup link has already been used or is invalid."
            })),
        )),
        Err(_) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to check setup link." })),
        )),
    }
}

async fn setup_complete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SetupCompleteRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    check_rate_limit(&state, &headers, "setup", 10)?;
    if !(8..=200).contains(&req.password.chars().count()) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Password must be at least 8 characters long." })),
        ));
    }
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    match db::consume_setup_token(&conn, req.token.trim(), &req.password) {
        Ok(Some(username)) => {
            emit_notification(
                "PASSWORD_SET",
                &username,
                "one-time setup link consumed & deactivated",
            );
            Ok(Json(serde_json::json!({
                "ok": true,
                "username": username,
                "message": "Your password has been set and this temporary link is now permanently deactivated."
            })))
        }
        Ok(None) => Err((
            StatusCode::GONE,
            Json(serde_json::json!({
                "error": "This temporary setup link has already been used or is invalid."
            })),
        )),
        Err(_) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to save password." })),
        )),
    }
}

async fn perform_login(
    state: &AppState,
    headers: &HeaderMap,
    req: &LoginRequest,
    require_staff: bool,
) -> Result<Json<LoginResponse>, (StatusCode, Json<serde_json::Value>)> {
    check_rate_limit(state, headers, "login", 10)?;
    let uname = req.username.trim().to_ascii_lowercase();
    if uname.len() > 254 || req.password.chars().count() > 200 || req.password.is_empty() {
        return Err(bad_request("Invalid username or password length."));
    }
    let (username, display_name, role, token) = {
        let conn = state.db.lock().map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Database lock failed." })),
            )
        })?;
        let res = db::authenticate_user(&conn, &uname, &req.password).map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Login failed." })),
            )
        })?;
        // Transparently upgrade legacy SHA-256 hashes on successful login
        if res.is_some() {
            let needs_upgrade: Option<String> = conn
                .query_row(
                    "SELECT password_hash FROM users WHERE username = ?1",
                    rusqlite::params![uname],
                    |r| r.get(0),
                )
                .ok()
                .flatten();
            if needs_upgrade
                .as_deref()
                .is_some_and(|h| !h.starts_with("$argon2id$"))
            {
                let upgraded = db::hash_password(&req.password);
                let _ = conn.execute(
                    "UPDATE users SET password_hash = ?1 WHERE username = ?2",
                    rusqlite::params![upgraded, uname],
                );
            }
        }
        let (username, display_name, role) = res.ok_or_else(|| (
            StatusCode::UNAUTHORIZED, Json(serde_json::json!({"error": "Invalid username or password."}))
        ))?;
        if require_staff && !is_staff_role(&role) {
            return Err((StatusCode::FORBIDDEN, Json(serde_json::json!({"error": "Staff or owner access is required."}))));
        }
        let ttl = if is_staff_role(&role) { 12 * 3600 } else { 7 * 24 * 3600 };
        let token = create_session_token(&conn, &username, &display_name, &role, ttl)?;
        (username, display_name, role, token)
    };
    Ok(Json(LoginResponse {
        ok: true,
        token,
        username,
        display_name,
        role,
    }))
}

async fn admin_login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> Result<(HeaderMap, Json<LoginResponse>), (StatusCode, Json<serde_json::Value>)> {
    let Json(resp) = perform_login(&state, &headers, &req, true).await?;
    let mut out = HeaderMap::new();
    out.insert(header::SET_COOKIE, session_cookie(&resp.token, 12 * 3600));
    Ok((out, Json(resp)))
}

async fn member_login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> Result<(HeaderMap, Json<LoginResponse>), (StatusCode, Json<serde_json::Value>)> {
    let Json(resp) = perform_login(&state, &headers, &req, false).await?;
    let mut out = HeaderMap::new();
    out.insert(header::SET_COOKIE, session_cookie(&resp.token, 7 * 24 * 3600));
    Ok((out, Json(resp)))
}

async fn admin_logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<(HeaderMap, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    if let Some(tok) = extract_bearer(&headers) {
        let conn = state.db.lock().map_err(|_| internal_error("Database lock failed."))?;
        db::delete_session(&conn, &tok).map_err(|_| internal_error("Could not revoke session."))?;
    }
    let mut out = HeaderMap::new();
    out.insert(header::SET_COOKIE, clear_session_cookie());
    Ok((out, Json(serde_json::json!({ "ok": true }))))
}

#[derive(Deserialize)]
struct RegisterRequest {
    username: String,
    display_name: String,
    password: String,
}

#[derive(Deserialize)]
struct GoogleAuthRequest {
    id_token: String,
}

fn create_session_token(
    conn: &Connection,
    username: &str,
    display_name: &str,
    role: &str,
    ttl_secs: i64,
) -> Result<String, (StatusCode, Json<serde_json::Value>)> {
    let now = unix_now();
    let token = format!("sw-{now}-{}", db::random_hex(24));
    db::save_session(conn, &token, username, display_name, role, now + ttl_secs, now)
        .map_err(|_| internal_error("Failed to persist session."))?;
    Ok(token)
}

async fn auth_register(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<RegisterRequest>,
) -> Result<(StatusCode, HeaderMap, Json<LoginResponse>), (StatusCode, Json<serde_json::Value>)> {
    check_rate_limit(&state, &headers, "register", 10)?;
    let uname = req.username.trim().to_ascii_lowercase();
    let display = req.display_name.trim().to_string();
    if uname.len() < 3 || uname.len() > 120 || uname.chars().any(|c| c.is_whitespace() || c.is_control()) || !(2..=80).contains(&display.chars().count()) || !(8..=200).contains(&req.password.chars().count()) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Enter a valid email/username, name, and password (8+ characters)." })),
        ));
    }
    let token = {
        let conn = state.db.lock().map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Database lock failed." })),
            )
        })?;
        db::create_member_user(&conn, &uname, &display, &req.password, unix_now()).map_err(|_| {
            (
                StatusCode::CONFLICT,
                Json(serde_json::json!({ "error": "An account with that email/username already exists." })),
            )
        })?;
        create_session_token(&conn, &uname, &display, "member", 7 * 24 * 3600)?
    };
    let mut out = HeaderMap::new();
    out.insert(header::SET_COOKIE, session_cookie(&token, 7 * 24 * 3600));
    Ok((
        StatusCode::CREATED,
        out,
        Json(LoginResponse {
            ok: true,
            token,
            username: uname,
            display_name: display,
            role: "member".to_string(),
        }),
    ))
}

async fn auth_me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    let profile = {
        let conn = state.db.lock().map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Database lock failed." })),
            )
        })?;
        db::get_user_profile(&conn, &user.username).map_err(|_| internal_error("Profile lookup failed."))?
    };
    if let Some((username, display_name, role, has_password, created_at)) = profile {
        return Ok(Json(serde_json::json!({
            "username": username,
            "display_name": display_name,
            "role": role,
            "has_password": has_password,
            "created_at": created_at
        })));
    }
    Err((StatusCode::UNAUTHORIZED, Json(serde_json::json!({"error": "Account no longer exists."}))))
}

#[derive(Deserialize)]
struct ProfileUpdateRequest {
    display_name: String,
}

#[derive(Deserialize)]
struct PasswordChangeRequest {
    #[serde(default)]
    current_password: String,
    new_password: String,
}

async fn auth_update_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ProfileUpdateRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    let display = req.display_name.trim().to_string();
    if !(2..=80).contains(&display.chars().count()) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Display name must be between 2 and 80 characters." })),
        ));
    }
    {
        let conn = state.db.lock().map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Database lock failed." })),
            )
        })?;
        db::update_user_display_name(&conn, &user.username, &display).map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Failed to update profile." })),
            )
        })?;
    }
    Ok(Json(serde_json::json!({
        "ok": true,
        "display_name": display
    })))
}

async fn auth_change_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<PasswordChangeRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    check_rate_limit(&state, &headers, "pwd_change", 10)?;
    let user = require_user(&state, &headers)?;
    if !(8..=200).contains(&req.new_password.chars().count()) || req.current_password.chars().count() > 200 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "New password must be at least 8 characters long." })),
        ));
    }
    let current_tok = extract_bearer(&headers);
    {
        let conn = state.db.lock().map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Database lock failed." })),
            )
        })?;
        let token = current_tok.as_deref().ok_or_else(|| bad_request("Missing session."))?;
        if db::load_session(&conn, token, unix_now()).map_err(|_| internal_error("Session lookup failed."))?.is_none() {
            return Err((StatusCode::UNAUTHORIZED, Json(serde_json::json!({"error": "Session expired."}))));
        }
        let existing_hash: Option<String> = conn
            .query_row(
                "SELECT password_hash FROM users WHERE username = ?1",
                rusqlite::params![user.username],
                |r| r.get(0),
            )
            .map_err(|_| internal_error("Could not read password credentials."))?;
        if let Some(hash) = existing_hash {
            if !db::verify_password(&req.current_password, &hash) {
                return Err((
                    StatusCode::UNAUTHORIZED,
                    Json(serde_json::json!({ "error": "Current password is incorrect." })),
                ));
            }
        }
        let tx = conn.unchecked_transaction().map_err(|_| internal_error("Could not start password change."))?;
        db::update_user_password(&tx, &user.username, &req.new_password).map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Failed to update password." })),
            )
        })?;
        if let Some(ref tok) = current_tok {
            db::revoke_other_sessions(&tx, &user.username, tok).map_err(|_| internal_error("Could not revoke other sessions."))?;
        }
        tx.commit().map_err(|_| internal_error("Could not commit password change."))?;
    }
    Ok(Json(serde_json::json!({
        "ok": true,
        "message": "Password updated successfully."
    })))
}

async fn auth_providers() -> Json<serde_json::Value> {
    let client_id = std::env::var("GOOGLE_CLIENT_ID")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    Json(serde_json::json!({
        "google": client_id.is_some(),
        "google_client_id": client_id
    }))
}

async fn auth_google(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<GoogleAuthRequest>,
) -> Result<(HeaderMap, Json<LoginResponse>), (StatusCode, Json<serde_json::Value>)> {
    check_rate_limit(&state, &headers, "google_auth", 15)?;
    let expected_aud = std::env::var("GOOGLE_CLIENT_ID")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({ "error": "Google Sign-In is not configured on this server." })),
            )
        })?;
    let id_token = req.id_token.trim().to_string();
    if id_token.len() < 40 || id_token.len() > 4096 || !id_token.bytes().all(|b| b.is_ascii_graphic()) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Invalid Google ID token." })),
        ));
    }
    let output = tokio::task::spawn_blocking(move || {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let mut child = Command::new("curl")
            .args(["--fail", "--silent", "--max-time", "10", "--get", "--data-urlencode",
                "id_token@-", "https://oauth2.googleapis.com/tokeninfo"])
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(id_token.as_bytes())?;
        }
        child.wait_with_output()

    })
    .await
    .map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Google verification task failed." })),
        )
    })?
    .map_err(|_| {
        (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({ "error": "Could not verify Google token." })),
        )
    })?;
    if !output.status.success() {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Google token verification failed." })),
        ));
    }
    let info: serde_json::Value = serde_json::from_slice(&output.stdout).map_err(|_| {
        (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Invalid Google verification response." })),
        )
    })?;
    let aud = info.get("aud").and_then(|v| v.as_str()).unwrap_or("");
    let email_verified = info.get("email_verified").is_some_and(|v| v.as_bool() == Some(true) || v.as_str() == Some("true"));
    let email = info.get("email").and_then(|v| v.as_str()).unwrap_or("");
    let subject = info.get("sub").and_then(|v| v.as_str()).unwrap_or("");
    let issuer = info.get("iss").and_then(|v| v.as_str()).unwrap_or("");
    let expiry = info.get("exp").and_then(|v| v.as_i64().or_else(|| v.as_str()?.parse().ok())).unwrap_or(0);
    if aud != expected_aud || !email_verified || !valid_email(email) || subject.is_empty() || subject.len() > 255
        || !matches!(issuer, "accounts.google.com" | "https://accounts.google.com") || expiry <= unix_now() {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": "Google account could not be verified for this app." })),
        ));
    }
    let name = info
        .get("name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(email);
    let (username, display_name, role, token) = {
        let conn = state.db.lock().map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Database lock failed." })),
            )
        })?;
        let authoritative_email = email.to_ascii_lowercase().ends_with("@gmail.com")
            || info.get("hd").and_then(|v| v.as_str()).is_some_and(|v| !v.is_empty());
        let name: String = name.chars().take(80).collect();
        let (username, display_name, role) = db::upsert_google_user(&conn, subject, email, &name, authoritative_email, unix_now())
            .map_err(|_| internal_error("Failed to save user account."))?
            .ok_or_else(|| (StatusCode::CONFLICT, Json(serde_json::json!({"error": "An account already exists. Sign in with its existing login method or contact support."}))))?;
        let token = create_session_token(&conn, &username, &display_name, &role, 7 * 24 * 3600)?;
        (username, display_name, role, token)
    };
    let mut out = HeaderMap::new();
    out.insert(header::SET_COOKIE, session_cookie(&token, 7 * 24 * 3600));
    Ok((
        out,
        Json(LoginResponse {
            ok: true,
            token,
            username,
            display_name,
            role,
        }),
    ))
}

async fn admin_upsert_article(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ArticleUpsertRequest>,
) -> Result<(StatusCode, Json<db::HelpArticle>), (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    if user.role != "owner" && user.role != "writer" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(
                serde_json::json!({ "error": "Reader accounts cannot publish or edit articles." }),
            ),
        ));
    }
    if req.title.trim().is_empty() || req.title.len() > 500 || req.body.len() > 100_000 || req.body.trim().len() < 10 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": "Please enter a title and at least 10 characters of article content."
            })),
        ));
    }
    let slug = req
        .slug
        .as_deref()
        .map(slugify)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| slugify(&req.title));
    if slug.is_empty() || slug.len() > 180 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Could not generate a valid article slug." })),
        ));
    }
    let article = db::HelpArticle {
        slug,
        category: if req.category.trim().is_empty() {
            "General".to_string()
        } else {
            req.category.trim().to_string()
        },
        title: req.title.trim().to_string(),
        summary: if req.summary.trim().is_empty() {
            req.body.trim().chars().take(140).collect()
        } else {
            req.summary.trim().to_string()
        },
        body: req.body.trim().to_string(),
        author: if req.author.trim().is_empty() {
            user.display_name
        } else {
            req.author.trim().to_string()
        },
        updated_at: today_iso(),
    };

    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    db::upsert_help_article(&conn, &article).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to save article." })),
        )
    })?;
    emit_notification(
        "ARTICLE",
        &article.slug,
        &format!("title={} author={}", article.title, article.author),
    );
    Ok((StatusCode::CREATED, Json(article)))
}

async fn admin_delete_article(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    if user.role != "owner" && user.role != "writer" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Only owners or writers can delete articles." })),
        ));
    }
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    let deleted = db::delete_help_article(&conn, &slug).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to delete article." })),
        )
    })?;
    if deleted == 0 {
        return Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "Article not found." })),
        ));
    }
    Ok(Json(serde_json::json!({ "ok": true, "slug": slug })))
}

async fn admin_list_users(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<db::UserInfo>>, (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    if user.role != "owner" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Only owner titanium can manage user accounts." })),
        ));
    }
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    let users = db::list_users(&conn).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to load users." })),
        )
    })?;
    Ok(Json(users))
}

async fn admin_create_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateUserRequest>,
) -> Result<(StatusCode, Json<serde_json::Value>), (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    if user.role != "owner" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Only owner titanium can create accounts." })),
        ));
    }
    let uname = slugify(&req.username);
    let role = req.role.trim().to_lowercase();
    if uname.is_empty() || uname.len() > 120 || req.display_name.chars().count() > 80 || (role != "writer" && role != "reader") {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(
                serde_json::json!({ "error": "Provide a valid username and role (writer or reader)." }),
            ),
        ));
    }
    let display = if req.display_name.trim().is_empty() {
        uname.clone()
    } else {
        req.display_name.trim().to_string()
    };
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    let setup_token = db::create_user_with_setup(&conn, &uname, &display, &role, unix_now())
        .map_err(|_| {
            (
                StatusCode::CONFLICT,
                Json(serde_json::json!({ "error": "Username already exists." })),
            )
        })?;
    let setup_url = format!("/help/setup/#token={setup_token}");
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({
            "ok": true,
            "username": uname,
            "display_name": display,
            "role": role,
            "setup_url": setup_url
        })),
    ))
}

async fn admin_reset_user_link(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(username): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    if user.role != "owner" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Only owner titanium can reset setup links." })),
        ));
    }
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    if username == user.username {
        return Err(bad_request("Change your own password from your profile instead."));
    }
    match db::reset_user_setup_token(&conn, &username) {
        Ok(Some(token)) => {
            Ok(Json(serde_json::json!({
                "ok": true,
                "username": username,
                "setup_url": format!("/help/setup/#token={token}")
            })))
        }
        Ok(None) => Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "User not found." })),
        )),
        Err(_) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to reset setup link." })),
        )),
    }
}

async fn admin_delete_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(username): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    if user.role != "owner" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Only owner titanium can delete accounts." })),
        ));
    }
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    let deleted = db::delete_user(&conn, &username).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to delete user." })),
        )
    })?;
    if deleted == 0 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Cannot delete owner account or user not found." })),
        ));
    }
    Ok(Json(
        serde_json::json!({ "ok": true, "username": username }),
    ))
}

async fn dmca_policy() -> Json<PolicyResponse> {
    Json(PolicyResponse {
        service: "Swara Studio",
        notice: "Swara Studio is a client-side digital instrument. Users are solely responsible for the rights to any melody they input, save, or share. Submit a DMCA or rights report via POST /api/reports for prompt review.",
        contact: "dmca@swarupbaral.in",
        accepted_kinds: ["dmca", "copyright", "accessibility", "abuse"],
    })
}

async fn submit_report(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ReportRequest>,
) -> Result<(StatusCode, Json<SubmitResponse>), (StatusCode, Json<serde_json::Value>)> {
    check_rate_limit(&state, &headers, "report", 12)?;
    let allowed = ["dmca", "copyright", "accessibility", "abuse"];
    let kind = req.kind.trim().to_lowercase();
    if !allowed.contains(&kind.as_str()) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Invalid report kind." })),
        ));
    }
    if req.reporter_name.len() > 320 || req.target_ref.len() > 2000 || req.details.len() > 20_000 || req.reporter_name.trim().is_empty()
        || !valid_email(&req.reporter_email)
        || req.target_ref.trim().is_empty()
        || req.details.trim().len() < 10
    {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": "Please provide your name, a valid email, target reference, and at least 10 characters of details."
            })),
        ));
    }
    if (kind == "dmca" || kind == "copyright") && !req.good_faith_declaration {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": "DMCA/copyright reports require the good-faith declaration checkbox."
            })),
        ));
    }

    let ts = unix_now();
    let id = format!("REP-{ts}-{}", db::random_hex(6));
    {
        let conn = state.db.lock().map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Database lock failed." })),
            )
        })?;
        db::insert_report(
            &conn,
            &id,
            ts,
            &kind,
            req.reporter_name.trim(),
            req.reporter_email.trim(),
            req.target_ref.trim(),
            req.details.trim(),
            req.good_faith_declaration,
        )
        .map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Failed to save report." })),
            )
        })?;
    }

    emit_notification(
        "REPORT",
        &id,
        &format!(
            "kind={kind} from={} target={}",
            req.reporter_email.trim(),
            req.target_ref.trim()
        ),
    );

    Ok((
        StatusCode::CREATED,
        Json(SubmitResponse {
            ok: true,
            id,
            message: "Your report has been saved and our team has been notified for review.",
        }),
    ))
}

async fn submit_contact(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ContactRequest>,
) -> Result<(StatusCode, Json<SubmitResponse>), (StatusCode, Json<serde_json::Value>)> {
    check_rate_limit(&state, &headers, "contact", 12)?;
    if req.name.len() > 320 || req.subject.len() > 500 || req.message.len() > 20_000 || req.name.trim().is_empty()
        || !valid_email(&req.email)
        || req.subject.trim().is_empty()
        || req.message.trim().len() < 10
    {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": "Please fill in your name, a valid email, subject, and at least 10 characters in your message."
            })),
        ));
    }

    let ts = unix_now();
    let id = format!("MSG-{ts}-{}", db::random_hex(6));
    {
        let conn = state.db.lock().map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Database lock failed." })),
            )
        })?;
        db::insert_contact(
            &conn,
            &id,
            ts,
            req.name.trim(),
            req.email.trim(),
            req.subject.trim(),
            req.message.trim(),
        )
        .map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Failed to save message." })),
            )
        })?;
    }

    emit_notification(
        "CONTACT",
        &id,
        &format!("from={} subject={}", req.email.trim(), req.subject.trim()),
    );

    Ok((
        StatusCode::CREATED,
        Json(SubmitResponse {
            ok: true,
            id,
            message: "Thank you for contacting us! Your message has been received.",
        }),
    ))
}

#[derive(Deserialize)]
struct CrmNoteRequest {
    target_type: String,
    target_id: String,
    note: String,
}

#[derive(Deserialize)]
struct CrmReplyRequest {
    target_type: String,
    target_id: String,
    recipient_email: String,
    subject: String,
    body: String,
}

fn is_valid_crm_target(t: &str) -> bool {
    matches!(t, "contact" | "report" | "user")
}

fn csv_escape(s: &str) -> String {
    let clean = s.replace('\r', " ").replace('\n', " ");
    let guarded = if clean.trim_start_matches(|c: char| c.is_whitespace() || c.is_control()).starts_with(['=', '+', '-', '@']) {
        format!("'{clean}")
    } else {
        clean
    };
    format!("\"{}\"", guarded.replace('"', "\"\""))
}

async fn admin_crm_leads(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<db::CrmLeadRow>>, (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    if user.role != "owner" && user.role != "writer" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Staff access required for CRM." })),
        ));
    }
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    let rows = db::list_crm_leads(&conn).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to load CRM leads." })),
        )
    })?;
    Ok(Json(rows))
}

async fn admin_crm_add_note(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CrmNoteRequest>,
) -> Result<(StatusCode, Json<db::CrmNoteRow>), (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    if user.role != "owner" && user.role != "writer" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Staff access required." })),
        ));
    }
    let t = req.target_type.trim().to_ascii_lowercase();
    let note = req.note.trim();
    if !is_valid_crm_target(&t) || req.target_id.trim().is_empty() || note.is_empty() || note.len() > 4000 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Valid target and note (1-4000 chars) required." })),
        ));
    }
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    let row = db::add_crm_note(&conn, &t, req.target_id.trim(), &user.display_name, note, unix_now())
        .map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "Failed to save note." })),
            )
        })?;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn admin_crm_notes(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path((target_type, target_id)): Path<(String, String)>,
) -> Result<Json<Vec<db::CrmNoteRow>>, (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    if user.role != "owner" && user.role != "writer" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Staff access required." })),
        ));
    }
    let t = target_type.trim().to_ascii_lowercase();
    if !is_valid_crm_target(&t) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Invalid CRM target type." })),
        ));
    }
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    let rows = db::list_crm_notes(&conn, &t, target_id.trim()).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to load notes." })),
        )
    })?;
    Ok(Json(rows))
}

async fn send_smtp_email(
    to_email: String,
    subject: String,
    body: String,
) -> Result<(), String> {
    let host = std::env::var("SMTP_HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port: u16 = std::env::var("SMTP_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(25);
    let from_email = std::env::var("SMTP_FROM").unwrap_or_else(|_| "support@swarupbaral.in".to_string());
    let smtp_user = std::env::var("SMTP_USER").unwrap_or_default();
    let smtp_pass = std::env::var("SMTP_PASS").unwrap_or_default();

    let payload = serde_json::json!({
        "host": host,
        "port": port,
        "from": from_email,
        "to": to_email,
        "subject": subject,
        "body": body,
        "user": smtp_user,
        "pass": smtp_pass,
    })
    .to_string();

    tokio::task::spawn_blocking(move || {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let py = r#"
import sys, json, smtplib
from email.message import EmailMessage
d = json.load(sys.stdin)
msg = EmailMessage()
msg["From"] = d["from"]
msg["To"] = d["to"]
msg["Subject"] = d["subject"]
msg.set_content(d["body"])
port = int(d["port"])
if port == 465:
    s = smtplib.SMTP_SSL(d["host"], port, timeout=15, context=__import__("ssl").create_default_context())
else:
    s = smtplib.SMTP(d["host"], port, timeout=15)
    if port == 587:
        s.starttls(context=__import__("ssl").create_default_context())
if d.get("user") and d.get("pass"):
    if port not in (465, 587):
        raise ValueError("Authenticated SMTP requires TLS on port 465 or 587")
    s.login(d["user"], d["pass"])
s.send_message(msg)
s.quit()
"#;
        let mut child = Command::new("python3")
            .arg("-c")
            .arg(py)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Failed to launch mailer: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(payload.as_bytes())
                .map_err(|e| format!("Failed to pass email payload: {e}"))?;
        }
        let out = child
            .wait_with_output()
            .map_err(|e| format!("Mailer failed: {e}"))?;
        if out.status.success() {
            Ok(())
        } else {
            Err("SMTP delivery failed; check server mail configuration.".to_string())
        }
    })
    .await
    .map_err(|e| format!("Mailer task error: {e}"))?
}

async fn admin_crm_reply(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CrmReplyRequest>,
) -> Result<Json<db::EmailReplyRow>, (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    if user.role != "owner" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Only the owner can send outbound email replies." })),
        ));
    }
    let t = req.target_type.trim().to_ascii_lowercase();
    let to = req.recipient_email.trim().to_string();
    let subj = req.subject.trim().to_string();
    let body = req.body.trim().to_string();
    if !is_valid_crm_target(&t) || !valid_email(&to) || subj.contains(['\r', '\n']) || subj.is_empty() || subj.len() > 200 || body.is_empty() || body.len() > 20_000 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Valid target, recipient email, subject, and reply body are required." })),
        ));
    }
    check_rate_limit(&state, &headers, "mail", 10)?;
    let delivery = send_smtp_email(to.clone(), subj.clone(), body.clone()).await;
    let (status, err_detail) = match &delivery {
        Ok(()) => ("sent", None),
        Err(e) => ("failed", Some(e.as_str())),
    };
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    let row = db::log_email_reply(
        &conn,
        &t,
        req.target_id.trim(),
        &to,
        &subj,
        &body,
        &user.display_name,
        status,
        err_detail,
        unix_now(),
    )
    .map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to log reply." })),
        )
    })?;
    Ok(Json(row))
}

async fn admin_crm_export_csv(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<([(header::HeaderName, &'static str); 2], String), (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    if user.role != "owner" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Owner access required to export CRM CSV." })),
        ));
    }
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    let leads = db::list_crm_leads(&conn).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to export CRM leads." })),
        )
    })?;
    let mut csv = String::from("type,id,name,email,subject,status,notes,replies,created_at\n");
    for l in leads {
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{},{}\n",
            csv_escape(&l.target_type),
            csv_escape(&l.target_id),
            csv_escape(&l.name),
            csv_escape(&l.email),
            csv_escape(&l.subject),
            csv_escape(&l.status),
            l.note_count,
            l.reply_count,
            l.created_at
        ));
    }
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (header::CONTENT_DISPOSITION, "attachment; filename=\"swara-crm-leads.csv\""),
        ],
        csv,
    ))
}

async fn stats(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<db::ReportSummary>, (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    if !is_staff_role(&user.role) {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Staff access required." })),
        ));
    }
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    let summary = db::counts(&conn).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to load counts." })),
        )
    })?;
    Ok(Json(summary))
}

async fn get_blog(
    State(state): State<AppState>,
) -> Result<Json<Vec<db::BlogPost>>, (StatusCode, Json<serde_json::Value>)> {
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    let list = db::list_blog_posts(&conn).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to load blog posts." })),
        )
    })?;
    Ok(Json(list))
}

async fn get_blog_by_slug(
    State(state): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Json<db::BlogPost>, (StatusCode, Json<serde_json::Value>)> {
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    match db::get_blog_post(&conn, &slug) {
        Ok(Some(p)) => Ok(Json(p)),
        Ok(None) => Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "Blog post not found." })),
        )),
        Err(_) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to read blog post." })),
        )),
    }
}

async fn admin_upsert_blog(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<BlogUpsertRequest>,
) -> Result<(StatusCode, Json<db::BlogPost>), (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    if user.role != "owner" && user.role != "writer" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Only owners or writers can publish blog posts." })),
        ));
    }
    if req.title.trim().is_empty() || req.title.len() > 500 || req.body.len() > 100_000 || req.body.trim().len() < 10 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(
                serde_json::json!({ "error": "Title and at least 10 characters of content are required." }),
            ),
        ));
    }
    let slug = req
        .slug
        .as_deref()
        .map(slugify)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| slugify(&req.title));
    if slug.is_empty() || slug.len() > 180 { return Err(bad_request("Invalid blog slug.")); }
    let post = db::BlogPost {
        slug,
        tag: if req.tag.trim().is_empty() {
            "Update".to_string()
        } else {
            req.tag.trim().to_string()
        },
        title: req.title.trim().to_string(),
        excerpt: if req.excerpt.trim().is_empty() {
            req.body.trim().chars().take(160).collect()
        } else {
            req.excerpt.trim().to_string()
        },
        body: req.body.trim().to_string(),
        author: if req.author.trim().is_empty() {
            user.display_name
        } else {
            req.author.trim().to_string()
        },
        featured: req.featured,
        published_at: today_iso(),
    };
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    db::upsert_blog_post(&conn, &post).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to save blog post." })),
        )
    })?;
    emit_notification(
        "BLOG",
        &post.slug,
        &format!("title={} author={}", post.title, post.author),
    );
    Ok((StatusCode::CREATED, Json(post)))
}

async fn admin_delete_blog(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    if user.role != "owner" && user.role != "writer" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Only owners or writers can delete blog posts." })),
        ));
    }
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    db::delete_blog_post(&conn, &slug).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to delete blog post." })),
        )
    })?;
    Ok(Json(serde_json::json!({ "ok": true, "slug": slug })))
}

async fn admin_list_reports(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<db::ReportRow>>, (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    if user.role != "owner" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Owner access required." })),
        ));
    }
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    let rows = db::list_reports(&conn).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to load reports." })),
        )
    })?;
    Ok(Json(rows))
}

async fn admin_set_report_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<StatusUpdateRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    if user.role != "owner" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Owner access required." })),
        ));
    }
    if !matches!(req.status.trim(), "received" | "reviewing" | "resolved") { return Err(bad_request("Invalid status.")); }
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    let changed = db::update_report_status(&conn, &id, req.status.trim()).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to update report." })),
        )
    })?;
    if changed == 0 { return Err((StatusCode::NOT_FOUND, Json(serde_json::json!({"error": "Record not found."})))); }
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn admin_list_contacts(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<db::ContactRow>>, (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    if user.role != "owner" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Owner access required." })),
        ));
    }
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    let rows = db::list_contacts(&conn).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to load messages." })),
        )
    })?;
    Ok(Json(rows))
}

async fn admin_set_contact_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<StatusUpdateRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    if user.role != "owner" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Owner access required." })),
        ));
    }
    if !matches!(req.status.trim(), "new" | "replied" | "archived") { return Err(bad_request("Invalid status.")); }
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    let changed = db::update_contact_status(&conn, &id, req.status.trim()).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to update message." })),
        )
    })?;
    if changed == 0 { return Err((StatusCode::NOT_FOUND, Json(serde_json::json!({"error": "Record not found."})))); }
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn get_site_settings(
    State(state): State<AppState>,
) -> Result<Json<std::collections::HashMap<String, String>>, (StatusCode, Json<serde_json::Value>)>
{
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    let map = db::get_all_settings(&conn).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to load settings." })),
        )
    })?;
    Ok(Json(map))
}

async fn admin_update_settings(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SettingsUpdateRequest>,
) -> Result<Json<std::collections::HashMap<String, String>>, (StatusCode, Json<serde_json::Value>)>
{
    let user = require_user(&state, &headers)?;
    if user.role != "owner" {
        return Err((
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({ "error": "Only owner titanium can change site settings." })),
        ));
    }
    let settings = [
        ("site_banner", req.site_banner),
        ("contact_email", req.contact_email),
        ("site_tagline", req.site_tagline),
        ("site_mode", req.site_mode),
        ("maintenance_message", req.maintenance_message),
    ];
    for (key, value) in &settings {
        if let Some(value) = value {
            if value.chars().count() > 2000
                || (*key == "site_mode"
                    && !["online", "maintenance", "offline"].contains(&value.as_str()))
            {
                return Err((
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({"error": "Invalid site setting."})),
                ));
            }
        }
    }
    let fail = |_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Could not save settings."})),
        )
    };
    let mut conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Database lock failed."})),
        )
    })?;
    let tx = conn.transaction().map_err(fail)?;
    for (key, value) in settings {
        if let Some(value) = value {
            db::set_setting(&tx, key, value.trim()).map_err(fail)?;
        }
    }
    tx.commit().map_err(fail)?;
    let map = db::get_all_settings(&conn).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to reload settings." })),
        )
    })?;
    Ok(Json(map))
}

async fn get_blog_rss(
    State(state): State<AppState>,
) -> Result<([(header::HeaderName, &'static str); 1], String), (StatusCode, Json<serde_json::Value>)>
{
    let conn = state.db.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Database lock failed." })),
        )
    })?;
    let posts = db::list_blog_posts(&conn).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Failed to load blog posts." })),
        )
    })?;
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:atom="http://www.w3.org/2005/Atom">
  <channel>
    <title>Swara Studio Blog &amp; Announcements</title>
    <link>https://studio.swarupbaral.in/blog/</link>
    <description>News, updates, releases, and accessibility notes from Swara Studio.</description>
    <atom:link href="https://studio.swarupbaral.in/api/blog/feed.xml" rel="self" type="application/rss+xml" />
"#,
    );
    for p in posts {
        xml.push_str(&format!(
            "    <item><title>{}</title><link>https://studio.swarupbaral.in/blog/post/?slug={}</link><description>{}</description><dc:creator>{}</dc:creator><guid isPermaLink=\"false\">{}</guid></item>\n",
            esc(&p.title),
            esc(&p.slug),
            esc(&p.excerpt),
            esc(&p.author),
            esc(&p.slug),
        ));
    }
    xml.push_str("  </channel>\n</rss>\n");
    Ok((
        [(header::CONTENT_TYPE, "application/rss+xml; charset=utf-8")],
        xml,
    ))
}

#[derive(Deserialize)]
struct ProjectUpsertRequest {
    id: Option<String>,
    title: String,
    notes: String,
    #[serde(default = "default_instrument")]
    instrument: String,
    #[serde(default = "default_bpm")]
    bpm: i64,
    #[serde(default = "default_sargam_root_i64")]
    sargam_root: i64,
    #[serde(default)]
    transpose: i64,
}

fn default_instrument() -> String { "splendid-grand".to_string() }
fn default_bpm() -> i64 { 100 }
fn default_sargam_root_i64() -> i64 { 60 }

async fn list_projects(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<db::ProjectRow>>, (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    let conn = state.db.lock().map_err(|_| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": "Database lock failed." })))
    })?;
    let rows = db::list_user_projects(&conn, &user.username).map_err(|_| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": "Failed to load projects." })))
    })?;
    Ok(Json(rows))
}

async fn save_project(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ProjectUpsertRequest>,
) -> Result<(StatusCode, Json<db::ProjectRow>), (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    let title = req.title.trim();
    let notes = req.notes.trim();
    let instrument = req.instrument.trim();
    let valid_instruments = [
        "splendid-grand",
        "electric-piano",
        "rhodes-ep",
        "acoustic-grand",
        "guitar-nylon",
        "guitar-steel",
        "concert-flute",
        "pan-flute",
        "strings",
        "sitar",
        "drum-kit",
    ];
    if title.is_empty() || title.chars().count() > 120 || notes.is_empty() || req.notes.len() > 50_000 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Provide a project title (1-120 chars) and non-empty notes." })),
        ));
    }
    if !valid_instruments.contains(&instrument) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Unsupported instrument selected." })),
        ));
    }
    let conn = state.db.lock().map_err(|_| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": "Database lock failed." })))
    })?;
    let row = db::upsert_user_project(
        &conn,
        &user.username,
        req.id.as_deref(),
        title,
        notes,
        instrument,
        req.bpm.clamp(40, 240),
        req.sargam_root.clamp(24, 96),
        req.transpose.clamp(-12, 12),
        unix_now(),
    )
    .map_err(|_| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": "Failed to save project." })))
    })?;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn delete_project(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let user = require_user(&state, &headers)?;
    let conn = state.db.lock().map_err(|_| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": "Database lock failed." })))
    })?;
    let deleted = db::delete_user_project(&conn, &user.username, id.trim()).map_err(|_| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": "Failed to delete project." })))
    })?;
    if !deleted {
        return Err((StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": "Project not found." }))));
    }
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn site_availability(
    State(state): State<AppState>,
    req: axum::http::Request<axum::body::Body>,
    next: axum::middleware::Next,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    let path = req.uri().path();
    let is_public_page = !path.starts_with("/api/")
        && !path.starts_with("/admin")
        && !path.starts_with("/login")
        && !path.starts_with("/help/setup")
        && req
            .headers()
            .get(header::ACCEPT)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.contains("text/html"));
    if (path.starts_with("/api/") || is_public_page)
        && !path.starts_with("/api/admin/")
        && !path.starts_with("/api/auth/")
        && path != "/api/site-settings"
        && path != "/api/health"
        && req.method() != Method::OPTIONS
        && !require_user(&state, req.headers()).is_ok_and(|u| is_staff_role(&u.role))
    {
        let settings = state
            .db
            .lock()
            .ok()
            .and_then(|conn| db::get_all_settings(&conn).ok());
        match settings {
            Some(settings)
                if settings
                    .get("site_mode")
                    .map(String::as_str)
                    .unwrap_or("online")
                    == "online" => {}
            settings => {
                let message = settings
                    .as_ref()
                    .and_then(|s| s.get("maintenance_message"))
                    .map(String::as_str)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Swara Studio is temporarily unavailable.");
                if is_public_page {
                    let escaped = message
                        .replace('&', "&amp;")
                        .replace('<', "&lt;")
                        .replace('>', "&gt;");
                    let html = format!("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><meta http-equiv=\"refresh\" content=\"15\"><title>Swara Studio unavailable</title></head><body><main><h1>Swara Studio is temporarily unavailable</h1><p>{escaped}</p><p>This page checks again every 15 seconds.</p><p><a href=\"/admin/\">Admin console</a></p></main></body></html>");
                    return (
                        StatusCode::SERVICE_UNAVAILABLE,
                        [
                            (header::CACHE_CONTROL, "no-store"),
                            (header::RETRY_AFTER, "15"),
                        ],
                        axum::response::Html(html),
                    )
                        .into_response();
                }
                return (
                    StatusCode::SERVICE_UNAVAILABLE,
                    [
                        (header::CACHE_CONTROL, "no-store"),
                        (header::RETRY_AFTER, "30"),
                    ],
                    Json(serde_json::json!({"error": message})),
                )
                    .into_response();
            }
        }
    }
    next.run(req).await
}

async fn security_headers(
    req: axum::http::Request<axum::body::Body>,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let path = req.uri().path();
    let api = path.starts_with("/api/");
    let sensitive = api || path.starts_with("/help/setup") || path.starts_with("/profile") || path.starts_with("/admin") || path.starts_with("/login");
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    if sensitive {
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    h.insert(
        header::STRICT_TRANSPORT_SECURITY,
        HeaderValue::from_static("max-age=31536000; includeSubDomains"),
    );
    h.insert(
        header::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), geolocation=(), microphone=(self)"),
    );
    res
}

fn build_cors_layer() -> CorsLayer {
    match std::env::var("SWARA_ALLOWED_ORIGIN") {
        Ok(origin) if !origin.trim().is_empty() => {
            if let Ok(val) = HeaderValue::from_str(origin.trim()) {
                return CorsLayer::new()
                    .allow_origin(val)
                    .allow_methods([Method::GET, Method::POST, Method::DELETE, Method::OPTIONS])
                    .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION]);
            }
            CorsLayer::new()
        }
        _ => CorsLayer::new(),
    }
}

#[tokio::main]
async fn main() {
    let db_path = std::env::var("SWARA_DB_PATH").unwrap_or_else(|_| "data/swara.db".to_string());
    let (conn, owner_token) =
        db::init_db(&db_path, unix_now()).expect("Failed to initialize SQLite database");

    if owner_token.is_some() {
        println!("Owner setup is pending. Retrieve the one-time setup token securely from the database.");
    }

    let state = AppState {
        db: Arc::new(Mutex::new(conn)),
        rate_limits: Arc::new(Mutex::new(HashMap::new())),
        started_at: unix_now(),
    };

    let app = Router::new()
        .route("/api/health", get(health))
        .route("/api/instruments", get(get_instruments))
        .route("/api/sample-banks", get(sample_banks))
        .route("/api/parse", post(parse_notes))
        .route("/api/help", get(get_help))
        .route("/api/help/:slug", get(get_help_by_slug))
        .route("/api/blog", get(get_blog))
        .route("/api/blog/feed.xml", get(get_blog_rss))
        .route("/api/blog/:slug", get(get_blog_by_slug))
        .route("/api/site-settings", get(get_site_settings))
        .route("/api/auth/setup-info", post(setup_info))
        .route("/api/auth/setup", post(setup_complete))
        .route("/api/auth/login", post(member_login))
        .route("/api/auth/register", post(auth_register))
        .route("/api/auth/logout", post(admin_logout))
        .route("/api/auth/me", get(auth_me))
        .route("/api/auth/profile", post(auth_update_profile))
        .route("/api/auth/password", post(auth_change_password))
        .route("/api/auth/providers", get(auth_providers))
        .route("/api/auth/google", post(auth_google))
        .route("/api/projects", get(list_projects).post(save_project))
        .route("/api/projects/:id", delete(delete_project))
        .route("/api/admin/login", post(admin_login))
        .route("/api/admin/logout", post(admin_logout))
        .route("/api/admin/help", post(admin_upsert_article))
        .route("/api/admin/help/:slug", delete(admin_delete_article))
        .route("/api/admin/blog", post(admin_upsert_blog))
        .route("/api/admin/blog/:slug", delete(admin_delete_blog))
        .route("/api/admin/reports", get(admin_list_reports))
        .route(
            "/api/admin/reports/:id/status",
            post(admin_set_report_status),
        )
        .route("/api/admin/contacts", get(admin_list_contacts))
        .route(
            "/api/admin/contacts/:id/status",
            post(admin_set_contact_status),
        )
        .route("/api/admin/settings", post(admin_update_settings))
        .route(
            "/api/admin/users",
            get(admin_list_users).post(admin_create_user),
        )
        .route(
            "/api/admin/users/:username/reset-link",
            post(admin_reset_user_link),
        )
        .route("/api/admin/users/:username", delete(admin_delete_user))
        .route("/api/reports", post(submit_report))
        .route("/api/reports/policy", get(dmca_policy))
        .route("/api/contact", post(submit_contact))
        .route("/api/admin/stats", get(stats))
        .route("/api/admin/crm/leads", get(admin_crm_leads))
        .route("/api/admin/crm/notes", post(admin_crm_add_note))
        .route("/api/admin/crm/notes/:target_type/:target_id", get(admin_crm_notes))
        .route("/api/admin/crm/reply", post(admin_crm_reply))
        .route("/api/admin/crm/export.csv", get(admin_crm_export_csv))
        .fallback_service(
            ServeDir::new("frontend/build")
                .not_found_service(ServeFile::new("frontend/build/200.html")),
        )
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            site_availability,
        ))
        .layer(axum::middleware::from_fn(security_headers))
        .layer(build_cors_layer())
        .with_state(state);

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8095);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    println!("Swara Studio running at http://{addr} (db={db_path})");
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind port");
    axum::serve(listener, app).await.expect("Server error");
}

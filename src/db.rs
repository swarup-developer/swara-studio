//! SQLite database layer for Swara Studio:
//! - users (owner `titanium`, invited writers/readers, one-time setup tokens)
//! - help_articles (blog-style Help Center with author attribution & cross-links)
//! - reports (DMCA, copyright, accessibility, abuse)
//! - contact_messages (Contact Us submissions)

use argon2::{Argon2, PasswordHasher, PasswordVerifier, password_hash::{PasswordHash, SaltString}};
use rusqlite::{params, Connection, OptionalExtension, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::Path};

#[derive(Clone, Debug, Serialize)]
pub struct HelpArticle {
    pub slug: String,
    pub category: String,
    pub title: String,
    pub summary: String,
    pub body: String,
    pub author: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct UserInfo {
    pub username: String,
    pub display_name: String,
    pub role: String,
    pub has_password: bool,
    pub setup_pending: bool,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct BlogPost {
    pub slug: String,
    pub tag: String,
    pub title: String,
    pub excerpt: String,
    pub body: String,
    pub author: String,
    pub featured: bool,
    pub published_at: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ReportRow {
    pub id: String,
    pub created_at: i64,
    pub kind: String,
    pub reporter_name: String,
    pub reporter_email: String,
    pub target_ref: String,
    pub details: String,
    pub good_faith: bool,
    pub status: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ContactRow {
    pub id: String,
    pub created_at: i64,
    pub name: String,
    pub email: String,
    pub subject: String,
    pub message: String,
    pub status: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ReportSummary {
    pub total_reports: i64,
    pub total_contacts: i64,
    pub total_articles: i64,
    pub total_users: i64,
    pub total_blog_posts: i64,
}

pub fn random_hex(bytes_len: usize) -> String {
    let mut buf = vec![0u8; bytes_len];
    File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut buf))
        .expect("Secure randomness unavailable");
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn stretch_sha256(salt: &str, password: &str, rounds: u32) -> String {
    let mut buf = format!("{salt}:{password}").into_bytes();
    let mut out = Sha256::digest(&buf);
    for _ in 1..rounds {
        let mut h = Sha256::new();
        h.update(out);
        h.update(salt.as_bytes());
        out = h.finalize();
    }
    buf.clear();
    out.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn hash_password(password: &str) -> String {
    let salt = SaltString::encode_b64(random_hex(16).as_bytes()).expect("valid salt");
    Argon2::default().hash_password(password.as_bytes(), &salt).expect("password hashing failed").to_string()
}

pub fn verify_password(password: &str, stored: &str) -> bool {
    if stored.starts_with("$argon2id$") {
        return PasswordHash::new(stored).is_ok_and(|hash| Argon2::default().verify_password(password.as_bytes(), &hash).is_ok());
    }
    let parts: Vec<&str> = stored.split('$').collect();
    match parts.as_slice() {
        ["sha256iter", rounds_s, salt, expected_hex] => {
            let Ok(rounds) = rounds_s.parse::<u32>() else {
                return false;
            };
            if rounds == 0 || rounds > 500_000 {
                return false;
            }
            let actual_hex = stretch_sha256(salt, password, rounds);
            constant_time_eq(actual_hex.as_bytes(), expected_hex.as_bytes())
        }
        // Legacy single-round SHA-256 fallback (upgraded transparently on login)
        ["sha256", salt, expected_hex] => {
            let digest = Sha256::digest(format!("{salt}:{password}").as_bytes());
            let actual_hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
            constant_time_eq(actual_hex.as_bytes(), expected_hex.as_bytes())
        }
        _ => false,
    }
}

fn session_digest(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}

pub fn save_session(
    conn: &Connection,
    token: &str,
    username: &str,
    display_name: &str,
    role: &str,
    expires_at: i64,
    now_unix: i64,
) -> Result<()> {
    conn.execute("DELETE FROM sessions WHERE expires_at <= ?1", params![now_unix])?;
    conn.execute(
        "INSERT OR REPLACE INTO sessions (token, username, display_name, role, expires_at, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![session_digest(token), username, display_name, role, expires_at, now_unix],
    )?;
    Ok(())
}

pub fn load_session(
    conn: &Connection,
    token: &str,
    now_unix: i64,
) -> Result<Option<(String, String, String, i64)>> {
    conn.query_row(
        "SELECT u.username, u.display_name, u.role, s.expires_at FROM sessions s
         JOIN users u ON u.username = s.username
         WHERE s.token = ?1 AND s.expires_at > ?2 AND u.setup_used = 1",
        params![session_digest(token), now_unix],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )
    .optional()
}

pub fn delete_session(conn: &Connection, token: &str) -> Result<()> {
    conn.execute("DELETE FROM sessions WHERE token = ?1", params![session_digest(token)])?;
    Ok(())
}

pub fn revoke_other_sessions(conn: &Connection, username: &str, token: &str) -> Result<()> {
    conn.execute("DELETE FROM sessions WHERE username = ?1 AND token != ?2", params![username, session_digest(token)])?;
    Ok(())
}

pub fn delete_user_sessions(conn: &Connection, username: &str) -> Result<()> {
    conn.execute("DELETE FROM sessions WHERE username = ?1", params![username])?;
    Ok(())
}

pub fn get_user_profile(
    conn: &Connection,
    username: &str,
) -> Result<Option<(String, String, String, bool, i64)>> {
    conn.query_row(
        "SELECT username, display_name, role, (password_hash IS NOT NULL), created_at
         FROM users WHERE username = ?1",
        params![username],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, i64>(3)? != 0, r.get(4)?)),
    )
    .optional()
}

pub fn update_user_display_name(
    conn: &Connection,
    username: &str,
    display_name: &str,
) -> Result<()> {
    conn.execute(
        "UPDATE users SET display_name = ?1 WHERE username = ?2",
        params![display_name, username],
    )?;
    conn.execute(
        "UPDATE sessions SET display_name = ?1 WHERE username = ?2",
        params![display_name, username],
    )?;
    Ok(())
}

pub fn update_user_password(
    conn: &Connection,
    username: &str,
    new_password: &str,
) -> Result<()> {
    let hash = hash_password(new_password);
    conn.execute(
        "UPDATE users SET password_hash = ?1, setup_used = 1, setup_token = NULL WHERE username = ?2",
        params![hash, username],
    )?;
    Ok(())
}

pub fn init_db(db_path: &str, now_unix: i64) -> Result<(Connection, Option<String>)> {
    if let Some(parent) = Path::new(db_path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let conn = Connection::open(db_path)?;
    // High-concurrency SQLite tuning for 1,000-2,000+ concurrent users
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = NORMAL;
        PRAGMA busy_timeout = 5000;
        PRAGMA temp_store = MEMORY;
        PRAGMA cache_size = -64000;
        PRAGMA foreign_keys = ON;
        ",
    )?;

    // Only seed newly created tables. An empty existing table may be intentional.
    let new_table = |name: &str| -> Result<bool> {
        conn.query_row(
            "SELECT NOT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
            params![name],
            |row| row.get(0),
        )
    };
    let seed_help = new_table("help_articles")?;
    let seed_blog = new_table("blog_posts")?;

    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS users (
            username TEXT PRIMARY KEY,
            display_name TEXT NOT NULL,
            role TEXT NOT NULL,
            password_hash TEXT,
            setup_token TEXT UNIQUE,
            setup_used INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS sessions (
            token TEXT PRIMARY KEY,
            username TEXT NOT NULL,
            display_name TEXT NOT NULL,
            role TEXT NOT NULL,
            expires_at INTEGER NOT NULL,
            created_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS crm_notes (
            id TEXT PRIMARY KEY,
            target_type TEXT NOT NULL,
            target_id TEXT NOT NULL,
            author TEXT NOT NULL,
            note TEXT NOT NULL,
            created_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS email_replies (
            id TEXT PRIMARY KEY,
            target_type TEXT NOT NULL,
            target_id TEXT NOT NULL,
            recipient_email TEXT NOT NULL,
            subject TEXT NOT NULL,
            body TEXT NOT NULL,
            sent_by TEXT NOT NULL,
            delivery_status TEXT NOT NULL,
            error_detail TEXT,
            created_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS projects (
            id TEXT PRIMARY KEY,
            owner_username TEXT NOT NULL,
            title TEXT NOT NULL,
            notes TEXT NOT NULL,
            instrument TEXT NOT NULL,
            bpm INTEGER NOT NULL,
            sargam_root INTEGER NOT NULL,
            transpose INTEGER NOT NULL DEFAULT 0,
            updated_at INTEGER NOT NULL,
            created_at INTEGER NOT NULL,
            FOREIGN KEY (owner_username) REFERENCES users(username) ON DELETE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_projects_owner ON projects(owner_username, updated_at DESC);

        CREATE INDEX IF NOT EXISTS idx_sessions_expires ON sessions(expires_at);
        CREATE INDEX IF NOT EXISTS idx_users_role ON users(role);
        CREATE INDEX IF NOT EXISTS idx_crm_notes_target ON crm_notes(target_type, target_id);
        CREATE INDEX IF NOT EXISTS idx_email_replies_target ON email_replies(target_type, target_id);

        CREATE TABLE IF NOT EXISTS help_articles (
            slug TEXT PRIMARY KEY,
            category TEXT NOT NULL,
            title TEXT NOT NULL,
            summary TEXT NOT NULL,
            body TEXT NOT NULL,
            author TEXT NOT NULL DEFAULT 'Swara Studio Team',
            updated_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS reports (
            id TEXT PRIMARY KEY,
            created_at INTEGER NOT NULL,
            kind TEXT NOT NULL,
            reporter_name TEXT NOT NULL,
            reporter_email TEXT NOT NULL,
            target_ref TEXT NOT NULL,
            details TEXT NOT NULL,
            good_faith INTEGER NOT NULL DEFAULT 0,
            status TEXT NOT NULL DEFAULT 'received'
        );

        CREATE TABLE IF NOT EXISTS contact_messages (
            id TEXT PRIMARY KEY,
            created_at INTEGER NOT NULL,
            name TEXT NOT NULL,
            email TEXT NOT NULL,
            subject TEXT NOT NULL,
            message TEXT NOT NULL,
            status TEXT NOT NULL DEFAULT 'new'
        );

        CREATE TABLE IF NOT EXISTS blog_posts (
            slug TEXT PRIMARY KEY,
            tag TEXT NOT NULL,
            title TEXT NOT NULL,
            excerpt TEXT NOT NULL,
            body TEXT NOT NULL,
            author TEXT NOT NULL,
            featured INTEGER NOT NULL DEFAULT 0,
            published_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS site_settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        ",
    )?;

    // Safe migration if upgrading an existing DB without the `author` column
    let has_author: bool = {
        let mut stmt = conn.prepare("PRAGMA table_info(help_articles)")?;
        let mut found = false;
        let rows = stmt.query_map([], |r| r.get::<_, String>(1))?;
        for col in rows.flatten() {
            if col == "author" {
                found = true;
                break;
            }
        }
        found
    };
    if !has_author {
        conn.execute(
            "ALTER TABLE help_articles ADD COLUMN author TEXT NOT NULL DEFAULT 'Swara Studio Team'",
            [],
        )?;
    }

    // Remove old plaintext session credentials and orphaned sessions.
    conn.execute("DELETE FROM sessions WHERE length(token) != 64 OR username NOT IN (SELECT username FROM users)", [])?;
    let has_google_sub = {
        let mut stmt = conn.prepare("PRAGMA table_info(users)")?;
        let cols = stmt.query_map([], |r| r.get::<_, String>(1))?.collect::<Result<Vec<_>>>()?;
        cols.iter().any(|c| c == "google_sub")
    };
    if !has_google_sub {
        conn.execute("ALTER TABLE users ADD COLUMN google_sub TEXT", [])?;
    }
    conn.execute("CREATE UNIQUE INDEX IF NOT EXISTS idx_users_google_sub ON users(google_sub)", [])?;
    let has_setup_expires: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('users') WHERE name='setup_expires_at')",
        [],
        |r| r.get(0),
    )?;
    if !has_setup_expires {
        conn.execute("ALTER TABLE users ADD COLUMN setup_expires_at INTEGER", [])?;
    }
    let has_transpose: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('projects') WHERE name='transpose')",
        [],
        |r| r.get(0),
    )?;
    if !has_transpose {
        conn.execute("ALTER TABLE projects ADD COLUMN transpose INTEGER NOT NULL DEFAULT 0", [])?;
    }
    if seed_help {
        seed_help_articles(&conn)?;
    }
    if seed_blog {
        seed_blog_posts(&conn)?;
    }
    seed_default_settings(&conn)?;
    let owner_token = ensure_owner_account(&conn, now_unix)?;
    Ok((conn, owner_token))
}

fn seed_default_settings(conn: &Connection) -> Result<()> {
    let defaults = [
        ("site_banner", ""),
        ("site_mode", "online"),
        (
            "maintenance_message",
            "Swara Studio is temporarily unavailable. Please check back soon.",
        ),
        ("contact_email", "dmca@swarupbaral.in"),
        ("site_tagline", "Play • Learn • Create"),
    ];
    for (k, v) in defaults {
        conn.execute(
            "INSERT OR IGNORE INTO site_settings (key, value) VALUES (?1, ?2)",
            params![k, v],
        )?;
    }
    Ok(())
}

fn seed_blog_posts(conn: &Connection) -> Result<()> {
    let posts = [
        (
            "introducing-swara-studio",
            "Announcement",
            "Introducing Swara Studio: Lifelike Music for Everyone",
            "Paste notes in Western or Indian Sargam format and hear real acoustic Grand Piano, Guitar, Flute, and Strings—crafted to be 100% accessible.",
            "Today we are excited to welcome you to **Swara Studio**, a welcoming music-creation and practice space built for **blind, low-vision, and sighted musicians** alike.\n\n## Why We Built It\nMost online note players sound robotic and ignore keyboard and screen-reader accessibility. Swara Studio pairs **multi-velocity acoustic recordings** with concert-hall reverb, body resonance, stereo panning, and full **WCAG 2.2** keyboard support.\n\n## Highlights You Can Try Right Now\n- **Instant Process & Play** right on the Home page\n- **8 expressive instruments** switchable with `Alt+1`–`8`\n- **Western & Indian Sargam** notation with movable tonic (`Sa`)\n- **Installable App (PWA)** for desktop and mobile\n\n> Open the [Live Studio](../studio/) or explore our [Help Center](../help/) to start creating.",
            "Titanium",
            1,
            "2026-12-19",
        ),
        (
            "december-2026-studio-update",
            "Release",
            "December 2026 Update: Process-to-MIDI, Blog & Full Admin Control",
            "This release introduces our Process & Build MIDI flow, Share Dialog, installable PWA support, Google-style Help Center, and this new Blog & Announcements page.",
            "We have been listening closely to feedback and just rolled out our biggest update yet.\n\n## What’s New\n1. **Process & Build MIDI Workflow:** Verify your notes, build a real `.mid` file first, then play, pause, download, or share.\n2. **Accessible Share Dialog:** One-click copyable links (`#score=...`) that preserve notes, tempo, tonic, and instrument.\n3. **Audio Engine Upgrade:** Added `260 Hz` wooden body resonance, logarithmic velocity curves, and a richer damped concert-hall reverb tail.\n4. **Blog & Full Control Center:** Post announcements, manage Help Center articles, review DMCA/contact submissions, and invite writers or readers right from the Admin panel.\n\nHave a feature request? Send it through our [Contact Us](../contact/) page!",
            "Titanium",
            0,
            "2026-12-19",
        ),
    ];
    for (slug, tag, title, excerpt, body, author, featured, published_at) in posts {
        conn.execute(
            "INSERT OR IGNORE INTO blog_posts (slug, tag, title, excerpt, body, author, featured, published_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![slug, tag, title, excerpt, body, author, featured, published_at],
        )?;
    }
    Ok(())
}

fn ensure_owner_account(conn: &Connection, now_unix: i64) -> Result<Option<String>> {
    let existing: Option<(Option<String>, Option<String>, i64, Option<i64>)> = conn
        .query_row(
            "SELECT password_hash, setup_token, setup_used, setup_expires_at FROM users WHERE username = 'titanium'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;

    match existing {
        None => {
            let token = random_hex(20);
            let expires_at = now_unix + 86_400;
            conn.execute(
                "INSERT INTO users (username, display_name, role, password_hash, setup_token, setup_used, setup_expires_at, created_at)
                 VALUES ('titanium', 'Titanium (Owner)', 'owner', NULL, ?1, 0, ?2, ?3)",
                params![token, expires_at, now_unix],
            )?;
            Ok(Some(token))
        }
        Some((None, Some(token), 0, Some(exp))) if exp > now_unix => Ok(Some(token)),
        Some((None, _, 0, _)) => {
            let token = random_hex(20);
            let expires_at = now_unix + 86_400;
            conn.execute(
                "UPDATE users SET setup_token = ?1, setup_used = 0, setup_expires_at = ?2 WHERE username = 'titanium'",
                params![token, expires_at],
            )?;
            Ok(Some(token))
        }
        _ => Ok(None),
    }
}

pub fn create_user_with_setup(
    conn: &Connection,
    username: &str,
    display_name: &str,
    role: &str,
    now_unix: i64,
) -> Result<String> {
    let token = random_hex(20);
    let expires_at = now_unix + 86_400;
    conn.execute(
        "INSERT INTO users (username, display_name, role, password_hash, setup_token, setup_used, setup_expires_at, created_at)
         VALUES (?1, ?2, ?3, NULL, ?4, 0, ?5, ?6)",
        params![username, display_name, role, token, expires_at, now_unix],
    )?;
    Ok(token)
}

pub fn create_member_user(
    conn: &Connection,
    username: &str,
    display_name: &str,
    password: &str,
    now_unix: i64,
) -> Result<()> {
    let hash = hash_password(password);
    conn.execute(
        "INSERT INTO users (username, display_name, role, password_hash, setup_token, setup_used, created_at)
         VALUES (?1, ?2, 'member', ?3, NULL, 1, ?4)",
        params![username, display_name, hash, now_unix],
    )?;
    Ok(())
}

// Google identities are keyed by the immutable subject, never linked to a
// password account simply because the email strings match.
pub fn upsert_google_user(
    conn: &Connection,
    subject: &str,
    email: &str,
    display_name: &str,
    authoritative_email: bool,
    now_unix: i64,
) -> Result<Option<(String, String, String)>> {
    let uname = email.trim().to_ascii_lowercase();
    let existing = conn.query_row(
        "SELECT username, display_name, role FROM users WHERE google_sub = ?1 AND setup_used = 1 AND role = 'member'",
        params![subject], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    ).optional()?;
    if existing.is_some() {
        return Ok(existing);
    }
    let row: Option<(String, String, Option<String>, Option<String>, i64)> = conn.query_row(
        "SELECT display_name, role, password_hash, google_sub, setup_used FROM users WHERE username = ?1",
        params![uname], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    ).optional()?;
    match row {
        // Migrate old Google-only accounts only for Google-authoritative emails.
        Some((name, role, None, None, 1)) if role == "member" && authoritative_email => {
            conn.execute("UPDATE users SET google_sub = ?1 WHERE username = ?2", params![subject, uname])?;
            Ok(Some((uname, name, role)))
        }
        Some(_) => Ok(None),
        None => {
            conn.execute(
                "INSERT INTO users (username, display_name, role, password_hash, setup_token, setup_used, created_at, google_sub)
                 VALUES (?1, ?2, 'member', NULL, NULL, 1, ?3, ?4)",
                params![uname, display_name, now_unix, subject],
            )?;
            Ok(Some((uname, display_name.to_string(), "member".to_string())))
        }
    }
}

pub fn reset_user_setup_token(conn: &Connection, username: &str) -> Result<Option<String>> {
    let token = random_hex(20);
    let expires_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + 86_400; // 24-hour expiry
    let tx = conn.unchecked_transaction()?;
    let updated = tx.execute(
        "UPDATE users SET setup_token = ?1, setup_used = 0, setup_expires_at = ?2, password_hash = NULL, google_sub = NULL WHERE username = ?3",
        params![token, expires_at, username],
    )?;
    if updated > 0 {
        delete_user_sessions(&tx, username)?;
        tx.commit()?;
        Ok(Some(token))
    } else {
        Ok(None)
    }
}

pub fn find_setup_user(conn: &Connection, token: &str) -> Result<Option<(String, String, String)>> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    conn.query_row(
        "SELECT username, display_name, role FROM users
         WHERE setup_token = ?1 AND setup_used = 0
           AND setup_expires_at IS NOT NULL AND setup_expires_at > ?2",
        params![token, now],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .optional()
}

pub fn consume_setup_token(
    conn: &Connection,
    token: &str,
    new_password: &str,
) -> Result<Option<String>> {
    let tx = conn.unchecked_transaction()?;
    let found = find_setup_user(&tx, token)?;
    if let Some((username, _, _)) = found {
        let hash = hash_password(new_password);
        let changed = tx.execute(
            "UPDATE users SET password_hash = ?1, setup_token = NULL, setup_used = 1, setup_expires_at = NULL
             WHERE username = ?2 AND setup_token = ?3 AND setup_used = 0",
            params![hash, username, token],
        )?;
        if changed != 1 { return Ok(None); }
        delete_user_sessions(&tx, &username)?;
        tx.commit()?;
        Ok(Some(username))
    } else {
        Ok(None)
    }
}

pub fn authenticate_user(
    conn: &Connection,
    username: &str,
    password: &str,
) -> Result<Option<(String, String, String)>> {
    let row: Option<(String, String, String, Option<String>)> = conn
        .query_row(
            "SELECT username, display_name, role, password_hash FROM users WHERE username = ?1 AND setup_used = 1",
            params![username],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    if let Some((u, d, role, Some(hash))) = row {
        if verify_password(password, &hash) {
            return Ok(Some((u, d, role)));
        }
    }
    Ok(None)
}

pub fn list_users(conn: &Connection) -> Result<Vec<UserInfo>> {
    let mut stmt = conn.prepare(
        "SELECT username, display_name, role, password_hash, setup_token, setup_used, created_at
         FROM users ORDER BY created_at ASC",
    )?;
    let mut out = Vec::new();
    let rows = stmt.query_map([], |r| {
        let pw: Option<String> = r.get(3)?;
        let tok: Option<String> = r.get(4)?;
        let used: i64 = r.get(5)?;
        Ok(UserInfo {
            username: r.get(0)?,
            display_name: r.get(1)?,
            role: r.get(2)?,
            has_password: pw.is_some(),
            setup_pending: tok.is_some() && used == 0,
            created_at: r.get(6)?,
        })
    })?;
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn delete_user(conn: &Connection, username: &str) -> Result<usize> {
    if username == "titanium" {
        return Ok(0); // Never allow deleting the owner account
    }
    let tx = conn.unchecked_transaction()?;
    let deleted = tx.execute("DELETE FROM users WHERE username = ?1", params![username])?;
    tx.execute("DELETE FROM projects WHERE owner_username = ?1", params![username])?;
    delete_user_sessions(&tx, username)?;
    tx.commit()?;
    Ok(deleted)
}

fn seed_help_articles(conn: &Connection) -> Result<()> {
    let articles: [(&str, &str, &str, &str, &str, &str); 7] = [
        (
            "getting-started",
            "Basics",
            "Getting Started with Swara Studio",
            "Paste notes, pick a real instrument, and play your first melody in under a minute.",
            "Welcome to Swara Studio! You can turn written notes into expressive, acoustic music right in your browser.\n\n## Quick Steps\n1. Open the Home page for an instant preview, or go to the Live Studio for full controls.\n2. Type or paste notes using [Western Notation](western-notation) or [Indian Sargam](sargam-notation).\n3. Click **Process & Build MIDI** to prepare your melody and generate a real `.mid` file.\n4. Press **Play** (or `Ctrl+Enter` / `Space`) to hear your song on Grand Piano, Guitar, Flute, or Strings.\n5. Export your song as a MIDI file or share it using the **Share** dialog.\n\n> Tip: Press `Alt+1` through `Alt+8` anytime to switch instruments instantaneously.\n\n## Where to Go Next\n- Learn harmonies in [Using Chords, Durations, and the Metronome](chords-and-rhythm)\n- Explore [Screen Readers & Keyboard Shortcuts](accessibility-shortcuts)",
            "Titanium",
        ),
        (
            "western-notation",
            "Notation",
            "Western Note Notation Guide",
            "How to write pitches, sharps, flats, octaves, durations, and chords.",
            "Use letter names `C`, `D`, `E`, `F`, `G`, `A`, `B` followed by an optional sharp (`#`), flat (`b`), and octave number (`C4` is Middle C).\n\n## Examples\n- Single notes: `C4 D4 E4 F#4 Bb3`\n- Holds and durations: `C4:2 G4:0.5`\n- Rests: `-` or `-:2`\n- Chords: `[C4 E4 G4]:2 [A3 C4 E4]:2`\n- Comments: Start a line with `#` or write `//` after notes.\n\n## Related Guides\n- Prefer classical notation? Read the [Indian Sargam & Tonic (Sa) Guide](sargam-notation).\n- Ready to layer harmonies? Check [Using Chords, Durations, and the Metronome](chords-and-rhythm).",
            "Titanium",
        ),
        (
            "sargam-notation",
            "Notation",
            "Indian Sargam & Tonic (Sa) Guide",
            "Write classical or film melodies using Sa Re Ga Ma Pa Dha Ni with movable tonic.",
            "Swara Studio supports full Indian Sargam notation so you can write classical raags or film melodies naturally.\n\n## Note Reference\n- **Shuddha notes:** `Sa Re Ga Ma Pa Dha Ni`\n- **Komal (flat) notes:** `re ga dha ni` (or `r g d n`)\n- **Tivra Ma:** `Ma#` (or `M#`)\n- **Lower octave (Mandra):** `.Ni .Dha`\n- **Upper octave (Taar):** `Sa' Re'` (curly apostrophes like `Sa’` work too!)\n\n> Use the **Sa =** tonic selector (`C4` through `B4`) in the Studio to match your vocal or flute scale.\n\nNext up: [Getting Started with Swara Studio](getting-started).",
            "Titanium",
        ),
        (
            "chords-and-rhythm",
            "Studio",
            "Using Chords, Durations, and the Metronome",
            "Layer full harmonies, control timing, and practice in rhythm.",
            "Wrap simultaneous notes in square brackets to play rich chords: `[C3 G3 E4]:2`.\n\n## Helpful Shortcuts\n- Click the **Quick Chord** buttons above the note editor to insert `C Major`, `A Minor`, `F Major`, `G Major`, or `Sa-Ga-Pa`.\n- Turn on the **Metronome** in the **Instruments & Mix** tab for a crisp beat click accented every 4 beats.\n- Drag the **Tempo (BPM)** slider smoothly even while playing.\n\nSee also: [Importing and Exporting MIDI (.mid) Files](midi-import-export).",
            "Titanium",
        ),
        (
            "midi-import-export",
            "Studio",
            "Importing and Exporting MIDI (.mid) Files",
            "Bring existing MIDI melodies into Swara Studio or export yours to any DAW.",
            "## Importing a MIDI File\nOpen the **Timeline & Export** tab and click **Import MIDI** (or drag and drop any `.mid` file directly onto the Note Editor). Swara Studio reads tempo and notes automatically and converts them into editable notation.\n\n## Exporting Your Creation\nClick **Process & Build MIDI**, then click **Download MIDI (.mid)** to save a Standard MIDI File compatible with FL Studio, Logic Pro, Ableton, MuseScore, and mobile DAWs.",
            "Titanium",
        ),
        (
            "accessibility-shortcuts",
            "Accessibility",
            "Screen Readers & Keyboard Shortcuts",
            "Complete guide for blind, low-vision, and keyboard-first musicians.",
            "Swara Studio is designed from day one for NVDA, JAWS, VoiceOver, and TalkBack.\n\n## Essential Shortcuts\n- `Space`: Play / Pause / Resume (outside editors)\n- `Ctrl + Enter`: Play / Pause from anywhere\n- `Escape`: Stop playback\n- `Alt + Up / Down`: Transpose +1 / -1 semitone\n- `Alt + Left / Right`: Change BPM by 5\n- `Alt + 1` to `8`: Switch instruments instantly\n- `Tab` on Piano Keys: Navigate chromatically (`C3`, `C#3`, `D3`…)\n\nOpen the header **Menu** to switch between **Dark Studio**, **High Contrast (AAA)**, and **Soft Light** themes, and scale text size up to `150%`.",
            "Titanium",
        ),
        (
            "privacy-and-rights",
            "Policies",
            "Privacy, Copyright & Submitting Reports",
            "How local-first storage works and how to submit a DMCA or issue report.",
            "Your notes stay private inside your own browser unless you export them or share a link.\n\n## Rights & Reporting\nUsers are solely responsible for ensuring they have rights to any melody they input or share. To report copyrighted content, an accessibility barrier, or abuse, visit the **Terms & DMCA** page. Every report is saved securely with a tracking ID for prompt review.",
            "Titanium",
        ),
    ];

    for (slug, category, title, summary, body, author) in articles {
        conn.execute(
            "INSERT OR IGNORE INTO help_articles (slug, category, title, summary, body, author, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, '2026-12-19')",
            params![slug, category, title, summary, body, author],
        )?;
    }
    Ok(())
}

pub fn list_help_articles(conn: &Connection, query: Option<&str>) -> Result<Vec<HelpArticle>> {
    let mut out = Vec::new();
    let sql = if query.map(|q| !q.trim().is_empty()).unwrap_or(false) {
        "SELECT slug, category, title, summary, body, author, updated_at
         FROM help_articles
         WHERE lower(title) LIKE ?1 OR lower(summary) LIKE ?1 OR lower(body) LIKE ?1 OR lower(category) LIKE ?1 OR lower(author) LIKE ?1
         ORDER BY category, title"
    } else {
        "SELECT slug, category, title, summary, body, author, updated_at
         FROM help_articles
         ORDER BY category, title"
    };

    let mut stmt = conn.prepare(sql)?;
    let map_row = |row: &rusqlite::Row<'_>| {
        Ok(HelpArticle {
            slug: row.get(0)?,
            category: row.get(1)?,
            title: row.get(2)?,
            summary: row.get(3)?,
            body: row.get(4)?,
            author: row.get(5)?,
            updated_at: row.get(6)?,
        })
    };

    if let Some(q) = query.filter(|q| !q.trim().is_empty()) {
        let like = format!("%{}%", q.trim().to_lowercase());
        for item in stmt.query_map(params![like], map_row)? {
            out.push(item?);
        }
    } else {
        for item in stmt.query_map([], map_row)? {
            out.push(item?);
        }
    }
    Ok(out)
}

pub fn get_help_article(conn: &Connection, slug: &str) -> Result<Option<HelpArticle>> {
    conn.query_row(
        "SELECT slug, category, title, summary, body, author, updated_at
         FROM help_articles WHERE slug = ?1",
        params![slug],
        |row| {
            Ok(HelpArticle {
                slug: row.get(0)?,
                category: row.get(1)?,
                title: row.get(2)?,
                summary: row.get(3)?,
                body: row.get(4)?,
                author: row.get(5)?,
                updated_at: row.get(6)?,
            })
        },
    )
    .optional()
}

pub fn upsert_help_article(conn: &Connection, article: &HelpArticle) -> Result<()> {
    conn.execute(
        "INSERT INTO help_articles (slug, category, title, summary, body, author, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(slug) DO UPDATE SET
           category = excluded.category,
           title = excluded.title,
           summary = excluded.summary,
           body = excluded.body,
           author = excluded.author,
           updated_at = excluded.updated_at",
        params![
            article.slug,
            article.category,
            article.title,
            article.summary,
            article.body,
            article.author,
            article.updated_at
        ],
    )?;
    Ok(())
}

pub fn delete_help_article(conn: &Connection, slug: &str) -> Result<usize> {
    conn.execute("DELETE FROM help_articles WHERE slug = ?1", params![slug])
}

#[allow(clippy::too_many_arguments)]
pub fn insert_report(
    conn: &Connection,
    id: &str,
    created_at: i64,
    kind: &str,
    reporter_name: &str,
    reporter_email: &str,
    target_ref: &str,
    details: &str,
    good_faith: bool,
) -> Result<()> {
    conn.execute(
        "INSERT INTO reports (id, created_at, kind, reporter_name, reporter_email, target_ref, details, good_faith, status)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'received')",
        params![
            id,
            created_at,
            kind,
            reporter_name,
            reporter_email,
            target_ref,
            details,
            if good_faith { 1 } else { 0 }
        ],
    )?;
    Ok(())
}

pub fn insert_contact(
    conn: &Connection,
    id: &str,
    created_at: i64,
    name: &str,
    email: &str,
    subject: &str,
    message: &str,
) -> Result<()> {
    conn.execute(
        "INSERT INTO contact_messages (id, created_at, name, email, subject, message, status)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'new')",
        params![id, created_at, name, email, subject, message],
    )?;
    Ok(())
}

pub fn list_blog_posts(conn: &Connection) -> Result<Vec<BlogPost>> {
    let mut stmt = conn.prepare(
        "SELECT slug, tag, title, excerpt, body, author, featured, published_at
         FROM blog_posts ORDER BY featured DESC, published_at DESC, title ASC",
    )?;
    let mut out = Vec::new();
    let rows = stmt.query_map([], |r| {
        let feat: i64 = r.get(6)?;
        Ok(BlogPost {
            slug: r.get(0)?,
            tag: r.get(1)?,
            title: r.get(2)?,
            excerpt: r.get(3)?,
            body: r.get(4)?,
            author: r.get(5)?,
            featured: feat != 0,
            published_at: r.get(7)?,
        })
    })?;
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn get_blog_post(conn: &Connection, slug: &str) -> Result<Option<BlogPost>> {
    conn.query_row(
        "SELECT slug, tag, title, excerpt, body, author, featured, published_at
         FROM blog_posts WHERE slug = ?1",
        params![slug],
        |r| {
            let feat: i64 = r.get(6)?;
            Ok(BlogPost {
                slug: r.get(0)?,
                tag: r.get(1)?,
                title: r.get(2)?,
                excerpt: r.get(3)?,
                body: r.get(4)?,
                author: r.get(5)?,
                featured: feat != 0,
                published_at: r.get(7)?,
            })
        },
    )
    .optional()
}

pub fn upsert_blog_post(conn: &Connection, post: &BlogPost) -> Result<()> {
    conn.execute(
        "INSERT INTO blog_posts (slug, tag, title, excerpt, body, author, featured, published_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(slug) DO UPDATE SET
           tag = excluded.tag,
           title = excluded.title,
           excerpt = excluded.excerpt,
           body = excluded.body,
           author = excluded.author,
           featured = excluded.featured,
           published_at = excluded.published_at",
        params![
            post.slug,
            post.tag,
            post.title,
            post.excerpt,
            post.body,
            post.author,
            if post.featured { 1 } else { 0 },
            post.published_at
        ],
    )?;
    Ok(())
}

pub fn delete_blog_post(conn: &Connection, slug: &str) -> Result<usize> {
    conn.execute("DELETE FROM blog_posts WHERE slug = ?1", params![slug])
}

pub fn list_reports(conn: &Connection) -> Result<Vec<ReportRow>> {
    let mut stmt = conn.prepare(
        "SELECT id, created_at, kind, reporter_name, reporter_email, target_ref, details, good_faith, status
         FROM reports ORDER BY created_at DESC LIMIT 200",
    )?;
    let mut out = Vec::new();
    let rows = stmt.query_map([], |r| {
        let gf: i64 = r.get(7)?;
        Ok(ReportRow {
            id: r.get(0)?,
            created_at: r.get(1)?,
            kind: r.get(2)?,
            reporter_name: r.get(3)?,
            reporter_email: r.get(4)?,
            target_ref: r.get(5)?,
            details: r.get(6)?,
            good_faith: gf != 0,
            status: r.get(8)?,
        })
    })?;
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn update_report_status(conn: &Connection, id: &str, status: &str) -> Result<usize> {
    conn.execute(
        "UPDATE reports SET status = ?1 WHERE id = ?2",
        params![status, id],
    )
}

pub fn list_contacts(conn: &Connection) -> Result<Vec<ContactRow>> {
    let mut stmt = conn.prepare(
        "SELECT id, created_at, name, email, subject, message, status
         FROM contact_messages ORDER BY created_at DESC LIMIT 200",
    )?;
    let mut out = Vec::new();
    let rows = stmt.query_map([], |r| {
        Ok(ContactRow {
            id: r.get(0)?,
            created_at: r.get(1)?,
            name: r.get(2)?,
            email: r.get(3)?,
            subject: r.get(4)?,
            message: r.get(5)?,
            status: r.get(6)?,
        })
    })?;
    for item in rows {
        out.push(item?);
    }
    Ok(out)
}

pub fn update_contact_status(conn: &Connection, id: &str, status: &str) -> Result<usize> {
    conn.execute(
        "UPDATE contact_messages SET status = ?1 WHERE id = ?2",
        params![status, id],
    )
}

pub fn get_all_settings(conn: &Connection) -> Result<std::collections::HashMap<String, String>> {
    let mut stmt = conn.prepare("SELECT key, value FROM site_settings")?;
    let mut map = std::collections::HashMap::new();
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    for item in rows {
        let (k, v) = item?;
        map.insert(k, v);
    }
    Ok(map)
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO site_settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

pub fn counts(conn: &Connection) -> Result<ReportSummary> {
    let total_reports: i64 = conn.query_row("SELECT COUNT(*) FROM reports", [], |r| r.get(0))?;
    let total_contacts: i64 =
        conn.query_row("SELECT COUNT(*) FROM contact_messages", [], |r| r.get(0))?;
    let total_articles: i64 =
        conn.query_row("SELECT COUNT(*) FROM help_articles", [], |r| r.get(0))?;
    let total_users: i64 = conn.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
    let total_blog_posts: i64 =
        conn.query_row("SELECT COUNT(*) FROM blog_posts", [], |r| r.get(0))?;
    Ok(ReportSummary {
        total_reports,
        total_contacts,
        total_articles,
        total_users,
        total_blog_posts,
    })
}

#[derive(Clone, Debug, Serialize)]
pub struct CrmNoteRow {
    pub id: String,
    pub target_type: String,
    pub target_id: String,
    pub author: String,
    pub note: String,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct EmailReplyRow {
    pub id: String,
    pub target_type: String,
    pub target_id: String,
    pub recipient_email: String,
    pub subject: String,
    pub body: String,
    pub sent_by: String,
    pub delivery_status: String,
    pub error_detail: Option<String>,
    pub created_at: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct CrmLeadRow {
    pub target_type: String,
    pub target_id: String,
    pub name: String,
    pub email: String,
    pub subject: String,
    pub status: String,
    pub created_at: i64,
    pub note_count: i64,
    pub reply_count: i64,
}

pub fn add_crm_note(
    conn: &Connection,
    target_type: &str,
    target_id: &str,
    author: &str,
    note: &str,
    now_unix: i64,
) -> Result<CrmNoteRow> {
    let id = format!("note-{}", random_hex(8));
    conn.execute(
        "INSERT INTO crm_notes (id, target_type, target_id, author, note, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, target_type, target_id, author, note, now_unix],
    )?;
    Ok(CrmNoteRow {
        id,
        target_type: target_type.to_string(),
        target_id: target_id.to_string(),
        author: author.to_string(),
        note: note.to_string(),
        created_at: now_unix,
    })
}

pub fn list_crm_notes(
    conn: &Connection,
    target_type: &str,
    target_id: &str,
) -> Result<Vec<CrmNoteRow>> {
    let mut stmt = conn.prepare(
        "SELECT id, target_type, target_id, author, note, created_at
         FROM crm_notes WHERE target_type = ?1 AND target_id = ?2
         ORDER BY created_at DESC",
    )?;
    let rows = stmt.query_map(params![target_type, target_id], |r| {
        Ok(CrmNoteRow {
            id: r.get(0)?,
            target_type: r.get(1)?,
            target_id: r.get(2)?,
            author: r.get(3)?,
            note: r.get(4)?,
            created_at: r.get(5)?,
        })
    })?;
    rows.collect()
}

pub fn log_email_reply(
    conn: &Connection,
    target_type: &str,
    target_id: &str,
    recipient_email: &str,
    subject: &str,
    body: &str,
    sent_by: &str,
    delivery_status: &str,
    error_detail: Option<&str>,
    now_unix: i64,
) -> Result<EmailReplyRow> {
    let id = format!("reply-{}", random_hex(8));
    conn.execute(
        "INSERT INTO email_replies
         (id, target_type, target_id, recipient_email, subject, body, sent_by, delivery_status, error_detail, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            id,
            target_type,
            target_id,
            recipient_email,
            subject,
            body,
            sent_by,
            delivery_status,
            error_detail,
            now_unix
        ],
    )?;
    Ok(EmailReplyRow {
        id,
        target_type: target_type.to_string(),
        target_id: target_id.to_string(),
        recipient_email: recipient_email.to_string(),
        subject: subject.to_string(),
        body: body.to_string(),
        sent_by: sent_by.to_string(),
        delivery_status: delivery_status.to_string(),
        error_detail: error_detail.map(str::to_string),
        created_at: now_unix,
    })
}

pub fn list_crm_leads(conn: &Connection) -> Result<Vec<CrmLeadRow>> {
    let mut stmt = conn.prepare(
        "SELECT 'contact', c.id, c.name, c.email, c.subject, c.status, c.created_at,
                (SELECT COUNT(*) FROM crm_notes n WHERE n.target_type = 'contact' AND n.target_id = c.id),
                (SELECT COUNT(*) FROM email_replies e WHERE e.target_type = 'contact' AND e.target_id = c.id)
         FROM contact_messages c
         UNION ALL
         SELECT 'report', r.id, r.reporter_name, r.reporter_email, r.kind || ': ' || r.target_ref, r.status, r.created_at,
                (SELECT COUNT(*) FROM crm_notes n WHERE n.target_type = 'report' AND n.target_id = r.id),
                (SELECT COUNT(*) FROM email_replies e WHERE e.target_type = 'report' AND e.target_id = r.id)
         FROM reports r
         UNION ALL
         SELECT 'user', u.username, u.display_name, u.username, 'Role: ' || u.role, u.role, u.created_at,
                (SELECT COUNT(*) FROM crm_notes n WHERE n.target_type = 'user' AND n.target_id = u.username),
                (SELECT COUNT(*) FROM email_replies e WHERE e.target_type = 'user' AND e.target_id = u.username)
         FROM users u
         ORDER BY 7 DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(CrmLeadRow {
            target_type: r.get(0)?,
            target_id: r.get(1)?,
            name: r.get(2)?,
            email: r.get(3)?,
            subject: r.get(4)?,
            status: r.get(5)?,
            created_at: r.get(6)?,
            note_count: r.get(7)?,
            reply_count: r.get(8)?,
        })
    })?;
    rows.collect()
}

#[derive(Clone, Debug, Serialize)]
pub struct ProjectRow {
    pub id: String,
    pub owner_username: String,
    pub title: String,
    pub notes: String,
    pub instrument: String,
    pub bpm: i64,
    pub sargam_root: i64,
    pub transpose: i64,
    pub updated_at: i64,
    pub created_at: i64,
}

pub fn list_user_projects(conn: &Connection, owner_username: &str) -> Result<Vec<ProjectRow>> {
    let mut stmt = conn.prepare(
        "SELECT id, owner_username, title, notes, instrument, bpm, sargam_root, transpose, updated_at, created_at
         FROM projects WHERE owner_username = ?1
         ORDER BY updated_at DESC",
    )?;
    let rows = stmt.query_map(params![owner_username], |r| {
        Ok(ProjectRow {
            id: r.get(0)?,
            owner_username: r.get(1)?,
            title: r.get(2)?,
            notes: r.get(3)?,
            instrument: r.get(4)?,
            bpm: r.get(5)?,
            sargam_root: r.get(6)?,
            transpose: r.get(7)?,
            updated_at: r.get(8)?,
            created_at: r.get(9)?,
        })
    })?;
    rows.collect()
}

pub fn upsert_user_project(
    conn: &Connection,
    owner_username: &str,
    id_opt: Option<&str>,
    title: &str,
    notes: &str,
    instrument: &str,
    bpm: i64,
    sargam_root: i64,
    transpose: i64,
    now_unix: i64,
) -> Result<ProjectRow> {
    let id = id_opt
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 64)
        .map(str::to_string)
        .unwrap_or_else(|| format!("proj-{}", random_hex(8)));
    // Prevent overwriting another user's project id
    let existing_owner: Option<String> = conn
        .query_row(
            "SELECT owner_username FROM projects WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )
        .optional()?;
    let final_id = match existing_owner {
        Some(ref o) if o != owner_username => format!("proj-{}", random_hex(8)),
        _ => id,
    };
    let created_at: i64 = conn
        .query_row(
            "SELECT created_at FROM projects WHERE id = ?1 AND owner_username = ?2",
            params![final_id, owner_username],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(now_unix);
    conn.execute(
        "INSERT INTO projects (id, owner_username, title, notes, instrument, bpm, sargam_root, transpose, updated_at, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT(id) DO UPDATE SET
           title = excluded.title,
           notes = excluded.notes,
           instrument = excluded.instrument,
           bpm = excluded.bpm,
           sargam_root = excluded.sargam_root,
           transpose = excluded.transpose,
           updated_at = excluded.updated_at",
        params![final_id, owner_username, title, notes, instrument, bpm, sargam_root, transpose, now_unix, created_at],
    )?;
    Ok(ProjectRow {
        id: final_id,
        owner_username: owner_username.to_string(),
        title: title.to_string(),
        notes: notes.to_string(),
        instrument: instrument.to_string(),
        bpm,
        sargam_root,
        transpose,
        updated_at: now_unix,
        created_at,
    })
}

pub fn delete_user_project(conn: &Connection, owner_username: &str, id: &str) -> Result<bool> {
    let n = conn.execute(
        "DELETE FROM projects WHERE id = ?1 AND owner_username = ?2",
        params![id, owner_username],
    )?;
    Ok(n > 0)
}

#[cfg(test)]
mod security_tests {
    use super::*;

    #[test]
    fn deleted_content_stays_deleted_after_restart() {
        let path = std::env::temp_dir().join(format!("swara-content-{}.db", random_hex(8)));
        let db_path = path.to_str().unwrap();
        {
            let (conn, _) = init_db(db_path, 1).unwrap();
            assert!(conn.execute("DELETE FROM blog_posts", []).unwrap() > 0);
            assert!(conn.execute("DELETE FROM help_articles", []).unwrap() > 0);
        }
        {
            let (conn, _) = init_db(db_path, 2).unwrap();
            let count: i64 = conn.query_row(
                "SELECT (SELECT COUNT(*) FROM blog_posts) + (SELECT COUNT(*) FROM help_articles)",
                [],
                |row| row.get(0),
            ).unwrap();
            assert_eq!(count, 0);
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn password_hash_and_legacy_compatibility() {
        let hashed = hash_password("test password");
        assert!(hashed.starts_with("$argon2id$"));
        assert!(verify_password("test password", &hashed));
        assert!(!verify_password("incorrect", &hashed));
        let salt = "example";
        let old = format!("sha256iter$2${salt}${}", stretch_sha256(salt, "test password", 2));
        assert!(verify_password("test password", &old));
    }

    #[test]
    fn revoked_sessions_cannot_return_and_tokens_are_hashed() {
        let (conn, _) = init_db(":memory:", 1).unwrap();
        create_member_user(&conn, "member", "Member", "test password", 1).unwrap();
        save_session(&conn, "raw-token", "member", "Member", "owner", 100, 1).unwrap();
        assert_eq!(load_session(&conn, "raw-token", 2).unwrap().unwrap().2, "member");
        let stored: String = conn.query_row("SELECT token FROM sessions", [], |r| r.get(0)).unwrap();
        assert_ne!(stored, "raw-token");
        let setup = reset_user_setup_token(&conn, "member").unwrap().unwrap();
        assert!(load_session(&conn, "raw-token", 2).unwrap().is_none());
        assert!(authenticate_user(&conn, "member", "test password").unwrap().is_none());
        assert!(consume_setup_token(&conn, &setup, "new password").unwrap().is_some());
        assert!(consume_setup_token(&conn, &setup, "new password").unwrap().is_none());
        save_session(&conn, "second-token", "member", "Member", "member", 100, 2).unwrap();
        delete_user(&conn, "member").unwrap();
        assert!(load_session(&conn, "second-token", 3).unwrap().is_none());
    }

    #[test]
    fn google_cannot_take_over_existing_password_accounts() {
        let (conn, _) = init_db(":memory:", 1).unwrap();
        create_member_user(&conn, "member@gmail.com", "Member", "test password", 1).unwrap();
        assert!(upsert_google_user(&conn, "subject", "member@gmail.com", "Google", true, 2).unwrap().is_none());
        assert!(upsert_google_user(&conn, "subject", "new@gmail.com", "Google", true, 2).unwrap().is_some());
        assert!(upsert_google_user(&conn, "other", "new@gmail.com", "Other", true, 2).unwrap().is_none());
        assert_eq!(upsert_google_user(&conn, "subject", "changed@gmail.com", "Google", true, 2).unwrap().unwrap().0, "new@gmail.com");
    }
}

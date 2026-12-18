use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub mod verify_code_modal;
pub mod verify_modal;
pub use verify_code_modal::VerifyCodeModal;
pub use verify_modal::VerifyModal;

/// Konfigurace pro jeden server (guild)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildConfig {
    pub guild_id: u64,
    pub allowed_domains: Vec<String>,
    pub role_rules: Vec<RoleRule>,
    pub resend_api_key: Option<String>,
    pub from_email: Option<String>,
    pub updated_at: DateTime<Utc>,
}

impl Default for GuildConfig {
    fn default() -> Self {
        Self {
            guild_id: 0,
            allowed_domains: Vec::new(),
            role_rules: Vec::new(),
            resend_api_key: None,
            from_email: None,
            updated_at: Utc::now(),
        }
    }
}

/// Pravidlo: regex na email → role IDs
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleRule {
    pub name: String,
    pub email_regex: String,
    pub role_ids: Vec<u64>,
    #[serde(default)]
    pub description: String,
}

/// Pending ověření - čeká na zadání kódu
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingVerification {
    pub user_id: u64,
    pub guild_id: u64,
    pub email: String,
    pub code: String,
    pub attempts: u8,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

/// Uložená data bota (JSON soubor)
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BotData {
    pub guilds: HashMap<u64, GuildConfig>,
    pub pending: Vec<PendingVerification>,
    pub verified_users: HashMap<u64, VerifiedUser>, // guild_id -> user_id -> VerifiedUser
}

/// Uživatel, který byl ověřen
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerifiedUser {
    pub user_id: u64,
    pub guild_id: u64,
    pub email: String,
    pub verified_at: DateTime<Utc>,
    pub roles_assigned: Vec<u64>,
}

/// Resend API response
#[derive(Debug, Deserialize)]
pub struct ResendResponse {
    pub id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ResendError {
    pub message: String,
    pub name: String,
}

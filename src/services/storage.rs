use crate::models::{BotData, GuildConfig, PendingVerification, VerifiedUser};
use anyhow::{Context, Result};
use std::path::Path;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

/// Cesta k datovému souboru
const DATA_FILE: &str = "data/bot_data.json";

#[derive(Debug)]
pub struct Storage {
    data: Arc<RwLock<BotData>>,
    file_path: String,
}

impl Storage {
    pub async fn new(file_path: Option<String>) -> Result<Self> {
        let path = file_path.unwrap_or_else(|| DATA_FILE.to_string());

        // Vytvoř adresář pokud neexistuje
        if let Some(parent) = Path::new(&path).parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .context("Failed to create data directory")?;
        }

        let data = if Path::new(&path).exists() {
            let content = tokio::fs::read_to_string(&path)
                .await
                .context("Failed to read data file")?;
            serde_json::from_str(&content).context("Failed to parse data file")?
        } else {
            info!("Data file not found, creating new");
            BotData::default()
        };

        let storage = Self {
            data: Arc::new(RwLock::new(data)),
            file_path: path,
        };

        // Spusť periodické ukládání
        storage.start_auto_save().await;

        Ok(storage)
    }

    async fn start_auto_save(&self) {
        let data = self.data.clone();
        let path = self.file_path.clone();

        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(30));
            loop {
                interval.tick().await;
                if let Err(e) = Self::save_to_file(&data, &path).await {
                    warn!("Auto-save failed: {}", e);
                } else {
                    debug!("Auto-save completed");
                }
            }
        });
    }

    async fn save_to_file(data: &Arc<RwLock<BotData>>, path: &str) -> Result<()> {
        let data = data.read().await;
        let json = serde_json::to_string_pretty(&*data).context("Failed to serialize data")?;
        tokio::fs::write(path, json)
            .await
            .context("Failed to write data file")?;
        Ok(())
    }

    /// Vynutí okamžité uložení
    pub async fn force_save(&self) -> Result<()> {
        Self::save_to_file(&self.data, &self.file_path).await
    }

    // === Guild Config ===

    pub async fn get_guild_config(&self, guild_id: u64) -> Option<GuildConfig> {
        self.data.read().await.guilds.get(&guild_id).cloned()
    }

    pub async fn set_guild_config(&self, config: GuildConfig) {
        let mut data = self.data.write().await;
        data.guilds.insert(config.guild_id, config);
    }

    pub async fn delete_guild_config(&self, guild_id: u64) {
        let mut data = self.data.write().await;
        data.guilds.remove(&guild_id);
    }

    pub async fn list_guild_configs(&self) -> Vec<GuildConfig> {
        self.data.read().await.guilds.values().cloned().collect()
    }

    // === Pending Verifications ===

    pub async fn add_pending(&self, pending: PendingVerification) {
        let mut data = self.data.write().await;
        data.pending.push(pending);
    }

    pub async fn get_pending(&self, user_id: u64, guild_id: u64) -> Option<PendingVerification> {
        let data = self.data.read().await;
        data.pending
            .iter()
            .find(|p| p.user_id == user_id && p.guild_id == guild_id)
            .cloned()
    }

    pub async fn remove_pending(&self, user_id: u64, guild_id: u64) {
        let mut data = self.data.write().await;
        data.pending
            .retain(|p| !(p.user_id == user_id && p.guild_id == guild_id));
    }

    pub async fn update_pending_attempts(&self, user_id: u64, guild_id: u64, attempts: u8) {
        let mut data = self.data.write().await;
        if let Some(p) = data
            .pending
            .iter_mut()
            .find(|p| p.user_id == user_id && p.guild_id == guild_id)
        {
            p.attempts = attempts;
        }
    }

    pub async fn cleanup_expired_pending(&self) {
        let mut data = self.data.write().await;
        let now = chrono::Utc::now();
        let before = data.pending.len();
        data.pending.retain(|p| p.expires_at > now);
        let after = data.pending.len();
        if before != after {
            debug!(
                "Cleaned up {} expired pending verifications",
                before - after
            );
        }
    }

    // === Verified Users ===

    pub async fn add_verified(&self, verified: VerifiedUser) {
        let mut data = self.data.write().await;
        let key = (verified.guild_id << 32) | verified.user_id;
        data.verified_users.insert(key, verified);
    }

    pub async fn get_verified(&self, user_id: u64, guild_id: u64) -> Option<VerifiedUser> {
        let data = self.data.read().await;
        let key = (guild_id << 32) | user_id;
        data.verified_users.get(&key).cloned()
    }

    pub async fn is_verified(&self, user_id: u64, guild_id: u64) -> bool {
        self.get_verified(user_id, guild_id).await.is_some()
    }

    pub async fn list_verified(&self, guild_id: u64) -> Vec<VerifiedUser> {
        let data = self.data.read().await;
        data.verified_users
            .values()
            .filter(|v| v.guild_id == guild_id)
            .cloned()
            .collect()
    }

    pub async fn pending_count(&self, guild_id: u64) -> usize {
        let data = self.data.read().await;
        data.pending
            .iter()
            .filter(|p| p.guild_id == guild_id)
            .count()
    }
}

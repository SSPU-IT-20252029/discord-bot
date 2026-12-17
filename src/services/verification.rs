use crate::models::{GuildConfig, PendingVerification, RoleRule, VerifiedUser};
use crate::services::{email::EmailService, storage::Storage};
use anyhow::{Context, Result};
use chrono::{Duration, Utc};
use rand::Rng;
use regex::Regex;
use serenity::all::{GuildId, Http, RoleId, UserId};
use std::sync::Arc;
use tracing::{error, info, warn};

const CODE_LENGTH: usize = 6;
const CODE_TTL_MINUTES: i64 = 15;
const MAX_ATTEMPTS: u8 = 3;

#[derive(Debug)]
pub struct VerificationService {
    storage: Arc<Storage>,
    http: Arc<Http>,
}

impl VerificationService {
    pub fn new(storage: Arc<Storage>, http: Arc<Http>) -> Self {
        Self { storage, http }
    }

    /// Generuje náhodný 6-místný kód
    fn generate_code() -> String {
        let mut rng = rand::thread_rng();
        (0..CODE_LENGTH)
            .map(|_| rng.gen_range(0..10).to_string())
            .collect()
    }

    /// Zkontroluje, zda je e-mailová doména povolená
    pub fn is_domain_allowed(&self, config: &GuildConfig, email: &str) -> bool {
        let domain = email.split('@').nth(1).unwrap_or("").to_lowercase();
        config
            .allowed_domains
            .iter()
            .any(|d| d.to_lowercase() == domain)
    }

    /// Najde pravidla pro daný e-mail
    pub fn find_matching_rules<'a>(
        &self,
        config: &'a GuildConfig,
        email: &str,
    ) -> Vec<&'a RoleRule> {
        config
            .role_rules
            .iter()
            .filter(|rule| {
                Regex::new(&rule.email_regex)
                    .map(|re| re.is_match(email))
                    .unwrap_or(false)
            })
            .collect()
    }

    /// Spustí proces ověření - pošle kód na e-mail
    pub async fn start_verification(
        &self,
        guild_id: u64,
        user_id: u64,
        email: String,
    ) -> Result<()> {
        let config = self
            .storage
            .get_guild_config(guild_id)
            .await
            .context("Guild not configured")?;

        // Kontrola domény
        if !self.is_domain_allowed(&config, &email) {
            anyhow::bail!("E-mailová doména není povolená pro tento server");
        }

        // Kontrola, zda už není ověřen
        if self.storage.is_verified(user_id, guild_id).await {
            anyhow::bail!("Uživatel je již ověřen");
        }

        // Kontrola existujícího pending
        if self.storage.get_pending(user_id, guild_id).await.is_some() {
            anyhow::bail!("Ověření již probíhá, zkontrolujte e-mail");
        }

        // Generuj kód
        let code = Self::generate_code();
        let now = Utc::now();
        let expires_at = now + Duration::minutes(CODE_TTL_MINUTES);

        let pending = PendingVerification {
            user_id,
            guild_id,
            email: email.clone(),
            code: code.clone(),
            attempts: 0,
            created_at: now,
            expires_at,
        };

        // Ulož pending
        self.storage.add_pending(pending).await;

        // Pošli e-mail
        if let (Some(api_key), Some(from_email)) = (&config.resend_api_key, &config.from_email) {
            let email_service = EmailService::new(api_key.clone(), from_email.clone());

            // Získej název guildy pro e-mail přes HTTP API
            let guild_name = GuildId::new(guild_id)
                .to_partial_guild(&self.http)
                .await
                .map(|g| g.name)
                .unwrap_or_else(|_| "Discord Server".to_string());

            if let Err(e) = email_service
                .send_verification_code(&email, &code, &guild_name)
                .await
            {
                // Pokud selže odeslání, smaž pending
                self.storage.remove_pending(user_id, guild_id).await;
                error!("Failed to send verification email: {}", e);
                anyhow::bail!("Nepodařilo se odeslat ověřovací e-mail: {}", e);
            }
        } else {
            self.storage.remove_pending(user_id, guild_id).await;
            anyhow::bail!(
                "Server není nakonfigurován pro odesílání e-mailů (chybí Resend API klíč)"
            );
        }

        info!(
            "Verification started for user {} in guild {} with email {}",
            user_id, guild_id, email
        );
        Ok(())
    }

    /// Ověří kód a přiřadí role
    pub async fn verify_code(
        &self,
        guild_id: u64,
        user_id: u64,
        input_code: &str,
    ) -> Result<Vec<u64>> {
        let mut pending = self
            .storage
            .get_pending(user_id, guild_id)
            .await
            .context("Žádné probíhající ověření")?;

        // Kontrola expirace
        if pending.expires_at < Utc::now() {
            self.storage.remove_pending(user_id, guild_id).await;
            anyhow::bail!("Kód vypršel, požádejte o nový");
        }

        // Kontrola pokusů
        if pending.attempts >= MAX_ATTEMPTS {
            self.storage.remove_pending(user_id, guild_id).await;
            anyhow::bail!("Příliš mnoho neúspěšných pokusů, požádejte o nový kód");
        }

        // Zvýš počet pokusů
        pending.attempts += 1;
        self.storage
            .update_pending_attempts(user_id, guild_id, pending.attempts)
            .await;

        // Kontrola kódu
        if pending.code != input_code {
            let remaining = MAX_ATTEMPTS - pending.attempts;
            if remaining > 0 {
                anyhow::bail!("Nesprávný kód. Zbývá {} pokus(y).", remaining);
            } else {
                self.storage.remove_pending(user_id, guild_id).await;
                anyhow::bail!("Nesprávný kód. Příliš mnoho pokusů, požádejte o nový kód.");
            }
        }

        // Kód je správný - najdi pravidla a přiřaď role
        let config = self
            .storage
            .get_guild_config(guild_id)
            .await
            .context("Guild config not found")?;

        let matching_rules = self.find_matching_rules(&config, &pending.email);
        let mut assigned_roles = Vec::new();

        for rule in &matching_rules {
            for role_id in &rule.role_ids {
                if let Err(e) = self.assign_role(guild_id, user_id, *role_id).await {
                    warn!("Failed to assign role {}: {}", role_id, e);
                } else {
                    assigned_roles.push(*role_id);
                    info!(
                        "Assigned role {} to user {} (rule: {})",
                        role_id, user_id, rule.name
                    );
                }
            }
        }

        // Ulož jako ověřeného
        let verified = VerifiedUser {
            user_id,
            guild_id,
            email: pending.email.clone(),
            verified_at: Utc::now(),
            roles_assigned: assigned_roles.clone(),
        };
        self.storage.add_verified(verified).await;

        // Smaž pending
        self.storage.remove_pending(user_id, guild_id).await;

        info!(
            "User {} verified successfully in guild {} with email {}",
            user_id, guild_id, pending.email
        );
        Ok(assigned_roles)
    }

    /// Přiřadí roli uživateli
    async fn assign_role(&self, guild_id: u64, user_id: u64, role_id: u64) -> Result<()> {
        let guild = GuildId::new(guild_id);
        let member = guild.member(&self.http, UserId::new(user_id)).await?;
        member.add_role(&self.http, RoleId::new(role_id)).await?;
        Ok(())
    }

    /// Vyčistí expirované pending ověření
    pub async fn cleanup_expired(&self) {
        self.storage.cleanup_expired_pending().await;
    }
}

use crate::models::{GuildConfig, RoleRule};
use crate::{Context, Error};
use poise::serenity_prelude as serenity;
use tracing::info;

/// Správa povolených domén
#[poise::command(
    slash_command,
    guild_only,
    subcommands("domain_add", "domain_remove", "domain_list"),
    required_permissions = "ADMINISTRATOR"
)]
pub async fn domain(_ctx: Context<'_>) -> Result<(), Error> {
    Ok(())
}

/// Přidej povolenou doménu
#[poise::command(slash_command, guild_only, required_permissions = "ADMINISTRATOR")]
pub async fn domain_add(
    ctx: Context<'_>,
    #[description = "Doména (např. sspu-opava.cz)"] domain: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().unwrap().get();
    let storage = ctx.data().storage.clone();

    let mut config = storage
        .get_guild_config(guild_id)
        .await
        .unwrap_or_else(|| GuildConfig {
            guild_id,
            ..Default::default()
        });

    let domain = domain.to_lowercase();
    if config.allowed_domains.iter().any(|d| d == &domain) {
        ctx.say(format!("❌ Doména `{}` je již povolená", domain))
            .await?;
        return Ok(());
    }

    config.allowed_domains.push(domain.clone());
    config.updated_at = chrono::Utc::now();
    storage.set_guild_config(config).await;

    ctx.say(format!("✅ Doména `{}` byla přidána", domain))
        .await?;
    info!("Added domain {} to guild {}", domain, guild_id);
    Ok(())
}

/// Odeber povolenou doménu
#[poise::command(slash_command, guild_only, required_permissions = "ADMINISTRATOR")]
pub async fn domain_remove(
    ctx: Context<'_>,
    #[description = "Doména k odebrání"] domain: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().unwrap().get();
    let storage = ctx.data().storage.clone();

    let mut config = match storage.get_guild_config(guild_id).await {
        Some(c) => c,
        None => {
            ctx.say("❌ Server není nakonfigurován").await?;
            return Ok(());
        }
    };

    let domain = domain.to_lowercase();
    if !config.allowed_domains.iter().any(|d| d == &domain) {
        ctx.say(format!("❌ Doména `{}` není v seznamu", domain))
            .await?;
        return Ok(());
    }

    config.allowed_domains.retain(|d| d != &domain);
    config.updated_at = chrono::Utc::now();
    storage.set_guild_config(config).await;

    ctx.say(format!("✅ Doména `{}` byla odebrána", domain))
        .await?;
    info!("Removed domain {} from guild {}", domain, guild_id);
    Ok(())
}

/// Seznam povolených domén
#[poise::command(slash_command, guild_only, required_permissions = "ADMINISTRATOR")]
pub async fn domain_list(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().unwrap().get();
    let storage = ctx.data().storage.clone();

    let config = match storage.get_guild_config(guild_id).await {
        Some(c) => c,
        None => {
            ctx.say("❌ Server není nakonfigurován").await?;
            return Ok(());
        }
    };

    if config.allowed_domains.is_empty() {
        ctx.say("📭 Žádné povolené domény").await?;
        return Ok(());
    }

    let list = config
        .allowed_domains
        .iter()
        .enumerate()
        .map(|(i, d)| format!("{}. `{}`", i + 1, d))
        .collect::<Vec<_>>()
        .join("\n");

    ctx.say(format!("📋 **Povolené domény:**\n{}", list))
        .await?;
    Ok(())
}

/// Správa pravidel pro role
#[poise::command(
    slash_command,
    guild_only,
    subcommands("rule_add", "rule_remove", "rule_list", "rule_import"),
    required_permissions = "ADMINISTRATOR"
)]
pub async fn rule(_ctx: Context<'_>) -> Result<(), Error> {
    Ok(())
}

/// Přidej pravidlo: regex → role
#[poise::command(slash_command, guild_only, required_permissions = "ADMINISTRATOR")]
pub async fn rule_add(
    ctx: Context<'_>,
    #[description = "Název pravidla (např. IT2)"] name: String,
    #[description = "Regex na e-mail (např. ^it25\\d{2}@)"] regex: String,
    #[description = "Role IDs oddělené čárkou (např. 123456789,987654321)"] role_ids: String,
    #[description = "Popis pravidla"] description: Option<String>,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().unwrap().get();
    let storage = ctx.data().storage.clone();

    // Validace regexu
    if regex::Regex::new(&regex).is_err() {
        ctx.say("❌ Neplatný regex").await?;
        return Ok(());
    }

    // Parse role IDs
    let role_ids: Result<Vec<u64>, _> = role_ids
        .split(',')
        .map(|s| s.trim().parse::<u64>())
        .collect();

    let role_ids = match role_ids {
        Ok(ids) if !ids.is_empty() => ids,
        _ => {
            ctx.say("❌ Neplatné role IDs (očekávána čísla oddělená čárkou)")
                .await?;
            return Ok(());
        }
    };

    // Ověř, že role existují
    let http = ctx.serenity_context().http.clone();
    let guild = serenity::GuildId::new(guild_id);
    for role_id in &role_ids {
        if guild
            .role(&http, serenity::RoleId::new(*role_id))
            .await
            .is_err()
        {
            ctx.say(format!("❌ Role `<@&{}>` neexistuje", role_id))
                .await?;
            return Ok(());
        }
    }

    let mut config = storage
        .get_guild_config(guild_id)
        .await
        .unwrap_or_else(|| GuildConfig {
            guild_id,
            ..Default::default()
        });

    // Kontrola duplicity názvu
    if config.role_rules.iter().any(|r| r.name == name) {
        ctx.say(format!("❌ Pravidlo s názvem `{}` již existuje", name))
            .await?;
        return Ok(());
    }

    let rule = RoleRule {
        name: name.clone(),
        email_regex: regex.clone(),
        role_ids,
        description: description.unwrap_or_default(),
    };

    config.role_rules.push(rule);
    config.updated_at = chrono::Utc::now();
    storage.set_guild_config(config).await;

    ctx.say(format!("✅ Pravidlo `{}` přidáno", name)).await?;
    info!("Added rule {} to guild {}", name, guild_id);
    Ok(())
}

/// Odeber pravidlo
#[poise::command(slash_command, guild_only, required_permissions = "ADMINISTRATOR")]
pub async fn rule_remove(
    ctx: Context<'_>,
    #[description = "Název pravidla k odebrání"] name: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().unwrap().get();
    let storage = ctx.data().storage.clone();

    let mut config = match storage.get_guild_config(guild_id).await {
        Some(c) => c,
        None => {
            ctx.say("❌ Server není nakonfigurován").await?;
            return Ok(());
        }
    };

    let len_before = config.role_rules.len();
    config.role_rules.retain(|r| r.name != name);

    if config.role_rules.len() == len_before {
        ctx.say(format!("❌ Pravidlo `{}` nenalezeno", name))
            .await?;
        return Ok(());
    }

    config.updated_at = chrono::Utc::now();
    storage.set_guild_config(config).await;

    ctx.say(format!("✅ Pravidlo `{}` odebráno", name)).await?;
    info!("Removed rule {} from guild {}", name, guild_id);
    Ok(())
}

/// Seznam pravidel
#[poise::command(slash_command, guild_only, required_permissions = "ADMINISTRATOR")]
pub async fn rule_list(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().unwrap().get();
    let storage = ctx.data().storage.clone();

    let config = match storage.get_guild_config(guild_id).await {
        Some(c) => c,
        None => {
            ctx.say("❌ Server není nakonfigurován").await?;
            return Ok(());
        }
    };

    if config.role_rules.is_empty() {
        ctx.say("📭 Žádná pravidla").await?;
        return Ok(());
    }

    let mut msg = String::from("📋 **Pravidla pro role:**\n\n");
    for rule in &config.role_rules {
        let roles = rule
            .role_ids
            .iter()
            .map(|id| format!("<@&{}>", id))
            .collect::<Vec<_>>()
            .join(", ");
        msg.push_str(&format!(
            "**{}**\nRegex: `{}`\nRole: {}\n{}\n\n",
            rule.name,
            rule.email_regex,
            roles,
            if rule.description.is_empty() {
                String::new()
            } else {
                format!("Popis: {}\n", rule.description)
            }
        ));
    }

    ctx.say(msg).await?;
    Ok(())
}

/// Import pravidel z CSV souboru
/// Formát: name,regex,role_ids,description
#[poise::command(slash_command, guild_only, required_permissions = "ADMINISTRATOR")]
pub async fn rule_import(
    ctx: Context<'_>,
    #[description = "CSV soubor s pravidly"] file: serenity::Attachment,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().unwrap().get();
    let storage = ctx.data().storage.clone();

    // Stáhni soubor
    let content = reqwest::get(&file.url).await?.text().await?;

    let mut rdr = csv::Reader::from_reader(content.as_bytes());
    let mut added = 0;
    let mut errors = Vec::new();

    let mut config = storage
        .get_guild_config(guild_id)
        .await
        .unwrap_or_else(|| GuildConfig {
            guild_id,
            ..Default::default()
        });

    for (i, result) in rdr.deserialize().enumerate() {
        let record: CsvRule = match result {
            Ok(r) => r,
            Err(e) => {
                errors.push(format!("Řádek {}: {}", i + 1, e));
                continue;
            }
        };

        // Validace
        if regex::Regex::new(&record.regex).is_err() {
            errors.push(format!("Řádek {}: neplatný regex", i + 1));
            continue;
        }

        let role_ids: Result<Vec<u64>, _> = record
            .role_ids
            .split(',')
            .map(|s| s.trim().parse::<u64>())
            .collect();

        let role_ids = match role_ids {
            Ok(ids) if !ids.is_empty() => ids,
            _ => {
                errors.push(format!("Řádek {}: neplatná role IDs", i + 1));
                continue;
            }
        };

        // Ověř role
        let http = ctx.serenity_context().http.clone();
        let guild = serenity::GuildId::new(guild_id);
        let mut valid = true;
        for role_id in &role_ids {
            if guild
                .role(&http, serenity::RoleId::new(*role_id))
                .await
                .is_err()
            {
                errors.push(format!(
                    "Řádek {}: role `<@&{}>` neexistuje",
                    i + 1,
                    role_id
                ));
                valid = false;
                break;
            }
        }
        if !valid {
            continue;
        }

        // Kontrola duplicity
        if config.role_rules.iter().any(|r| r.name == record.name) {
            errors.push(format!(
                "Řádek {}: pravidlo `{}` již existuje",
                i + 1,
                record.name
            ));
            continue;
        }

        config.role_rules.push(RoleRule {
            name: record.name,
            email_regex: record.regex,
            role_ids,
            description: record.description.unwrap_or_default(),
        });
        added += 1;
    }

    config.updated_at = chrono::Utc::now();
    storage.set_guild_config(config).await;

    let mut msg = format!("✅ Importováno {} pravidel", added);
    if !errors.is_empty() {
        msg.push_str(&format!("\n⚠️ Chyby:\n{}", errors.join("\n")));
    }
    ctx.say(msg).await?;
    Ok(())
}

#[derive(serde::Deserialize)]
struct CsvRule {
    name: String,
    regex: String,
    role_ids: String,
    #[serde(default)]
    description: Option<String>,
}

/// Nastavení Resend API
#[poise::command(
    slash_command,
    guild_only,
    subcommands("resend_set", "resend_show"),
    required_permissions = "ADMINISTRATOR"
)]
pub async fn resend(_ctx: Context<'_>) -> Result<(), Error> {
    Ok(())
}

/// Nastav Resend API klíč a odesílatelský e-mail
#[poise::command(slash_command, guild_only, required_permissions = "ADMINISTRATOR")]
pub async fn resend_set(
    ctx: Context<'_>,
    #[description = "Resend API klíč"] api_key: String,
    #[description = "Odesílatelský e-mail (např. verify@tvoje-domena.cz)"] from_email: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().unwrap().get();
    let storage = ctx.data().storage.clone();

    let mut config = storage
        .get_guild_config(guild_id)
        .await
        .unwrap_or_else(|| GuildConfig {
            guild_id,
            ..Default::default()
        });

    config.resend_api_key = Some(api_key);
    config.from_email = Some(from_email);
    config.updated_at = chrono::Utc::now();
    storage.set_guild_config(config).await;

    // Smaž API klíč z odpovědi pro bezpečnost
    ctx.say("✅ Resend nastavení uloženo").await?;
    info!("Resend config updated for guild {}", guild_id);
    Ok(())
}

/// Zobraz Resend nastavení (API klíč je skrytý)
#[poise::command(slash_command, guild_only, required_permissions = "ADMINISTRATOR")]
pub async fn resend_show(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().unwrap().get();
    let storage = ctx.data().storage.clone();

    let config = match storage.get_guild_config(guild_id).await {
        Some(c) => c,
        None => {
            ctx.say("❌ Server není nakonfigurován").await?;
            return Ok(());
        }
    };

    let api_key_status = if config.resend_api_key.is_some() {
        "✅ Nastaven"
    } else {
        "❌ Nenastaven"
    };

    ctx.say(format!(
        "**Resend nastavení:**\nAPI klíč: {}\nOdesílatelský e-mail: {}",
        api_key_status,
        config
            .from_email
            .unwrap_or_else(|| "Nenastaven".to_string())
    ))
    .await?;
    Ok(())
}

/// Zobraz kompletní konfiguraci serveru
#[poise::command(slash_command, guild_only, required_permissions = "ADMINISTRATOR")]
pub async fn config_show(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().unwrap().get();
    let storage = ctx.data().storage.clone();

    let config = match storage.get_guild_config(guild_id).await {
        Some(c) => c,
        None => {
            ctx.say("❌ Server není nakonfigurován").await?;
            return Ok(());
        }
    };

    let domains = if config.allowed_domains.is_empty() {
        "Žádné".to_string()
    } else {
        config.allowed_domains.join(", ")
    };

    let rules_count = config.role_rules.len();
    let api_key_status = if config.resend_api_key.is_some() {
        "✅"
    } else {
        "❌"
    };

    ctx.say(format!(
        "**Konfigurace serveru:**\n\
        Domény: {}\n\
        Pravidel: {}\n\
        Resend API: {}\n\
        Odesílatel: {}\n\
        Aktualizováno: {}",
        domains,
        rules_count,
        api_key_status,
        config
            .from_email
            .unwrap_or_else(|| "Nenastaven".to_string()),
        config.updated_at.format("%Y-%m-%d %H:%M UTC")
    ))
    .await?;
    Ok(())
}

/// Statistiky ověření
#[poise::command(slash_command, guild_only, required_permissions = "ADMINISTRATOR")]
pub async fn stats(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().unwrap().get();
    let storage = ctx.data().storage.clone();

    let verified = storage.list_verified(guild_id).await;
    let pending_count = storage.pending_count(guild_id).await;

    // Role statistiky
    let mut role_counts: std::collections::HashMap<u64, usize> = std::collections::HashMap::new();
    for v in &verified {
        for role_id in &v.roles_assigned {
            *role_counts.entry(*role_id).or_insert(0) += 1;
        }
    }

    let mut msg = format!(
        "**Statistiky ověření:**\n\
        ✅ Ověřeno uživatelů: {}\n\
        ⏳ Probíhajících ověření: {}\n",
        verified.len(),
        pending_count
    );

    if !role_counts.is_empty() {
        msg.push_str("\n**Role:**\n");
        for (role_id, count) in role_counts {
            msg.push_str(&format!("- <@&{}>: {}\n", role_id, count));
        }
    }

    ctx.say(msg).await?;
    Ok(())
}

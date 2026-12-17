use crate::models::VerifyModal;
use crate::{Context, Error};
use poise::Modal;

/// Ověř svůj e-mail a získej role
#[poise::command(slash_command, guild_only)]
pub async fn verify(ctx: Context<'_>) -> Result<(), Error> {
    // Pro slash command je ctx již ApplicationContext
    let app_ctx = match ctx {
        Context::Application(app_ctx) => app_ctx,
        _ => return Err("Tento příkaz funguje pouze jako slash command".into()),
    };
    let data = VerifyModal::execute(app_ctx).await?;

    if let Some(modal_data) = data {
        let email = modal_data.email.trim().to_lowercase();

        // Základní validace e-mailu
        if !email.contains('@') || !email.contains('.') {
            ctx.say("❌ Neplatný formát e-mailu").await?;
            return Ok(());
        }

        let guild_id = ctx.guild_id().unwrap().get();
        let user_id = ctx.author().id.get();

        let verification_service = ctx.data().verification_service.clone();

        // Defer odpověď, protože odesílání e-mailu může chvíli trvat
        ctx.defer_ephemeral().await?;

        match verification_service
            .start_verification(guild_id, user_id, email.clone())
            .await
        {
            Ok(()) => {
                ctx.say(format!(
                    "✅ Ověřovací kód byl odeslán na **{}**. Zadej ho příkazem `/verify_code kód:123456`",
                    email
                ))
                .await?;
            }
            Err(e) => {
                ctx.say(format!("❌ {}", e)).await?;
            }
        }
    }

    Ok(())
}

/// Zadej ověřovací kód z e-mailu
#[poise::command(slash_command, guild_only)]
pub async fn verify_code(
    ctx: Context<'_>,
    #[description = "6-místný kód z e-mailu"] code: String,
) -> Result<(), Error> {
    let guild_id = ctx.guild_id().unwrap().get();
    let user_id = ctx.author().id.get();

    let verification_service = ctx.data().verification_service.clone();

    ctx.defer_ephemeral().await?;

    match verification_service
        .verify_code(guild_id, user_id, &code)
        .await
    {
        Ok(assigned_roles) => {
            if assigned_roles.is_empty() {
                ctx.say(
                    "✅ E-mail ověřen, ale nebyly přiřazeny žádné role (žádné pravidlo nepasovalo)",
                )
                .await?;
            } else {
                let role_mentions: Vec<String> = assigned_roles
                    .iter()
                    .map(|id| format!("<@&{}>", id))
                    .collect();
                ctx.say(format!(
                    "✅ E-mail úspěšně ověřen! Byly ti přiřazeny role: {}",
                    role_mentions.join(", ")
                ))
                .await?;
            }
        }
        Err(e) => {
            ctx.say(format!("❌ {}", e)).await?;
        }
    }

    Ok(())
}

/// Zruš probíhající ověření
#[poise::command(slash_command, guild_only)]
pub async fn verify_cancel(ctx: Context<'_>) -> Result<(), Error> {
    let guild_id = ctx.guild_id().unwrap().get();
    let user_id = ctx.author().id.get();

    let storage = ctx.data().storage.clone();
    storage.remove_pending(user_id, guild_id).await;

    ctx.say("✅ Ověření zrušeno").await?;
    Ok(())
}

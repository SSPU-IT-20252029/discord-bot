use crate::models::{VerifyCodeModal, VerifyModal};
use crate::{Context, Data, Error};
use poise::Modal;
use poise::serenity_prelude as serenity;

/// Ověř svůj e-mail a získej role (slash command - otevře modal)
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
                    "✅ Ověřovací kód byl odeslán na **{}**. Po doručení ho zadej tlačítkem **Zadej kód**.",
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

/// Pošli embed s tlačítkem pro ověření (admin command)
#[poise::command(slash_command, guild_only, required_permissions = "ADMINISTRATOR")]
pub async fn verify_embed(
    ctx: Context<'_>,
    #[description = "Kam poslat embed (výchozí: aktuální kanál)"] channel: Option<
        serenity::GuildChannel,
    >,
) -> Result<(), Error> {
    let embed = serenity::CreateEmbed::default()
        .title("📧 Ověření e-mailu")
        .description(
            "Klikni na tlačítko níže pro ověření svého školního e-mailu.\n\
            Po zadání e-mailu ti přijde 6-místný kód. Zadej ho tlačítkem **Zadej kód**.",
        )
        .color(serenity::Color::BLUE)
        .footer(serenity::CreateEmbedFooter::new("Ověřovací bot"));

    let verify_button = serenity::CreateButton::new("verify_open_modal")
        .label("Ověřit e-mail")
        .style(serenity::ButtonStyle::Primary)
        .emoji('📧');

    let code_button = serenity::CreateButton::new("verify_enter_code")
        .label("Zadej kód")
        .style(serenity::ButtonStyle::Secondary)
        .emoji('🔢');

    let components = serenity::CreateActionRow::Buttons(vec![verify_button, code_button]);

    if let Some(channel) = channel {
        channel
            .id
            .send_message(
                &ctx.serenity_context().http,
                serenity::CreateMessage::new()
                    .embed(embed.clone())
                    .components(vec![components.clone()]),
            )
            .await?;
        ctx.say("✅ Embed byl odeslán do daného kanálu").await?;
    } else {
        ctx.send(
            poise::CreateReply::default()
                .embed(embed)
                .components(vec![components]),
        )
        .await?;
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

/// Handler pro tlačítko "Ověřit e-mail" na embedu
pub async fn handle_verify_button(
    ctx: &serenity::Context,
    mci: &serenity::ComponentInteraction,
    data: &Data,
) -> Result<(), Error> {
    // Otevři modal pro zadání e-mailu
    let modal_data =
        poise::execute_modal_on_component_interaction::<VerifyModal>(ctx, mci.clone(), None, None)
            .await?;

    if let Some(modal_data) = modal_data {
        let email = modal_data.email.trim().to_lowercase();

        // Základní validace e-mailu
        if !email.contains('@') || !email.contains('.') {
            mci.create_followup(
                ctx,
                serenity::CreateInteractionResponseFollowup::new()
                    .content("❌ Neplatný formát e-mailu")
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }

        let guild_id = mci.guild_id.unwrap().get();
        let user_id = mci.user.id.get();

        let verification_service = data.verification_service.clone();

        match verification_service
            .start_verification(guild_id, user_id, email.clone())
            .await
        {
            Ok(()) => {
                mci.create_followup(
                    ctx,
                    serenity::CreateInteractionResponseFollowup::new()
                        .content(format!(
                        "✅ Ověřovací kód byl odeslán na **{}**. Po doručení ho zadej tlačítkem **Zadej kód**.",
                        email
                        ))
                        .ephemeral(true),
                )
                .await?;
            }
            Err(e) => {
                mci.create_followup(
                    ctx,
                    serenity::CreateInteractionResponseFollowup::new()
                        .content(format!("❌ {}", e))
                        .ephemeral(true),
                )
                .await?;
            }
        }
    }

    Ok(())
}

/// Handler pro tlačítko "Zadej kód" na embedu
pub async fn handle_verify_code_button(
    ctx: &serenity::Context,
    mci: &serenity::ComponentInteraction,
    data: &Data,
) -> Result<(), Error> {
    let modal_data = poise::execute_modal_on_component_interaction::<VerifyCodeModal>(
        ctx,
        mci.clone(),
        None,
        None,
    )
    .await?;

    if let Some(modal_data) = modal_data {
        let code = modal_data.code.trim();
        if code.len() != 6 || !code.chars().all(|character| character.is_ascii_digit()) {
            mci.create_followup(
                ctx,
                serenity::CreateInteractionResponseFollowup::new()
                    .content("❌ Zadej platný 6-místný číselný kód.")
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        }

        let Some(guild_id) = mci.guild_id else {
            mci.create_followup(
                ctx,
                serenity::CreateInteractionResponseFollowup::new()
                    .content("❌ Tento ověřovací formulář lze použít pouze na serveru.")
                    .ephemeral(true),
            )
            .await?;
            return Ok(());
        };

        match data
            .verification_service
            .verify_code(guild_id.get(), mci.user.id.get(), code)
            .await
        {
            Ok(assigned_roles) if assigned_roles.is_empty() => {
                mci.create_followup(
                    ctx,
                    serenity::CreateInteractionResponseFollowup::new()
                        .content(
                        "✅ E-mail ověřen, ale nebyly přiřazeny žádné role (žádné pravidlo nepasovalo).",
                        )
                        .ephemeral(true),
                )
                .await?;
            }
            Ok(assigned_roles) => {
                let role_mentions: Vec<String> = assigned_roles
                    .iter()
                    .map(|id| format!("<@&{}>", id))
                    .collect();
                mci.create_followup(
                    ctx,
                    serenity::CreateInteractionResponseFollowup::new()
                        .content(format!(
                            "✅ E-mail úspěšně ověřen! Byly ti přiřazeny role: {}",
                            role_mentions.join(", ")
                        ))
                        .ephemeral(true),
                )
                .await?;
            }
            Err(error) => {
                mci.create_followup(
                    ctx,
                    serenity::CreateInteractionResponseFollowup::new()
                        .content(format!("❌ {}", error))
                        .ephemeral(true),
                )
                .await?;
            }
        }
    }

    Ok(())
}

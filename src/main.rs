use crate::commands::all_commands;
use crate::services::{storage::Storage, verification::VerificationService};
use anyhow::Result;
use poise::serenity_prelude as serenity;
use std::env;
use std::sync::Arc;
use tracing::{error, info};

mod commands;
mod models;
mod services;

type Error = Box<dyn std::error::Error + Send + Sync>;
type Context<'a> = poise::Context<'a, Data, Error>;

/// Uživatelská data dostupná ve všech příkazech
#[derive(Debug)]
pub struct Data {
    pub storage: Arc<Storage>,
    pub verification_service: Arc<VerificationService>,
}

#[tokio::main]
async fn main() -> Result<()> {
    // Načti .env pokud existuje
    dotenvy::dotenv().ok();

    // Inicializuj tracing
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    // Načti token
    let token = env::var("DISCORD_TOKEN").expect("DISCORD_TOKEN env var not set");

    // Inicializuj storage
    let storage = Arc::new(Storage::new(None).await?);

    // Vytvoř HTTP klienta pro Discord
    let http = Arc::new(serenity::Http::new(&token));

    // Inicializuj verification service
    let verification_service = Arc::new(VerificationService::new(storage.clone(), http.clone()));

    // Uživatelská data
    let data = Data {
        storage: storage.clone(),
        verification_service: verification_service.clone(),
    };

    let framework = poise::Framework::builder()
        .options(poise::FrameworkOptions {
            commands: all_commands(),
            prefix_options: poise::PrefixFrameworkOptions {
                prefix: Some("~".into()),
                ..Default::default()
            },
            on_error: |err| Box::pin(on_error(err)),
            pre_command: |ctx| {
                Box::pin(async move {
                    info!(
                        "Executing command: {} by {}",
                        ctx.command().qualified_name,
                        ctx.author().name
                    );
                })
            },
            post_command: |ctx| {
                Box::pin(async move {
                    if let Err(e) = ctx.data().storage.force_save().await {
                        error!("Failed to save data: {}", e);
                    }
                })
            },
            event_handler: |ctx, event| {
                Box::pin(async move {
                    if let serenity::FullEvent::InteractionCreate {
                        interaction: serenity::Interaction::Component(mci),
                    } = event
                        && (mci.data.custom_id == "verify_open_modal"
                            || mci.data.custom_id == "verify_enter_code")
                    {
                        let data = ctx.user_data().await;
                        let custom_id = mci.data.custom_id.clone();
                        let result = match custom_id.as_str() {
                            "verify_open_modal" => {
                                crate::commands::verify::handle_verify_button(
                                    ctx.serenity_context,
                                    mci,
                                    data,
                                )
                                .await
                            }
                            "verify_enter_code" => {
                                crate::commands::verify::handle_verify_code_button(
                                    ctx.serenity_context,
                                    mci,
                                    data,
                                )
                                .await
                            }
                            _ => unreachable!(),
                        };
                        if let Err(e) = result {
                            error!("Failed to handle verification button: {}", e);
                        }
                    }
                    Ok(())
                })
            },
            ..Default::default()
        })
        .setup(|ctx, _ready, framework| {
            Box::pin(async move {
                poise::builtins::register_globally(ctx, &framework.options().commands).await?;
                Ok(data)
            })
        })
        .build();

    // Vytvoř klienta
    let mut client = serenity::ClientBuilder::new(
        token,
        serenity::GatewayIntents::non_privileged() | serenity::GatewayIntents::GUILD_MEMBERS,
    )
    .framework(framework)
    .await?;

    info!("Bot starting...");
    client.start().await?;

    Ok(())
}

async fn on_error(err: poise::FrameworkError<'_, Data, Error>) {
    error!("Command error: {:?}", err);
    match err {
        poise::FrameworkError::Setup { error, .. } => panic!("Failed to start bot: {:?}", error),
        poise::FrameworkError::Command { error, ctx, .. } => {
            if let Err(e) = ctx.say(format!("❌ Chyba: {}", error)).await {
                error!("Failed to send error message: {}", e);
            }
        }
        poise::FrameworkError::ArgumentParse { error, ctx, .. } => {
            if let Err(e) = ctx.say(format!("❌ Neplatné argumenty: {}", error)).await {
                error!("Failed to send error message: {}", e);
            }
        }
        _ => {}
    }
}

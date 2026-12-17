pub mod admin;
pub mod verify;

use crate::{Context, Error};

/// Zobrazí nápovědu
#[poise::command(slash_command, prefix_command)]
pub async fn help(
    ctx: Context<'_>,
    #[description = "Konkrétní příkaz"] command: Option<String>,
) -> Result<(), Error> {
    if let Some(cmd_name) = command {
        // Show help for specific command
        if let Some(cmd) = ctx
            .framework()
            .options()
            .commands
            .iter()
            .find(|c| c.name == cmd_name)
        {
            let help_text = cmd.help_text.as_deref().unwrap_or("Žádný popis");
            ctx.say(format!("**/{}**\n{}", cmd.name, help_text)).await?;
        } else {
            ctx.say(format!("❌ Příkaz `{}` nenalezen", cmd_name))
                .await?;
        }
    } else {
        // Show all commands
        let mut msg = String::from("**Dostupné příkazy:**\n\n");
        for cmd in &ctx.framework().options().commands {
            if !cmd.hide_in_help {
                let desc = cmd.description.as_deref().unwrap_or("Žádný popis");
                msg.push_str(&format!("`/{}` - {}\n", cmd.name, desc));
            }
        }
        msg.push_str("\nPoužij `/help <příkaz>` pro detailní nápovědu.");
        ctx.say(msg).await?;
    }
    Ok(())
}

/// Ping - test připojení
#[poise::command(slash_command, prefix_command)]
pub async fn ping(ctx: Context<'_>) -> Result<(), Error> {
    ctx.say("🏓 Pong!").await?;
    Ok(())
}

pub fn all_commands() -> Vec<poise::Command<crate::Data, Error>> {
    vec![
        help(),
        ping(),
        verify::verify(),
        verify::verify_code(),
        verify::verify_cancel(),
        verify::verify_embed(),
        admin::domain(),
        admin::domain_add(),
        admin::domain_remove(),
        admin::domain_list(),
        admin::rule(),
        admin::rule_add(),
        admin::rule_remove(),
        admin::rule_list(),
        admin::rule_import(),
        admin::resend(),
        admin::resend_set(),
        admin::resend_show(),
        admin::config_show(),
        admin::stats(),
    ]
}

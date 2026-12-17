use crate::models::{ResendError, ResendResponse};
use anyhow::{Context, Result};
use reqwest::Client;
use serde::Serialize;
use tracing::{debug, error, info};

const RESEND_API_URL: &str = "https://api.resend.com/emails";

#[derive(Serialize)]
struct ResendRequest {
    from: String,
    to: Vec<String>,
    subject: String,
    html: String,
    text: String,
}

pub struct EmailService {
    client: Client,
    api_key: String,
    from_email: String,
}

impl EmailService {
    pub fn new(api_key: String, from_email: String) -> Self {
        Self {
            client: Client::new(),
            api_key,
            from_email,
        }
    }

    /// Pošle ověřovací kód na e-mail
    pub async fn send_verification_code(
        &self,
        to_email: &str,
        code: &str,
        guild_name: &str,
    ) -> Result<()> {
        let subject = format!("Ověřovací kód pro {guild_name}");
        let html = format!(
            r#"
<!DOCTYPE html>
<html>
<head>
    <meta charset="utf-8">
    <style>
        body {{ font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; line-height: 1.6; color: #333; max-width: 600px; margin: 0 auto; padding: 20px; }}
        .container {{ background: #f9f9f9; border-radius: 8px; padding: 30px; }}
        .code {{ background: #fff; border: 2px dashed #0066cc; border-radius: 6px; padding: 20px; text-align: center; font-size: 32px; font-weight: bold; letter-spacing: 4px; color: #0066cc; margin: 20px 0; }}
        .footer {{ font-size: 12px; color: #888; margin-top: 30px; text-align: center; }}
    </style>
</head>
<body>
    <div class="container">
        <h2>Ověření e-mailu pro {guild_name}</h2>
        <p>Dobrý den,</p>
        <p>pro ověření vašeho e-mailu na serveru <strong>{guild_name}</strong> zadejte do Discordu následující kód:</p>
        <div class="code">{code}</div>
        <p>Kód je platný <strong>15 minut</strong> a máte <strong>3 pokusy</strong> k zadání.</p>
        <p>Pokud jste si ověření nevyžádali, tento e-mail ignorujte.</p>
        <div class="footer">
            Tento e-mail byl odeslán automaticky, neodpovídejte na něj.
        </div>
    </div>
</body>
</html>
"#
        );

        let text = format!(
            "Ověřovací kód pro {guild_name}\n\nVáš kód: {code}\n\nKód je platný 15 minut a máte 3 pokusy k zadání.\nPokud jste si ověření nevyžádali, tento e-mail ignorujte."
        );

        self.send_email(to_email, &subject, &html, &text).await
    }

    async fn send_email(&self, to: &str, subject: &str, html: &str, text: &str) -> Result<()> {
        let request = ResendRequest {
            from: self.from_email.clone(),
            to: vec![to.to_string()],
            subject: subject.to_string(),
            html: html.to_string(),
            text: text.to_string(),
        };

        debug!("Sending email to {} via Resend", to);

        let response = self
            .client
            .post(RESEND_API_URL)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await
            .context("Failed to send request to Resend")?;

        let status = response.status();
        let response_text = response.text().await.context("Failed to read response")?;

        if status.is_success() {
            let resend_resp: ResendResponse =
                serde_json::from_str(&response_text).context("Failed to parse Resend response")?;
            if let Some(id) = resend_resp.id {
                info!("Email sent successfully, Resend ID: {}", id);
                Ok(())
            } else {
                error!("Resend returned success but no ID: {}", response_text);
                anyhow::bail!("Resend returned success but no ID");
            }
        } else {
            let error: ResendError = serde_json::from_str(&response_text).unwrap_or(ResendError {
                message: response_text.clone(),
                name: "Unknown".to_string(),
            });
            error!(
                "Resend error ({}) [{}]: {}",
                status, error.name, error.message
            );
            anyhow::bail!("Resend API error [{}]: {}", error.name, error.message);
        }
    }
}

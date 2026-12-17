# Discord Verify Bot

Verification bot for school Discord servers. Users enter their school email, the bot sends a verification code via Resend, and upon code entry assigns roles based on regex rules.

## Features

- **Email input modal** — native Discord form
- **Resend verification** — sends 6-digit codes via email
- **Regex rules** — map email patterns to roles (e.g., `^it25\d{2}@` → IT2 + Verified roles)
- **Allowed domains** — domain whitelist (e.g., `sspu-opava.cz`)
- **Per-server configuration** — each server configures its own rules
- **CSV import** — bulk import of rules
- **JSON persistence** — data survives container restarts
- **Docker/Podman ready** — multi-stage build, non-root user

## Quick Start

### 1. Setup

```bash
# Clone and enter directory
cd discord-bot

# Copy and edit .env
cp .env.example .env
# Set DISCORD_TOKEN
```

### 2. Run with Docker

```bash
# Build and start
docker compose up -d --build

# Logs
docker compose logs -f
```

### 3. Run with Podman

```bash
# Build image
podman build -t discord-verify-bot .

# Run
podman run -d \
  --name discord-verify-bot \
  --restart unless-stopped \
  -e DISCORD_TOKEN=your_token \
  -v ./data:/app/data \
  discord-verify-bot
```

### 4. Local Development

```bash
# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source "$HOME/.cargo/env"

# Build and run
cargo run --release
```

## Discord Configuration

After starting the bot, use admin commands (requires **Administrator** permission):

### Configure Resend API
```
/resend_set api_key:re_abc123... from_email:verify@your-domain.com
```

### Add allowed domain
```
/domain_add domain:sspu-opava.cz
```

### Add rule (regex → roles)
```
/rule_add name:"IT2" regex:"^it25\d{2}@" role_ids:"123456789,987654321" description:"IT2 class"
```
- `regex` — regular expression to match emails
- `role_ids` — Discord role IDs separated by commas (right-click role → Copy ID)

### Import rules from CSV
Prepare a CSV file:
```csv
name,regex,role_ids,description
IT1,^it24\d{2}@,111111111,"IT1 class"
IT2,^it25\d{2}@,222222222,"IT2 class"
Verified,^.*@sspu-opava\.cz$,333333333,"All verified users"
```
Then use:
```
/rule_import file:rules.csv
```

### View configuration
```
/config_show
/rule_list
/domain_list
/stats
```

## User Flow

1. User runs `/verify` — modal opens for email input
2. Enters email (e.g., `it2531@sspu-opava.cz`)
3. Bot sends 6-digit code via Resend email
4. User runs `/verify_code code:123456`
5. Bot verifies code and assigns roles per rules

## Data Structure

Data stored in `data/bot_data.json`:
```json
{
  "guilds": {
    "123456789": {
      "guild_id": 123456789,
      "allowed_domains": ["sspu-opava.cz"],
      "role_rules": [
        {
          "name": "IT2",
          "email_regex": "^it25\\d{2}@",
          "role_ids": [111111111, 222222222],
          "description": "IT2 class"
        }
      ],
      "resend_api_key": "re_...",
      "from_email": "verify@domain.com",
      "updated_at": "2024-01-15T10:30:00Z"
    }
  },
  "pending": [],
  "verified_users": {}
}
```

## Security

- Bot runs as non-root user (UID 1000)
- Resend API key not logged
- Data in JSON file on volume — easy backup
- Verification codes: 6 digits, 15 min expiry, 3 attempts

## Commands

### User
| Command | Description |
|---------|-------------|
| `/verify` | Open email input modal |
| `/verify_code code:123456` | Verify code from email |
| `/verify_cancel` | Cancel pending verification |
| `/help [command]` | Show help |

### Admin (requires Administrator)
| Command | Description |
|---------|-------------|
| `/domain_add domain:...` | Add allowed domain |
| `/domain_remove domain:...` | Remove domain |
| `/domain_list` | List domains |
| `/rule_add name:... regex:... role_ids:...` | Add rule |
| `/rule_remove name:...` | Remove rule |
| `/rule_list` | List rules |
| `/rule_import file:...` | Import from CSV |
| `/resend_set api_key:... from_email:...` | Configure Resend |
| `/resend_show` | Show Resend config |
| `/config_show` | Full configuration |
| `/stats` | Verification statistics |

## License

MIT
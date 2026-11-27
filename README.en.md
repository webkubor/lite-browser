# lite-browser

`lite-browser` is a self-hosted Agent browser and local mailbox app: a Rust service, SQLite database, and local Mailpit mail service. Agents use mailboxes and remote browser profiles through MCP.

## Quick deploy

```sh
cp .env.example .env
# Replace LITE_BROWSER_API_TOKEN with a long random token
docker compose up -d --build
```

Open `http://127.0.0.1:8787` locally. Compose binds to loopback by default. For remote access, configure an HTTPS reverse proxy and forward to `127.0.0.1:8787`. The token in `.env` protects the web console and MCP endpoint. App data lives in `./data`; mail bodies live in `./mailpit-data`. Both persist across container restarts.

![lite-browser console](assets/lite-browser-console.png)

The Rust service does not download a browser at startup. The first launch of a browser profile downloads the paired Camoufox engine through the Node.js worker into the persistent data volume. The current macOS ARM64 archive is about 1.3 GB. Mailboxes work without launching a browser.

## Local email

The console or MCP can register local test inbox addresses. Mail is sent and received through Mailpit SMTP over the private Docker network and is available in the app. Addresses use `mailcase.test` by default; set `LITE_BROWSER_MAIL_DOMAIN` to change it.

These are local test inboxes. They do not receive public Internet mail or deliver to public mail servers by default. MX for a domain and real IMAP/SMTP accounts are later work.

## Agent connection

The service exposes an MCP Streamable HTTP endpoint at `https://your-domain/mcp` (local direct access: `http://127.0.0.1:8787/mcp`). Tools cover mailbox creation/list/read/send, persistent browser profiles and semantic page control, and proxy pool configuration.

Binding to `0.0.0.0` requires `LITE_BROWSER_API_TOKEN`. Proxy credentials are supplied to the server through environment variables and are not stored in SQLite.

## Consolidated repository

- `rust/`: Rust HTTP/MCP service, SQLite and SMTP sending.
- `src/browser-worker.mjs`: on-demand Camoufox + Playwright browser worker.
- `packages/device-passport`: device identity/request fingerprint utilities, original Git history preserved.
- `packages/mailcase`: Mailpit/IMAP providers and verification-code extraction, original Git history preserved. The first app version integrates local Mailpit inboxes.

## Local development

Requires stable Rust, Node.js 22.15+, Bun 1.4+, and Docker Compose:

```sh
bun install
docker compose up -d mailpit
cargo run
```

The Rust app and local mailboxes can run without downloading Camoufox when browser profiles are not started.

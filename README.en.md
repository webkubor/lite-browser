# lite-browser

`lite-browser` is a self-hosted Agent browser and local mailbox app: a Rust service, SQLite database, and local Mailpit mail service. Agents use mailboxes and remote browser profiles through MCP.

## Quick deploy

```sh
cp .env.example .env
# Replace LITE_BROWSER_API_TOKEN with a long random token
docker compose up -d --build
```

Open `http://127.0.0.1:8787` locally. Compose binds to loopback by default. For remote access, configure an HTTPS reverse proxy and forward to `127.0.0.1:8787`. The token in `.env` protects the web console and MCP endpoint. App data lives in `./data`; mail bodies live in `./mailpit-data`. Both persist across container restarts.

## Platform support

- **Server deployment**: Linux AMD64/ARM64 through Docker Compose.
- **macOS / Windows**: run the same stack with Docker Desktop, or build the Rust service from source. Native builds are covered by Linux, macOS, and Windows CI. Native runs also require Node.js, Bun, and Mailpit.
- **Browser engine**: Camoufox is downloaded for the host platform only when a browser profile starts; mailbox features do not require it.

![lite-browser console](assets/lite-browser-console.png)

The Rust service does not download a browser at startup. The first launch of a browser profile downloads the paired Camoufox engine through the Node.js worker into the persistent data volume. The current macOS ARM64 archive is about 1.3 GB. Mailboxes work without launching a browser.

## Local email

The console or MCP can register local test inbox addresses. Mail is sent and received through Mailpit SMTP over the private Docker network and is available in the app. Addresses use `mailcase.test` by default; set `LITE_BROWSER_MAIL_DOMAIN` to change it.

These are local test inboxes. They do not receive public Internet mail or deliver to public mail servers by default.

## Real email accounts

The first external provider is an existing 163 mailbox. SQLite stores its address, label, and credential environment reference; the app password is never stored in the database. The service reads it from `MAILCASE_IMAP_PASSWORD`. MCP exposes `email_account_add`, `email_account_list`, `email_account_messages`, and `email_account_send`. Outlook OAuth2 follows after the 163 send/receive flow is complete.

For local startup, inject the app password through Kyvault:

When starting the service, inject the 163 app password from your secret manager as `MAILCASE_IMAP_PASSWORD`.

For Docker, provide `MAILCASE_IMAP_PASSWORD` through a service-only environment or secret and restrict `.env` to mode `0600`.

## Agent connection

The service exposes an MCP Streamable HTTP endpoint at `https://your-domain/mcp` (local direct access: `http://127.0.0.1:8787/mcp`). Tools cover local test inboxes, connected 163 accounts, persistent browser profiles and semantic page control, and proxy pool configuration.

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

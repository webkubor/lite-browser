use crate::{Config, store::Store, worker::BrowserWorker};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{Html, IntoResponse},
    routing::{get, post},
};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use rusqlite::params;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    config: Config,
    db: Store,
    worker: Arc<BrowserWorker>,
    http: reqwest::Client,
}

#[derive(Debug)]
struct ApiError(StatusCode, String);
impl IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        (self.0, Json(json!({"error": self.1}))).into_response()
    }
}
type ApiResult<T> = Result<T, ApiError>;
fn bad(message: impl Into<String>) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, message.into())
}
fn internal(error: impl std::fmt::Display) -> ApiError {
    ApiError(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
}

pub fn router(config: Config, db: Store, worker: BrowserWorker) -> Router {
    let state = AppState {
        config,
        db,
        worker: Arc::new(worker),
        http: reqwest::Client::new(),
    };
    Router::new()
        .route("/", get(index))
        .route("/health", get(health))
        .route("/api/state", get(state_view))
        .route("/api/proxies", post(proxy_create))
        .route("/api/profiles", post(profile_create))
        .route("/api/profiles/{id}/browser", post(browser_action))
        .route("/api/mailboxes", post(mailbox_create))
        .route("/api/mailboxes/{id}/messages", get(mailbox_messages))
        .route("/api/mailboxes/{id}/send", post(mailbox_send))
        .route("/api/email-accounts", post(email_account_create))
        .route(
            "/api/email-accounts/{id}/messages",
            get(email_account_messages),
        )
        .route("/api/email-accounts/{id}/send", post(email_account_send))
        .route("/mcp", post(mcp))
        .with_state(state)
}

async fn index() -> Html<&'static str> {
    Html(include_str!("../web/index.html"))
}
async fn health() -> Json<Value> {
    Json(json!({"ok": true, "database": "sqlite"}))
}

fn authorize(headers: &HeaderMap, state: &AppState) -> ApiResult<()> {
    if let Some(token) = state.config.api_token.as_deref() {
        if headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            != Some(&format!("Bearer {token}"))
        {
            return Err(ApiError(
                StatusCode::UNAUTHORIZED,
                "Set the server access token in the console.".into(),
            ));
        }
    }
    Ok(())
}

async fn state_view(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    authorize(&headers, &state)?;
    let db = state.db.lock().map_err(internal)?;
    let proxies = db.prepare("SELECT id, name, server, username_env AS usernameEnv, password_env AS passwordEnv FROM proxies ORDER BY name")
        .map_err(internal)?.query_map([], |r| Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,"server":r.get::<_,String>(2)?,"usernameEnv":r.get::<_,Option<String>>(3)?,"passwordEnv":r.get::<_,Option<String>>(4)?})))
        .map_err(internal)?.collect::<Result<Vec<_>,_>>().map_err(internal)?;
    let profiles = db.prepare("SELECT p.id, p.name, p.os, p.locale, x.name, p.headless FROM profiles p LEFT JOIN proxies x ON x.id=p.proxy_id ORDER BY p.created_at DESC")
        .map_err(internal)?.query_map([], |r| Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,"os":r.get::<_,Option<String>>(2)?,"locale":r.get::<_,Option<String>>(3)?,"proxy":r.get::<_,Option<String>>(4)?,"headless":r.get::<_,i64>(5)? != 0})))
        .map_err(internal)?.collect::<Result<Vec<_>,_>>().map_err(internal)?;
    let mailboxes = db.prepare("SELECT id, address, label, created_at FROM mailboxes ORDER BY created_at DESC")
        .map_err(internal)?.query_map([], |r| Ok(json!({"id":r.get::<_,String>(0)?,"address":r.get::<_,String>(1)?,"label":r.get::<_,String>(2)?,"createdAt":r.get::<_,String>(3)?})))
        .map_err(internal)?.collect::<Result<Vec<_>,_>>().map_err(internal)?;
    let email_accounts = db.prepare("SELECT id, address, label, provider, created_at FROM email_accounts ORDER BY created_at DESC")
        .map_err(internal)?.query_map([], |r| Ok(json!({"id":r.get::<_,String>(0)?,"address":r.get::<_,String>(1)?,"label":r.get::<_,String>(2)?,"provider":r.get::<_,String>(3)?,"createdAt":r.get::<_,String>(4)?})))
        .map_err(internal)?.collect::<Result<Vec<_>,_>>().map_err(internal)?;
    Ok(Json(
        json!({"proxies":proxies,"profiles":profiles,"mailboxes":mailboxes,"emailAccounts":email_accounts}),
    ))
}

#[derive(Deserialize)]
struct ProxyInput {
    name: String,
    server: String,
    username_env: Option<String>,
    password_env: Option<String>,
}
async fn proxy_create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ProxyInput>,
) -> ApiResult<Json<Value>> {
    authorize(&headers, &state)?;
    if input.name.is_empty()
        || input.name.len() > 64
        || !input
            .name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
    {
        return Err(bad("Invalid proxy name."));
    }
    let url = reqwest::Url::parse(&input.server).map_err(|e| bad(e.to_string()))?;
    if !["http", "https"].contains(&url.scheme())
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(bad(
            "Proxy URL must use http(s) and must not contain credentials.",
        ));
    }
    for env in [&input.username_env, &input.password_env]
        .into_iter()
        .flatten()
    {
        if env.is_empty()
            || !env
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        {
            return Err(bad(
                "Proxy credentials must use environment variable names.",
            ));
        }
    }
    let id = Uuid::new_v4().to_string();
    let db = state.db.lock().map_err(internal)?;
    db.execute(
        "INSERT INTO proxies(id,name,server,username_env,password_env) VALUES(?,?,?,?,?)",
        params![
            id,
            input.name,
            url.as_str(),
            input.username_env,
            input.password_env
        ],
    )
    .map_err(internal)?;
    Ok(Json(
        json!({"id":id,"name":input.name,"server":url.as_str()}),
    ))
}

#[derive(Deserialize)]
struct ProfileInput {
    name: String,
    os: Option<String>,
    locale: Option<String>,
    proxy_id: Option<String>,
    /// 无头模式。缺省 true 保持旧行为；false 会在宿主上弹出真实窗口
    /// （macOS/Windows 直接可用，Linux 需配合 Xvfb）。无头残留痕迹是
    /// 重反爬站点识别自动化的特征之一，需要时按档案关闭。
    headless: Option<bool>,
}
async fn profile_create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ProfileInput>,
) -> ApiResult<Json<Value>> {
    authorize(&headers, &state)?;
    if input.name.is_empty()
        || input.name.len() > 64
        || !input
            .name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
    {
        return Err(bad(
            "Profile name must contain 1–64 letters, numbers, dots, underscores or hyphens.",
        ));
    }
    let headless = input.headless.unwrap_or(true);
    let generated = state
        .worker
        .call("identity_generate", json!({"os":input.os}))
        .await
        .map_err(internal)?;
    // worker 返回 {identity, os}：未指定 os 时它用宿主 OS，这里回填保证档案记录与实际一致。
    let identity = generated["identity"].clone();
    if identity.is_null() {
        return Err(internal("Browser worker returned no identity."));
    }
    let os = generated["os"].as_str().map(str::to_owned).or(input.os);
    let id = Uuid::new_v4().to_string();
    let db = state.db.lock().map_err(internal)?;
    db.execute(
        "INSERT INTO profiles(id,name,os,locale,proxy_id,identity_json,headless) VALUES(?,?,?,?,?,?,?)",
        params![
            id,
            input.name,
            os,
            input.locale,
            input.proxy_id,
            identity.to_string(),
            headless
        ],
    )
    .map_err(internal)?;
    Ok(Json(
        json!({"id":id,"name":input.name,"os":os,"locale":input.locale,"proxyId":input.proxy_id,"headless":headless}),
    ))
}

#[derive(Deserialize)]
struct BrowserInput {
    operation: String,
    url: Option<String>,
    role: Option<String>,
    name: Option<String>,
    label: Option<String>,
    value: Option<String>,
    text: Option<String>,
    exact: Option<bool>,
    state: Option<String>,
    timeout_ms: Option<u64>,
}
async fn browser_action(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<BrowserInput>,
) -> ApiResult<Json<Value>> {
    authorize(&headers, &state)?;
    let result = browser_dispatch(&state, &input.operation, &id, json!({"url":input.url,"role":input.role,"name":input.name,"label":input.label,"value":input.value,"text":input.text,"exact":input.exact,"state":input.state,"timeout_ms":input.timeout_ms})).await?;
    Ok(Json(result))
}

fn profile_config(state: &AppState, id: &str) -> ApiResult<Value> {
    let db = state.db.lock().map_err(internal)?;
    db.query_row("SELECT p.id,p.name,p.os,p.locale,p.identity_json,x.name,x.server,x.username_env,x.password_env,p.headless FROM profiles p LEFT JOIN proxies x ON x.id=p.proxy_id WHERE p.id=? OR p.name=?", params![id,id], |r| {
        let identity: String = r.get(4)?;
        Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,"os":r.get::<_,Option<String>>(2)?,"locale":r.get::<_,Option<String>>(3)?,"identity":serde_json::from_str::<Value>(&identity).unwrap_or(Value::Null),"proxy":r.get::<_,Option<String>>(5)?.map(|name| json!({"name":name,"server":r.get::<_,Option<String>>(6).unwrap_or(None),"usernameEnv":r.get::<_,Option<String>>(7).unwrap_or(None),"passwordEnv":r.get::<_,Option<String>>(8).unwrap_or(None)})),"headless":r.get::<_,i64>(9)? != 0}))
    }).map_err(|_| ApiError(StatusCode::NOT_FOUND,"Browser profile not found.".into()))
}

async fn browser_dispatch(
    state: &AppState,
    operation: &str,
    id: &str,
    args: Value,
) -> ApiResult<Value> {
    let profile = profile_config(state, id)?;
    let args = match operation {
        "start" => json!({"profile":profile,"url":args["url"]}),
        "navigate" => json!({"profileId":profile["id"],"url":args["url"]}),
        "snapshot" => json!({"profileId":profile["id"]}),
        "click" => json!({"profileId":profile["id"],"role":args["role"],"name":args["name"]}),
        "fill" => {
            json!({"profileId":profile["id"],"label":args["label"],"name":args["name"],"value":args["value"]})
        }
        "wait" => {
            json!({"profileId":profile["id"],"text":args["text"],"exact":args["exact"],"state":args["state"],"timeoutMs":args["timeout_ms"]})
        }
        "screenshot" => json!({"profileId":profile["id"]}),
        "close" => json!({"profileId":profile["id"]}),
        _ => return Err(bad("Unsupported browser operation.")),
    };
    state
        .worker
        .call(&format!("browser_{operation}"), args)
        .await
        .map_err(internal)
}

#[derive(Deserialize)]
struct MailboxInput {
    label: Option<String>,
}
async fn mailbox_create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<MailboxInput>,
) -> ApiResult<Json<Value>> {
    authorize(&headers, &state)?;
    let raw = input.label.unwrap_or_else(|| "inbox".into()).to_lowercase();
    let label: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(32)
        .collect();
    let label = if label.is_empty() { "inbox" } else { &label };
    let id = Uuid::new_v4().to_string();
    let address = format!(
        "{}-{}@{}",
        label,
        &Uuid::new_v4().simple().to_string()[..8],
        state.config.mail_domain
    );
    let db = state.db.lock().map_err(internal)?;
    db.execute(
        "INSERT INTO mailboxes(id,address,label) VALUES(?,?,?)",
        params![id, address, label],
    )
    .map_err(internal)?;
    Ok(Json(json!({"id":id,"address":address,"label":label})))
}

async fn mailbox_messages(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    authorize(&headers, &state)?;
    let address = {
        let db = state.db.lock().map_err(internal)?;
        db.query_row("SELECT address FROM mailboxes WHERE id=?", [&id], |r| {
            r.get::<_, String>(0)
        })
        .map_err(|_| ApiError(StatusCode::NOT_FOUND, "Mailbox not found.".into()))?
    };
    let search = state
        .http
        .get(format!(
            "{}/api/v1/search",
            state.config.mailpit_url.trim_end_matches('/')
        ))
        .query(&[
            ("query", format!("to:\"{address}\"")),
            ("limit", "20".into()),
        ])
        .send()
        .await
        .map_err(internal)?
        .error_for_status()
        .map_err(internal)?
        .json::<Value>()
        .await
        .map_err(internal)?;
    let mut messages = Vec::new();
    if let Some(rows) = search.get("messages").and_then(Value::as_array) {
        for row in rows {
            let Some(message_id) = row.get("ID").and_then(Value::as_str) else {
                continue;
            };
            let detail = state
                .http
                .get(format!(
                    "{}/api/v1/message/{message_id}",
                    state.config.mailpit_url.trim_end_matches('/')
                ))
                .send()
                .await
                .map_err(internal)?
                .error_for_status()
                .map_err(internal)?
                .json::<Value>()
                .await
                .map_err(internal)?;
            messages.push(json!({"id":message_id,"from":detail["From"]["Address"],"to":detail["To"],"subject":detail["Subject"],"date":detail["Date"],"text":detail["Text"]}));
        }
    }
    Ok(Json(json!(messages)))
}

#[derive(Deserialize)]
struct SendInput {
    subject: String,
    text: String,
}
async fn mailbox_send(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<SendInput>,
) -> ApiResult<Json<Value>> {
    authorize(&headers, &state)?;
    let address = {
        let db = state.db.lock().map_err(internal)?;
        db.query_row("SELECT address FROM mailboxes WHERE id=?", [&id], |r| {
            r.get::<_, String>(0)
        })
        .map_err(|_| ApiError(StatusCode::NOT_FOUND, "Mailbox not found.".into()))?
    };
    let message = Message::builder()
        .from(
            format!("lite-browser@{}", state.config.mail_domain)
                .parse()
                .map_err(internal)?,
        )
        .to(address.parse().map_err(internal)?)
        .subject(input.subject)
        .body(input.text)
        .map_err(internal)?;
    let transport =
        AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&state.config.smtp_host)
            .port(state.config.smtp_port)
            .build();
    transport.send(message).await.map_err(internal)?;
    Ok(Json(json!({"accepted":true,"to":address})))
}

#[derive(Deserialize)]
struct EmailAccountInput {
    address: String,
    label: Option<String>,
}

#[derive(Deserialize)]
struct ExternalSendInput {
    to: String,
    subject: String,
    text: String,
}

#[derive(Clone)]
struct EmailAccount {
    address: String,
    provider: String,
}

async fn email_account_create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<EmailAccountInput>,
) -> ApiResult<Json<Value>> {
    authorize(&headers, &state)?;
    Ok(Json(register_email_account(&state, input).await?))
}

async fn register_email_account(state: &AppState, input: EmailAccountInput) -> ApiResult<Value> {
    let address = input.address.trim().to_lowercase();
    if address.ends_with("@outlook.com") {
        crate::email::outlook(
            &state.config.mail_worker,
            &state.config.data_dir,
            json!({"op":"messages","address":address}),
        )
        .await
        .map_err(bad)?;
        let label = input.label.unwrap_or_else(|| "Agent Outlook".into());
        let db = state.db.lock().map_err(internal)?;
        let id: String = db.query_row(
            "INSERT INTO email_accounts(id,address,label,provider,secret_ref) VALUES(?,?,?,'outlook','oauth:msal') ON CONFLICT(address) DO UPDATE SET label=excluded.label RETURNING id",
            params![Uuid::new_v4().to_string(),address,label], |r| r.get(0)).map_err(internal)?;
        return Ok(json!({"id":id,"address":address,"label":label,"provider":"outlook"}));
    }
    if address.len() > 254
        || address
            .rsplit_once('@')
            .is_none_or(|(_, domain)| domain != "163.com")
    {
        return Err(bad("Supported mailbox domains: 163.com and outlook.com."));
    }
    let label = input.label.unwrap_or_else(|| "163 mailbox".into());
    let label = label.trim();
    if label.is_empty() || label.len() > 64 {
        return Err(bad("Mailbox label must contain 1–64 characters."));
    }
    let messages = crate::email::list_163_messages(&state.config.mail_worker, &address, 1)
        .await
        .map_err(bad)?;
    let id = Uuid::new_v4().to_string();
    let db = state.db.lock().map_err(internal)?;
    db.execute(
        "INSERT INTO email_accounts(id,address,label,provider,secret_ref) VALUES(?,?,?,'163','env:MAILCASE_IMAP_PASSWORD')",
        params![id, address, label],
    )
    .map_err(internal)?;
    Ok(
        json!({"id":id,"address":address,"label":label,"provider":"163","imapVerified":true,"recentMessages":messages.as_array().map_or(0,Vec::len)}),
    )
}

fn find_email_account(state: &AppState, id: &str) -> ApiResult<EmailAccount> {
    let db = state.db.lock().map_err(internal)?;
    db.query_row(
        "SELECT id,address,provider FROM email_accounts WHERE id=?",
        [id],
        |row| {
            Ok(EmailAccount {
                address: row.get(1)?,
                provider: row.get(2)?,
            })
        },
    )
    .map_err(|_| ApiError(StatusCode::NOT_FOUND, "Email account not found.".into()))
}

async fn email_account_messages(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    authorize(&headers, &state)?;
    Ok(Json(read_email_account(&state, &id).await?))
}

async fn read_email_account(state: &AppState, id: &str) -> ApiResult<Value> {
    let account = find_email_account(state, id)?;
    if account.provider == "outlook" {
        return crate::email::outlook(
            &state.config.mail_worker,
            &state.config.data_dir,
            json!({"op":"messages","address":account.address}),
        )
        .await
        .map_err(internal);
    }
    if account.provider != "163" {
        return Err(bad("This mailbox provider is not enabled yet."));
    }
    crate::email::list_163_messages(&state.config.mail_worker, &account.address, 20)
        .await
        .map_err(internal)
}

async fn email_account_send(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<ExternalSendInput>,
) -> ApiResult<Json<Value>> {
    authorize(&headers, &state)?;
    Ok(Json(send_from_email_account(&state, &id, input).await?))
}

async fn send_from_email_account(
    state: &AppState,
    id: &str,
    input: ExternalSendInput,
) -> ApiResult<Value> {
    if input.subject.len() > 998 || input.text.len() > 100_000 || input.to.len() > 254 {
        return Err(bad("Email exceeds the supported size limit."));
    }
    let account = find_email_account(state, id)?;
    if account.provider == "outlook" {
        return crate::email::outlook(&state.config.mail_worker,&state.config.data_dir,json!({"op":"send","address":account.address,"to":input.to,"subject":input.subject,"text":input.text})).await.map_err(internal);
    }
    if account.provider != "163" {
        return Err(bad("This mailbox provider is not enabled yet."));
    }
    crate::email::send_163_message(&account.address, &input.to, &input.subject, &input.text)
        .await
        .map_err(internal)?;
    Ok(json!({"accepted":true,"from":account.address,"to":input.to}))
}

const TOOLS: &str = r#"[
 {"name":"profile_list","description":"List persistent browser profiles and their proxy bindings.","inputSchema":{"type":"object","properties":{}}},
 {"name":"profile_create","description":"Create a persistent browser profile and device identity, optionally pinned to a proxy. headless defaults to true; set false to open a real window on the host.","inputSchema":{"type":"object","properties":{"name":{"type":"string"},"os":{"type":"string"},"locale":{"type":"string"},"proxy_id":{"type":"string"},"headless":{"type":"boolean"}},"required":["name"]}},
 {"name":"proxy_list","description":"List proxy pool entries.","inputSchema":{"type":"object","properties":{}}},
 {"name":"proxy_add","description":"Add a proxy endpoint with optional credential environment variable references.","inputSchema":{"type":"object","properties":{"name":{"type":"string"},"server":{"type":"string"},"username_env":{"type":"string"},"password_env":{"type":"string"}},"required":["name","server"]}},
 {"name":"browser_start","description":"Start a persistent Camoufox profile on the server.","inputSchema":{"type":"object","properties":{"profile":{"type":"string"},"url":{"type":"string"}},"required":["profile"]}},
 {"name":"browser_navigate","description":"Navigate a running browser profile and read the resulting semantic page snapshot.","inputSchema":{"type":"object","properties":{"profile":{"type":"string"},"url":{"type":"string"}},"required":["profile","url"]}},
 {"name":"browser_snapshot","description":"Read the current URL, title and accessible semantic page tree.","inputSchema":{"type":"object","properties":{"profile":{"type":"string"}},"required":["profile"]}},
 {"name":"browser_click","description":"Click by accessible role and name or exact visible text.","inputSchema":{"type":"object","properties":{"profile":{"type":"string"},"role":{"type":"string"},"name":{"type":"string"}},"required":["profile","name"]}},
 {"name":"browser_fill","description":"Fill a textbox by accessible label or name.","inputSchema":{"type":"object","properties":{"profile":{"type":"string"},"label":{"type":"string"},"name":{"type":"string"},"value":{"type":"string"}},"required":["profile","value"]}},
 {"name":"browser_wait","description":"Wait for page text and return the accessible page snapshot.","inputSchema":{"type":"object","properties":{"profile":{"type":"string"},"text":{"type":"string"},"exact":{"type":"boolean"},"state":{"type":"string","enum":["attached","detached","visible","hidden"]},"timeout_ms":{"type":"integer"}},"required":["profile","text"]}},
 {"name":"browser_screenshot","description":"Capture the current browser viewport as PNG.","inputSchema":{"type":"object","properties":{"profile":{"type":"string"}},"required":["profile"]}},
 {"name":"browser_close","description":"Close the browser and preserve its profile.","inputSchema":{"type":"object","properties":{"profile":{"type":"string"}},"required":["profile"]}},
 {"name":"mailbox_create","description":"Register a local test email inbox in SQLite.","inputSchema":{"type":"object","properties":{"label":{"type":"string"}}}},
 {"name":"mailbox_list","description":"List registered local test inboxes.","inputSchema":{"type":"object","properties":{}}},
 {"name":"mailbox_messages","description":"Read messages received by a registered local inbox.","inputSchema":{"type":"object","properties":{"mailbox_id":{"type":"string"}},"required":["mailbox_id"]}},
 {"name":"mailbox_send","description":"Send a test message through the local SMTP capture service to a registered inbox.","inputSchema":{"type":"object","properties":{"mailbox_id":{"type":"string"},"subject":{"type":"string"},"text":{"type":"string"}},"required":["mailbox_id","subject","text"]}},
 {"name":"email_account_add","description":"Connect an existing 163.com or OAuth-authorized Outlook.com mailbox. The app stores account metadata and an environment variable reference, never the password.","inputSchema":{"type":"object","properties":{"address":{"type":"string"},"label":{"type":"string"}},"required":["address"]}},
 {"name":"email_account_list","description":"List connected real email accounts.","inputSchema":{"type":"object","properties":{}}},
 {"name":"email_account_messages","description":"Read recent messages from a connected mailbox.","inputSchema":{"type":"object","properties":{"account_id":{"type":"string"}},"required":["account_id"]}},
 {"name":"email_account_send","description":"Send a message from a connected mailbox.","inputSchema":{"type":"object","properties":{"account_id":{"type":"string"},"to":{"type":"string"},"subject":{"type":"string"},"text":{"type":"string"}},"required":["account_id","to","subject","text"]}}
]"#;

async fn mcp(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<Value>,
) -> impl IntoResponse {
    if let Err(err) = authorize(&headers, &state) {
        return err.into_response();
    }
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    let method = request["method"].as_str().unwrap_or("");
    let result=match method {
        "initialize"=>json!({"protocolVersion":"2024-11-05","capabilities":{"tools":{}},"serverInfo":{"name":"lite-browser","version":"2.0.0"}}),
        "ping"=>json!({}),
        "notifications/initialized"=>return StatusCode::ACCEPTED.into_response(),
        "tools/list"=>json!({"tools":serde_json::from_str::<Value>(TOOLS).unwrap()}),
        "tools/call"=>{
            let name=request["params"]["name"].as_str().unwrap_or("");let args=&request["params"]["arguments"];
            match mcp_call(&state,name,args).await {
                Ok(value) if name == "browser_screenshot"=>json!({"content":[{"type":"image","mimeType":"image/png","data":value["image"]}]}),
                Ok(value)=>json!({"content":[{"type":"text","text":value.to_string()}]}),
                Err(error)=>json!({"isError":true,"content":[{"type":"text","text":error.1}]}),
            }
        },
        _=>return (StatusCode::OK,Json(json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Method not found."}}))).into_response(),
    };
    (
        StatusCode::OK,
        Json(json!({"jsonrpc":"2.0","id":id,"result":result})),
    )
        .into_response()
}

async fn mcp_call(state: &AppState, name: &str, args: &Value) -> ApiResult<Value> {
    match name {
        "profile_list" => {
            let db = state.db.lock().map_err(internal)?;
            let mut q=db.prepare("SELECT p.id,p.name,p.os,p.locale,x.name,p.headless FROM profiles p LEFT JOIN proxies x ON x.id=p.proxy_id ORDER BY p.created_at DESC").map_err(internal)?;
            let rows=q.query_map([],|r|Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,"os":r.get::<_,Option<String>>(2)?,"locale":r.get::<_,Option<String>>(3)?,"proxy":r.get::<_,Option<String>>(4)?,"headless":r.get::<_,i64>(5)? != 0}))).map_err(internal)?;
            Ok(json!(
                rows.collect::<Result<Vec<_>, _>>().map_err(internal)?
            ))
        }
        "profile_create" => {
            let input = ProfileInput {
                name: args["name"].as_str().unwrap_or("").into(),
                os: args["os"].as_str().map(str::to_owned),
                locale: args["locale"].as_str().map(str::to_owned),
                proxy_id: args["proxy_id"].as_str().map(str::to_owned),
                headless: args["headless"].as_bool(),
            };
            let headless = input.headless.unwrap_or(true);
            let generated = state
                .worker
                .call("identity_generate", json!({"os":input.os}))
                .await
                .map_err(internal)?;
            let identity = generated["identity"].clone();
            if identity.is_null() {
                return Err(internal("Browser worker returned no identity."));
            }
            let os = generated["os"].as_str().map(str::to_owned).or(input.os);
            let id = Uuid::new_v4().to_string();
            let db = state.db.lock().map_err(internal)?;
            db.execute("INSERT INTO profiles(id,name,os,locale,proxy_id,identity_json,headless) VALUES(?,?,?,?,?,?,?)",params![id,input.name,os,input.locale,input.proxy_id,identity.to_string(),headless]).map_err(internal)?;
            Ok(json!({"id":id,"name":input.name,"os":os,"headless":headless}))
        }
        "proxy_list" => {
            let db = state.db.lock().map_err(internal)?;
            let mut q = db
                .prepare("SELECT id,name,server FROM proxies ORDER BY name")
                .map_err(internal)?;
            let rows=q.query_map([],|r|Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,"server":r.get::<_,String>(2)?}))).map_err(internal)?;
            Ok(json!(
                rows.collect::<Result<Vec<_>, _>>().map_err(internal)?
            ))
        }
        "proxy_add" => {
            let input = ProxyInput {
                name: args["name"].as_str().unwrap_or("").into(),
                server: args["server"].as_str().unwrap_or("").into(),
                username_env: args["username_env"].as_str().map(str::to_owned),
                password_env: args["password_env"].as_str().map(str::to_owned),
            };
            let url = reqwest::Url::parse(&input.server).map_err(|e| bad(e.to_string()))?;
            if !["http", "https"].contains(&url.scheme())
                || !url.username().is_empty()
                || url.password().is_some()
            {
                return Err(bad(
                    "Proxy URL must use http(s) and contain no credentials.",
                ));
            }
            let id = Uuid::new_v4().to_string();
            let db = state.db.lock().map_err(internal)?;
            db.execute(
                "INSERT INTO proxies(id,name,server,username_env,password_env) VALUES(?,?,?,?,?)",
                params![
                    id,
                    input.name,
                    url.as_str(),
                    input.username_env,
                    input.password_env
                ],
            )
            .map_err(internal)?;
            Ok(json!({"id":id,"name":input.name,"server":url.as_str()}))
        }
        "browser_start" | "browser_navigate" | "browser_snapshot" | "browser_click"
        | "browser_fill" | "browser_wait" | "browser_screenshot" | "browser_close" => {
            let profile = args["profile"]
                .as_str()
                .ok_or_else(|| bad("profile is required"))?;
            let op = name.strip_prefix("browser_").unwrap();
            browser_dispatch(state,op,profile,json!({"url":args["url"],"role":args["role"],"name":args["name"],"label":args["label"],"value":args["value"],"text":args["text"],"exact":args["exact"],"state":args["state"],"timeout_ms":args["timeout_ms"]})).await
        }
        "mailbox_create" => {
            let input = MailboxInput {
                label: args["label"].as_str().map(str::to_owned),
            };
            let raw = input.label.unwrap_or_else(|| "inbox".into()).to_lowercase();
            let label: String = raw
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
                .take(32)
                .collect();
            let label = if label.is_empty() { "inbox" } else { &label };
            let id = Uuid::new_v4().to_string();
            let address = format!(
                "{}-{}@{}",
                label,
                &Uuid::new_v4().simple().to_string()[..8],
                state.config.mail_domain
            );
            let db = state.db.lock().map_err(internal)?;
            db.execute(
                "INSERT INTO mailboxes(id,address,label) VALUES(?,?,?)",
                params![id, address, label],
            )
            .map_err(internal)?;
            Ok(json!({"id":id,"address":address,"label":label}))
        }
        "mailbox_list" => {
            let db = state.db.lock().map_err(internal)?;
            let mut q = db
                .prepare(
                    "SELECT id,address,label,created_at FROM mailboxes ORDER BY created_at DESC",
                )
                .map_err(internal)?;
            let rows=q.query_map([],|r|Ok(json!({"id":r.get::<_,String>(0)?,"address":r.get::<_,String>(1)?,"label":r.get::<_,String>(2)?,"createdAt":r.get::<_,String>(3)?}))).map_err(internal)?;
            Ok(json!(
                rows.collect::<Result<Vec<_>, _>>().map_err(internal)?
            ))
        }
        "mailbox_messages" => {
            let id = args["mailbox_id"].as_str().unwrap_or("");
            let headers = HeaderMap::new();
            let result =
                mailbox_messages(State(state.clone()), headers, Path(id.to_string())).await?;
            Ok(result.0)
        }
        "mailbox_send" => {
            let input = SendInput {
                subject: args["subject"].as_str().unwrap_or("").into(),
                text: args["text"].as_str().unwrap_or("").into(),
            };
            let id = args["mailbox_id"].as_str().unwrap_or("");
            let headers = HeaderMap::new();
            let result = mailbox_send(
                State(state.clone()),
                headers,
                Path(id.to_string()),
                Json(input),
            )
            .await?;
            Ok(result.0)
        }
        "email_account_add" => {
            register_email_account(
                state,
                EmailAccountInput {
                    address: args["address"].as_str().unwrap_or("").into(),
                    label: args["label"].as_str().map(str::to_owned),
                },
            )
            .await
        }
        "email_account_list" => {
            let db = state.db.lock().map_err(internal)?;
            let mut query = db
                .prepare("SELECT id,address,label,provider,created_at FROM email_accounts ORDER BY created_at DESC")
                .map_err(internal)?;
            let accounts = query
                .query_map([], |row| {
                    Ok(json!({"id":row.get::<_,String>(0)?,"address":row.get::<_,String>(1)?,"label":row.get::<_,String>(2)?,"provider":row.get::<_,String>(3)?,"createdAt":row.get::<_,String>(4)?}))
                })
                .map_err(internal)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(internal)?;
            Ok(json!(accounts))
        }
        "email_account_messages" => {
            read_email_account(state, args["account_id"].as_str().unwrap_or("")).await
        }
        "email_account_send" => {
            send_from_email_account(
                state,
                args["account_id"].as_str().unwrap_or(""),
                ExternalSendInput {
                    to: args["to"].as_str().unwrap_or("").into(),
                    subject: args["subject"].as_str().unwrap_or("").into(),
                    text: args["text"].as_str().unwrap_or("").into(),
                },
            )
            .await
        }
        _ => Err(bad("Unknown MCP tool.")),
    }
}

use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use serde_json::{Value, json};
use std::{path::Path, process::Stdio};
use tokio::{io::AsyncWriteExt, process::Command};

pub async fn list_163_messages(
    worker: &Path,
    address: &str,
    limit: usize,
) -> Result<Value, String> {
    let password = std::env::var("MAILCASE_IMAP_PASSWORD")
        .map_err(|_| "MAILCASE_IMAP_PASSWORD is not configured.".to_owned())?;
    let mut child = Command::new("bun")
        .env_remove("OUTLOOK_CACHE_KEY")
        .arg("run")
        .arg(worker)
        .env("MAILCASE_IMAP_PASSWORD", password)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Cannot start mailcase IMAP adapter: {error}"))?;
    let request = json!({"address":address,"limit":limit});
    let mut stdin = child.stdin.take().ok_or("IMAP adapter stdin unavailable")?;
    stdin
        .write_all(format!("{request}\n").as_bytes())
        .await
        .map_err(|error| format!("Cannot send IMAP request: {error}"))?;
    drop(stdin);
    let output = child
        .wait_with_output()
        .await
        .map_err(|error| format!("IMAP adapter failed: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "IMAP adapter exited with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let result: Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("Invalid IMAP adapter response: {error}"))?;
    if let Some(error) = result.get("error").and_then(Value::as_str) {
        return Err(error.to_owned());
    }
    Ok(result.get("messages").cloned().unwrap_or_else(|| json!([])))
}

pub async fn send_163_message(
    address: &str,
    recipient: &str,
    subject: &str,
    text: &str,
) -> Result<(), String> {
    let password = std::env::var("MAILCASE_IMAP_PASSWORD")
        .map_err(|_| "MAILCASE_IMAP_PASSWORD is not configured.".to_owned())?;
    let message = Message::builder()
        .from(
            address
                .parse()
                .map_err(|error| format!("Invalid sender: {error}"))?,
        )
        .to(recipient
            .parse()
            .map_err(|error| format!("Invalid recipient: {error}"))?)
        .subject(subject)
        .body(text.to_owned())
        .map_err(|error| error.to_string())?;
    let credentials = Credentials::new(address.to_owned(), password);
    let transport = AsyncSmtpTransport::<Tokio1Executor>::relay("smtp.163.com")
        .map_err(|error| format!("Cannot configure 163 SMTP TLS: {error}"))?
        .credentials(credentials)
        .build();
    transport
        .send(message)
        .await
        .map_err(|error| format!("163 SMTP send failed: {error}"))?;
    Ok(())
}

pub async fn outlook(worker: &Path, home: &Path, request: Value) -> Result<Value, String> {
    let mut child = Command::new("node")
        .arg(worker.with_file_name("outlook-worker.mjs"))
        .env("LITE_BROWSER_HOME", home)
        .env_remove("MAILCASE_IMAP_PASSWORD")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut input = child.stdin.take().ok_or("Worker stdin unavailable")?;
    input
        .write_all(request.to_string().as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    drop(input);
    let output = child.wait_with_output().await.map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
}

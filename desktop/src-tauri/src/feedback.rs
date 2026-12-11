//! 应用内反馈：提交到 CS 统一反馈接口。带幂等键防重复，版本号编译期注入，不让用户填。

use serde_json::{Value, json};
use std::time::Duration;
use uuid::Uuid;

const SUBMIT_ENDPOINT: &str = "https://api.webkubor.online/v1/feedback/submit";
const RECEIPT_ENDPOINT: &str = "https://api.webkubor.online/v1/feedback/receipt";

fn client(timeout: Duration) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(timeout)
        .build()
        .map_err(|e| format!("网络初始化失败：{e}"))
}

/// 服务端出错时回 `{ ok:false, error:<code> }`，这里把常见错误码翻成一句人话。
fn explain(code: &str) -> &'static str {
    match code {
        "rate_limited" => "提交太频繁，过一会儿再试",
        "payload_too_large" => "内容太长，精简后再试",
        "origin_not_allowed" | "project_not_found" | "project_disabled" | "invalid_project" => {
            "反馈通道还没给这个版本开通"
        }
        "receipt_required" | "not_found" => "回执已失效，查不到这条反馈的进度",
        "service_unavailable" | "storage_unavailable" | "invalid_storage_response" => {
            "反馈服务暂时不可用，稍后再试"
        }
        _ => "反馈服务返回了错误",
    }
}

/// 成功返回 JSON；非 2xx 翻成「人话（HTTP 状态码 错误码）」，不让用户对着裸状态码猜。
async fn decode(resp: reqwest::Response) -> Result<Value, String> {
    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| format!("读取响应失败：{e}"))?;
    let value = serde_json::from_str::<Value>(&text).unwrap_or(Value::Null);
    if !status.is_success() {
        let code = value["error"].as_str().unwrap_or("unknown");
        return Err(format!("{}（{} {}）", explain(code), status.as_u16(), code));
    }
    Ok(value)
}

/// 网络层失败按超时 / 连不上区分。reqwest 的原始报错太长，只在其它情况原样带出。
/// 「提交失败 / 查询失败」的前缀由前端加，这里不带，免得拼成「提交失败：提交失败：…」。
fn network_error(action: &str, e: reqwest::Error) -> String {
    if e.is_timeout() {
        format!("{action}超时，请检查网络后重试")
    } else if e.is_connect() {
        format!("连不上反馈服务，请检查网络或代理后重试（{action}）")
    } else {
        format!("{action}请求出错：{e}")
    }
}

/// kind 只认三种，其余一律归为 request，避免脏数据进后台。
fn normalize_kind(kind: &str) -> String {
    match kind {
        "bug" | "request" | "question" => kind.to_string(),
        _ => "request".to_string(),
    }
}

/// 提交一条反馈，返回服务端的 JSON（含单号 `item.seq` 与回执 `receipt_token`）。
#[tauri::command]
pub async fn submit_product_feedback(
    kind: String,
    title: String,
    body: String,
    contact: Option<String>,
) -> Result<Value, String> {
    let payload = json!({
        "project": "lite-browser",
        "kind": normalize_kind(&kind),
        "app_version": env!("CARGO_PKG_VERSION"),
        "title": title.trim(),
        "body": body.trim(),
        "contact": contact.as_deref().map(str::trim).filter(|s| !s.is_empty()),
        "page_url": "tauri://lite-browser.desktop",
    });
    let idem = Uuid::new_v4().to_string();
    let resp = client(Duration::from_secs(12))?
        .post(SUBMIT_ENDPOINT)
        .header("Idempotency-Key", idem)
        .json(&payload)
        .send()
        .await
        .map_err(|e| network_error("提交", e))?;
    decode(resp).await
}

/// 凭单号和回执令牌查官方回复，供用户追问进度。
#[tauri::command]
pub async fn check_feedback_receipt(seq: u64, receipt_token: String) -> Result<Value, String> {
    let url = format!("{RECEIPT_ENDPOINT}/{seq}");
    let resp = client(Duration::from_secs(10))?
        .get(&url)
        .header("X-Feedback-Receipt", receipt_token)
        .send()
        .await
        .map_err(|e| network_error("查询", e))?;
    decode(resp).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_kinds_fall_back_to_request() {
        for kind in ["bug", "request", "question"] {
            assert_eq!(normalize_kind(kind), kind);
        }
        for kind in ["", "Bug", "complaint", "other"] {
            assert_eq!(normalize_kind(kind), "request");
        }
    }

    #[test]
    fn server_errors_are_explained_in_plain_words() {
        for code in [
            "origin_not_allowed",
            "project_not_found",
            "project_disabled",
            "invalid_project",
        ] {
            assert_eq!(explain(code), "反馈通道还没给这个版本开通");
        }
        assert_eq!(explain("rate_limited"), "提交太频繁，过一会儿再试");
        assert_eq!(explain("payload_too_large"), "内容太长，精简后再试");
        assert_eq!(explain("receipt_required"), explain("not_found"));
        assert_eq!(explain("never_seen_code"), "反馈服务返回了错误");
    }
}

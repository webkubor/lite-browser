//! 匿名埋点：只上报「应用启动过」这一个事实。
//! 不带任何标识、档案名、代理或用户数据；失败即忽略，绝不影响启动。

use std::time::Duration;
use uuid::Uuid;

const ENDPOINT: &str = "https://api.webkubor.online/v1/analytics/events";
const TIMEOUT: Duration = Duration::from_millis(800);
/// 用户可用的退出开关，值 1 / true / yes 时关闭埋点。
const OPT_OUT: [&str; 3] = ["DO_NOT_TRACK", "DNT", "LITE_BROWSER_NO_TELEMETRY"];

fn opted_out(value: &str) -> bool {
    matches!(value.to_ascii_lowercase().as_str(), "1" | "true" | "yes")
}

/// debug 构建与显式退出（DO_NOT_TRACK / DNT / LITE_BROWSER_NO_TELEMETRY）都不发。
fn enabled_for(debug: bool, mut opt_outs: impl Iterator<Item = String>) -> bool {
    !debug && !opt_outs.any(|value| opted_out(&value))
}

pub fn enabled() -> bool {
    enabled_for(
        cfg!(debug_assertions),
        OPT_OUT.iter().filter_map(|key| std::env::var(key).ok()),
    )
}

/// 事件名走白名单，payload 固定四个字段，properties 恒为空对象——没有携带额外信息的口子。
fn payload(event: &str) -> Option<serde_json::Value> {
    if event != "app_open" {
        return None;
    }
    Some(serde_json::json!({
        "project": "lite-browser",
        "event_id": Uuid::new_v4().to_string(),
        "event": event,
        "properties": {},
    }))
}

/// 代理沿用系统设置（reqwest 默认行为），用户网络环境怎么配就怎么走。
fn client_builder() -> reqwest::blocking::ClientBuilder {
    reqwest::blocking::Client::builder()
        .timeout(TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
}

/// 不重试、不落盘、不读响应体、不跟随重定向；断网或超时都静默放弃。
fn send_with(client: &reqwest::blocking::Client, endpoint: &str, body: &serde_json::Value) {
    let _ = client.post(endpoint).json(body).send();
}

fn send(endpoint: &str, body: &serde_json::Value) {
    if let Ok(client) = client_builder().build() {
        send_with(&client, endpoint, body);
    }
}

/// 启动成功后在后台线程发一次 `app_open`，主流程永不等待 HTTP。
pub fn app_open() {
    if !enabled() {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("analytics".to_string())
        .spawn(|| {
            if let Some(body) = payload("app_open") {
                send(ENDPOINT, &body);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn payload_is_anonymous_allowlisted_and_ephemeral() {
        assert!(payload("app.close").is_none());
        let body = payload("app_open").unwrap();
        assert_eq!(body.as_object().unwrap().len(), 4);
        assert_eq!(body["project"], "lite-browser");
        assert_eq!(body["event"], "app_open");
        assert_eq!(body["properties"], serde_json::json!({}));
        let id = body["event_id"].as_str().unwrap();
        assert_eq!(id.len(), 36);
        assert_eq!(&id[14..15], "4");
        assert!(matches!(&id[19..20], "8" | "9" | "a" | "b"));
        assert_ne!(body["event_id"], payload("app_open").unwrap()["event_id"]);
    }

    #[test]
    fn honors_do_not_track_and_explicit_opt_out_values() {
        // release 构建且没设开关才发；debug 构建一律不发。
        assert!(enabled_for(false, std::iter::empty()));
        assert!(!enabled_for(true, std::iter::empty()));
        assert!(!enabled_for(false, ["1".to_string()].into_iter()));
        assert!(!enabled_for(false, ["TRUE".to_string()].into_iter()));
        assert!(!enabled_for(false, ["yes".to_string()].into_iter()));
        for value in ["0", "false", "", "no"] {
            assert!(!opted_out(value));
        }
        for value in ["1", "true", "TRUE", "yes"] {
            assert!(opted_out(value));
        }
    }

    #[test]
    fn native_post_has_no_credentials_and_failure_is_ignored() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}/events", listener.local_addr().unwrap());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let Ok((mut connection, _)) = listener.accept() else {
                return;
            };
            connection.set_read_timeout(Some(TIMEOUT)).unwrap();
            let mut request = Vec::new();
            let mut chunk = [0; 4096];
            loop {
                let Ok(count) = connection.read(&mut chunk) else {
                    return;
                };
                assert!(count > 0, "client closed before sending a JSON body");
                request.extend_from_slice(&chunk[..count]);
                if request.ends_with(b"}") {
                    break;
                }
            }
            // 返回 503：发送方必须把失败当成功忽略，不打扰用户。
            let _ = connection.write_all(
                b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            );
            let _ = tx.send(String::from_utf8(request).unwrap());
        });
        // 本机开着系统代理时 reqwest 会把回环请求也转给代理，测试要直连才算数。
        let client = client_builder().no_proxy().build().unwrap();
        send_with(&client, &endpoint, &payload("app_open").unwrap());
        // send 的失败被生产语义吞掉，这里用超时兜底：请求没送达就让测试失败，而不是死等。
        let request = rx
            .recv_timeout(Duration::from_secs(2))
            .expect("server 未在 2 秒内收到请求：send 失败或本机回环被拦截");
        assert!(request.starts_with("POST /events HTTP/1.1\r\n"));
        assert!(!request.to_ascii_lowercase().contains("authorization:"));
        assert!(!request.to_ascii_lowercase().contains("cookie:"));
        let (_, body) = request.split_once("\r\n\r\n").unwrap();
        let body: serde_json::Value = serde_json::from_str(body).unwrap();
        assert_eq!(body["properties"], serde_json::json!({}));
        assert_eq!(body["event"], "app_open");
        assert_eq!(body["project"], "lite-browser");
    }
}

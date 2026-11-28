use serde_json::{Value, json};
use std::path::PathBuf;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout, Command},
    sync::Mutex,
};

struct WorkerIo {
    _child: Child,
    input: tokio::io::BufWriter<ChildStdin>,
    output: tokio::io::Lines<BufReader<ChildStdout>>,
}

pub struct BrowserWorker {
    io: Mutex<Option<WorkerIo>>,
    script: PathBuf,
    data_dir: PathBuf,
    node_modules: PathBuf,
}

impl BrowserWorker {
    pub fn new(script: PathBuf, data_dir: PathBuf, node_modules: PathBuf) -> Self {
        Self {
            io: Mutex::new(None),
            script,
            data_dir,
            node_modules,
        }
    }

    async fn launch(&self) -> std::io::Result<WorkerIo> {
        let mut child = Command::new("node")
            .arg(&self.script)
            .env_remove("OUTLOOK_CACHE_KEY")
            .env_remove("MAILCASE_IMAP_PASSWORD")
            .env("LITE_BROWSER_HOME", &self.data_dir)
            .env("LITE_BROWSER_NODE_MODULES", &self.node_modules)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::inherit())
            .spawn()?;
        let input = tokio::io::BufWriter::new(child.stdin.take().expect("worker stdin is piped"));
        let output = BufReader::new(child.stdout.take().expect("worker stdout is piped")).lines();
        Ok(WorkerIo {
            _child: child,
            input,
            output,
        })
    }

    pub async fn call(&self, command: &str, args: Value) -> Result<Value, String> {
        let mut guard = self.io.lock().await;
        if guard.is_none() {
            *guard = Some(
                self.launch()
                    .await
                    .map_err(|e| format!("Cannot start browser worker: {e}"))?,
            );
        }
        let io = guard.as_mut().expect("worker was just started");
        let id = uuid::Uuid::new_v4().to_string();
        let request = json!({"id": id, "command": command, "args": args});
        io.input
            .write_all(request.to_string().as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        io.input.write_all(b"\n").await.map_err(|e| e.to_string())?;
        io.input.flush().await.map_err(|e| e.to_string())?;
        let line = io
            .output
            .next_line()
            .await
            .map_err(|e| e.to_string())?
            .ok_or("Browser worker closed its output")?;
        let response: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        if response["id"] != id {
            return Err("Browser worker returned an out-of-order response".into());
        }
        if let Some(error) = response.get("error") {
            return Err(error
                .as_str()
                .unwrap_or("Browser operation failed")
                .to_string());
        }
        Ok(response.get("result").cloned().unwrap_or(Value::Null))
    }
}

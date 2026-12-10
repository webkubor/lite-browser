use lite_browser::{BoxError, Config, serve};

#[tokio::main]
async fn main() -> Result<(), BoxError> {
    let config = Config::from_env()?;
    serve(config, async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await
}

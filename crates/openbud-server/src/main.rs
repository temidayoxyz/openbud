use openbud_server::start_server;
use std::path::PathBuf;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let http_port: u16 = std::env::var("OPENBUD_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4098);

    let opencode_port: u16 = std::env::var("OPENCODE_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4096);

    let workspace_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let data_dir = std::env::var("OPENBUD_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| workspace_dir.join(".openbud"));

    let (addr, engine) = start_server(data_dir, workspace_dir, http_port, opencode_port).await?;
    tracing::info!("OpenBud local web app running at http://{}", addr);

    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
        tokio::select! {
            result=tokio::signal::ctrl_c()=>result?,
            _=terminate.recv()=>{},
        }
    }
    #[cfg(not(unix))]
    tokio::signal::ctrl_c().await?;
    tracing::info!("Shutting down OpenBud...");
    engine.shutdown();
    Ok(())
}

use std::net::Ipv4Addr;

use tokio::net::TcpListener;

use crate::app::build_local_app;
use crate::config::Config;
use crate::guard::LocalAccess;
use crate::shutdown::signal_received;
use crate::state::AppState;

const SERVICE: &str = "server";

/// Local app: only listens on the loopback interface.
const BIND_ADDRESS: Ipv4Addr = Ipv4Addr::LOCALHOST;

pub async fn serve(config: &Config, state: AppState) -> std::io::Result<()> {
    let listener = TcpListener::bind((BIND_ADDRESS, config.server.port)).await?;
    tracing::info!(service = SERVICE, address = %BIND_ADDRESS, port = config.server.port, "Server listening");

    let access = LocalAccess::new(config.server.port, &config.server.allowed_origin);
    let documents = state.services.documents.clone();
    let shutdown = async move {
        signal_received().await;
        // Off the runtime: it waits until they have cleaned up.
        if let Err(error) = tokio::task::spawn_blocking(move || documents.stop_openings()).await {
            tracing::warn!(service = SERVICE, error = %error, "Cannot cancel the running imports");
        }
    };
    let app = build_local_app(state, config.server.allowed_origin.clone(), access);
    axum::serve(listener, app).with_graceful_shutdown(shutdown).await?;
    tracing::info!(service = SERVICE, "Server stopped");
    Ok(())
}

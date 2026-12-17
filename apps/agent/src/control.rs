use std::fs;
use std::io;
use std::net::TcpListener as StdTcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::routing::post;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tracing::{error, info};
use uuid::Uuid;

pub(crate) const CONTROL_FILE_NAME: &str = "agent-control.json";

#[derive(Debug, Serialize, Deserialize)]
struct ControlEndpoint {
    pid: u32,
    url: String,
    token: String,
    agent_id: String,
}

/// Loopback-only shutdown channel for the Host Agent.
///
/// The endpoint binds an ephemeral loopback port with a per-process bearer token and
/// publishes both in the state directory. A stop request uses the same drain path as an
/// OS shutdown signal, so Windows launchers do not need to force-kill a hidden Agent.
#[derive(Debug)]
pub(crate) struct ControlChannel {
    file: PathBuf,
    task: JoinHandle<()>,
}

#[derive(Clone)]
struct ControlState {
    token: Arc<str>,
    shutdown_tx: watch::Sender<()>,
}

impl ControlChannel {
    pub(crate) fn start(
        state_dir: &Path,
        agent_id: &str,
        shutdown_tx: watch::Sender<()>,
    ) -> io::Result<Self> {
        let listener = StdTcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let listener = tokio::net::TcpListener::from_std(listener)?;
        let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let endpoint = ControlEndpoint {
            pid: std::process::id(),
            url: format!("http://{address}"),
            token: token.clone(),
            agent_id: agent_id.to_owned(),
        };
        let file = state_dir.join(CONTROL_FILE_NAME);
        let bytes = serde_json::to_vec(&endpoint)
            .map_err(|error| io::Error::other(format!("control endpoint is invalid: {error}")))?;
        fs::write(&file, bytes)?;

        let state = ControlState {
            token: Arc::from(token),
            shutdown_tx,
        };
        let task = tokio::spawn(async move {
            let app = Router::new()
                .route("/shutdown", post(handle_shutdown))
                .with_state(state);
            if let Err(error) = axum::serve(listener, app).await {
                error!(%error, "agent control channel stopped");
            }
        });
        info!(address = %address, "agent control channel listening");
        Ok(Self { file, task })
    }
}

impl Drop for ControlChannel {
    fn drop(&mut self) {
        self.task.abort();
        let _ = fs::remove_file(&self.file);
    }
}

async fn handle_shutdown(
    State(state): State<ControlState>,
    headers: HeaderMap,
) -> (StatusCode, Json<serde_json::Value>) {
    let authorized = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .is_some_and(|token| token == state.token.as_ref());
    if !authorized {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({"error": "invalid control token"})),
        );
    }
    let _ = state.shutdown_tx.send(());
    (
        StatusCode::ACCEPTED,
        Json(serde_json::json!({"status": "shutdown_requested"})),
    )
}

use beyond::{agent, api, store};
use std::path::PathBuf;
use std::sync::Arc;

/// The service: SQLite state, the skill graph, and the agent layer.
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive(tracing::Level::INFO.into()),
        )
        .init();

    let db = PathBuf::from(std::env::var("DB_PATH").unwrap_or_else(|_| "beyond.db".to_string()));
    let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".to_string());

    let store = store::Store::open(&db).await?;
    let graph = store.graph().await?;
    tracing::info!("skill graph: {} skills", graph.all().count());

    let app = api::App {
        store: Arc::new(store),
        graph,
        agent: Arc::new(agent::Agent::from_env()),
    };
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!("beyond listening on http://{addr}");
    axum::serve(listener, api::router(app)).await?;
    Ok(())
}

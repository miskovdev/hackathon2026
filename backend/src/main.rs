use beyond::{agent, api, config, store};
use std::path::PathBuf;
use std::sync::Arc;

/// The service: SQLite state, the skill graph, and the agent layer.
/// Configuration comes from `.env` at the repo root, with the process environment
/// overriding it, and defaults that let the service run with nothing set.
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive(tracing::Level::INFO.into()),
        )
        .init();

    let settings = config::Settings::load();
    let db = PathBuf::from(settings.get_with("DB_PATH", "beyond.db"));
    let addr = settings.get_with("BIND_ADDR", "127.0.0.1:8080");

    let store = store::Store::open(&db).await?;
    let graph = store.graph().await?;
    tracing::info!("skill graph: {} skills", graph.all().count());
    tracing::info!(
        "llm: {} (base url from {})",
        if settings.llm_enabled() {
            "enabled"
        } else {
            "graph only"
        },
        settings.source("LLM_BASE_URL")
    );

    let app = api::App {
        store: Arc::new(store),
        graph,
        agent: Arc::new(agent::Agent::from_settings(&settings)),
        settings,
    };
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!("beyond listening on http://{addr}");
    axum::serve(listener, api::router(app)).await?;
    Ok(())
}

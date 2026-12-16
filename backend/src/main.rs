use task_manager::{build_app, config::Config, error::BoxError, state::AppState};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), BoxError> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .init();

    let config = Config::from_env()?;
    let addr = config.bind_addr.clone();
    let state = AppState::connect(config).await?;
    sqlx::migrate!().run(&state.db).await?;

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!("listening on http://{addr}");
    axum::serve(listener, build_app(state)).await?;
    Ok(())
}

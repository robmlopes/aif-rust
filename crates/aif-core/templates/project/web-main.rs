//! Composition root: the only place that names adapters.
#![forbid(unsafe_code)]

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    axum::serve(listener, app::app()).await
}

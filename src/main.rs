mod api;
mod db;
mod decoder;
mod subscriber;
mod writer;

use tokio::sync::mpsc;

use crate::decoder::SwapEvent;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let db_url = std::env::var("DATABASE_URL").expect("DATABASE_URL not set");

    let pool = db::connect(&db_url).await?;
    println!("DB connected");

    let (tx, rx) = mpsc::channel::<SwapEvent>(1000);

    // Spawn writer
    let writer_pool = pool.clone();
    tokio::spawn(async move {
        writer::writer_task(writer_pool, rx).await;
    });

    // Spawn API server
    let api_pool = pool.clone();
    tokio::spawn(async move {
        let app = api::router(api_pool);
        let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
            .await
            .expect("bind failed");
        println!("API listening on http://0.0.0.0:3000");
        axum::serve(listener, app).await.expect("server crashed");
    });

    // Run subscriber inline
    subscriber::run_subscriber_forever(tx).await;

    Ok(())
}

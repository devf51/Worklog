#[tokio::main]
async fn main() {
    dotenvy::from_path("../.env").ok();
    let url = std::env::var("DATABASE_URL").expect("DATABASE_URL");
    let upload_dir = std::env::var("UPLOAD_DIR").unwrap_or("uploads".into());
    std::fs::create_dir_all(&upload_dir).unwrap();
    let st = worklog::AppState { db: worklog::connect(&url).await, upload_dir };
    let l = tokio::net::TcpListener::bind("127.0.0.1:8080").await.unwrap();
    axum::serve(l, worklog::app(st)).await.unwrap();
}

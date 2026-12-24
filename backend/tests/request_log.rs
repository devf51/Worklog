mod common;

use axum::{body::Body, http::Method};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

#[derive(Clone, Default)]
struct Buf(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Buf {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn requests_are_logged_by_route_pattern_without_ids_or_query(pool: PgPool) {
    let buf = Buf::default();
    let writer = buf.clone();
    let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
    let _guard = tracing::subscriber::set_default(subscriber);

    let id = "11111111-2222-3333-4444-555555555555";
    let req = common::req(Method::GET, &format!("/api/versions/{id}/file?inline=secret-query")).body(Body::empty()).unwrap();
    common::test_app(pool).oneshot(req).await.unwrap();

    let log = String::from_utf8(buf.0.lock().unwrap().clone()).unwrap();
    assert!(log.contains("/api/versions/{id}/file") && log.contains("status=401"), "{log}");
    assert!(!log.contains(id) && !log.contains("secret-query"), "{log}");
}

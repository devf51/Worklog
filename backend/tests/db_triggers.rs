use sqlx::PgPool;
use uuid::Uuid;

/// Inserts user + report + one version with the given status; returns version id.
async fn seed(pool: &PgPool, status: &str) -> (Uuid, Uuid) {
    let user = Uuid::new_v4();
    let report = Uuid::new_v4();
    let version = Uuid::new_v4();
    sqlx::query("INSERT INTO users (id,email,name,password_hash,role) VALUES ($1,$2,'n','h','employee')")
        .bind(user).bind(format!("{user}@x.test")).execute(pool).await.unwrap();
    sqlx::query("INSERT INTO reports (id,owner_id) VALUES ($1,$2)")
        .bind(report).bind(user).execute(pool).await.unwrap();
    sqlx::query("INSERT INTO report_versions (id,report_id,version_no,file_name,file_bytes,sha256,status) VALUES ($1,$2,1,'a.pdf','\\x25504446','s',$3)")
        .bind(version).bind(report).bind(status).execute(pool).await.unwrap();
    (version, report)
}

#[sqlx::test(migrations = "./migrations")]
async fn confirmed_version_cannot_be_updated(pool: PgPool) {
    let (v, _) = seed(&pool, "confirmed").await;
    let r = sqlx::query("UPDATE report_versions SET file_name='b.pdf' WHERE id=$1").bind(v).execute(&pool).await;
    assert!(r.is_err());
}

#[sqlx::test(migrations = "./migrations")]
async fn pending_version_only_allows_review_columns(pool: PgPool) {
    let (v, _) = seed(&pool, "pending").await;
    let r = sqlx::query("UPDATE report_versions SET file_bytes='\\x00' WHERE id=$1").bind(v).execute(&pool).await;
    assert!(r.is_err());
    let reviewer: Uuid = sqlx::query_scalar("SELECT owner_id FROM reports LIMIT 1").fetch_one(&pool).await.unwrap();
    sqlx::query("UPDATE report_versions SET status='confirmed', reviewed_by=$2, reviewed_at=now() WHERE id=$1")
        .bind(v).bind(reviewer).execute(&pool).await.unwrap();
}

#[sqlx::test(migrations = "./migrations")]
async fn rejected_and_withdrawn_versions_are_frozen(pool: PgPool) {
    let (v, _) = seed(&pool, "rejected").await;
    let r = sqlx::query("UPDATE report_versions SET status='pending' WHERE id=$1").bind(v).execute(&pool).await;
    assert!(r.is_err());
    let (w, _) = seed(&pool, "withdrawn").await;
    for id in [v, w] {
        assert!(sqlx::query("DELETE FROM report_versions WHERE id=$1").bind(id).execute(&pool).await.is_err());
    }
    let (p, _) = seed(&pool, "pending").await;
    assert!(sqlx::query("DELETE FROM report_versions WHERE id=$1").bind(p).execute(&pool).await.is_err());
}

#[sqlx::test(migrations = "./migrations")]
async fn audit_log_is_append_only(pool: PgPool) {
    sqlx::query("INSERT INTO audit_log (actor_id, action) VALUES ($1,'x')")
        .bind(Uuid::new_v4()).execute(&pool).await.unwrap();
    assert!(sqlx::query("UPDATE audit_log SET action='y'").execute(&pool).await.is_err());
    assert!(sqlx::query("DELETE FROM audit_log").execute(&pool).await.is_err());
}

#[sqlx::test(migrations = "./migrations")]
async fn version_no_unique_per_report(pool: PgPool) {
    let (_, report) = seed(&pool, "pending").await;
    let r = sqlx::query("INSERT INTO report_versions (id,report_id,version_no,file_name,file_bytes,sha256,status) VALUES ($1,$2,1,'a.pdf','\\x25','s','pending')")
        .bind(Uuid::new_v4()).bind(report).execute(&pool).await;
    assert!(r.is_err());
}

#[sqlx::test(migrations = "./migrations")]
async fn file_bytes_are_stored_uncompressed_so_chunks_are_cheap(pool: PgPool) {
    let storage: String = sqlx::query_scalar(
        "SELECT attstorage::text FROM pg_attribute WHERE attrelid = 'report_versions'::regclass AND attname = 'file_bytes'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(storage, "e"); // e = external: out of line, never compressed
}

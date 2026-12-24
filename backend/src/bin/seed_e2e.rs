use worklog_backend::auth::password::hash_password;

const PASSWORD: &str = "e2e-password-123";

/// True only when the database name (last path segment, no query) ends in `_e2e`.
fn is_e2e_db(url: &str) -> bool {
    let name = url.split('?').next().unwrap_or("").rsplit('/').next().unwrap_or("");
    name.ends_with("_e2e")
}

fn die(msg: &str) -> ! {
    eprintln!("{msg}");
    std::process::exit(1)
}

#[tokio::main]
async fn main() {
    let url = std::env::var("DATABASE_URL").unwrap_or_else(|_| die("DATABASE_URL is required"));
    if !is_e2e_db(&url) {
        die("seed_e2e refuses to run: database name must end with _e2e");
    }
    let pool = sqlx::PgPool::connect(&url).await.unwrap_or_else(|e| die(&format!("connect: {e}")));
    sqlx::migrate!("./migrations").run(&pool).await.unwrap_or_else(|e| die(&format!("migrate: {e}")));
    // The no-truncate triggers are lifted for this one transaction; only the owner of the e2e database can.
    let wipe = "BEGIN; \
        ALTER TABLE audit_log DISABLE TRIGGER audit_log_no_truncate; \
        ALTER TABLE report_versions DISABLE TRIGGER report_versions_no_truncate; \
        TRUNCATE audit_log, report_versions, reports, sessions, login_failures, users, departments RESTART IDENTITY CASCADE; \
        ALTER TABLE audit_log ENABLE TRIGGER audit_log_no_truncate; \
        ALTER TABLE report_versions ENABLE TRIGGER report_versions_no_truncate; \
        COMMIT";
    sqlx::raw_sql(wipe).execute(&pool).await.unwrap_or_else(|e| die(&format!("truncate: {e}")));
    let hash = hash_password(PASSWORD);
    let insert = "INSERT INTO users (email, name, password_hash, role, manager_id, must_change_password) \
                  VALUES ($1, $2, $3, $4, (SELECT id FROM users WHERE email = $5), $6)";
    // (email, name, role, manager email, must_change_password); the manager row comes before emp.
    let rows = [
        ("hr@e2e.test", "ฮาร์ อีทูอี", "hr", None, false),
        ("manager@e2e.test", "หัวหน้า อีทูอี", "employee", None, false),
        ("emp@e2e.test", "พนักงาน อีทูอี", "employee", Some("manager@e2e.test"), false),
        ("lonely@e2e.test", "โดดเดี่ยว อีทูอี", "employee", None, false),
        ("temp@e2e.test", "ชั่วคราว อีทูอี", "employee", None, true),
    ];
    for (email, name, role, mgr, must) in rows {
        sqlx::query(insert)
            .bind(email).bind(name).bind(&hash).bind(role).bind(mgr).bind(must)
            .execute(&pool)
            .await
            .unwrap_or_else(|e| die(&format!("insert {email}: {e}")));
    }
    println!("seeded {} users", rows.len());
}

#[cfg(test)]
mod tests {
    use super::is_e2e_db;

    #[test]
    fn guard_accepts_only_e2e_database() {
        assert!(is_e2e_db("postgres://worklog@127.0.0.1:5433/worklog_e2e"));
        assert!(is_e2e_db("postgres://u@h/x_e2e?sslmode=disable"));
        assert!(!is_e2e_db("postgres://worklog@127.0.0.1:5433/worklog"));
        assert!(!is_e2e_db("postgres://worklog@127.0.0.1:5433/worklog?x=_e2e"));
        assert!(!is_e2e_db("worklog_e2e/other"));
    }
}

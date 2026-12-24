use worklog_backend::{directory::{create_user, NewUser}, model::Role};

fn arg(name: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1).cloned())
}

fn die(msg: &str) -> ! {
    eprintln!("{msg}");
    std::process::exit(1)
}

#[tokio::main]
async fn main() {
    let (Some(email), Some(name)) = (arg("--email"), arg("--name")) else {
        die("usage: create_hr --email <email> --name <name>")
    };
    let url = std::env::var("DATABASE_URL").unwrap_or_else(|_| die("DATABASE_URL is required"));
    let pool = sqlx::PgPool::connect(&url).await.unwrap_or_else(|e| die(&format!("connect: {e}")));
    worklog_backend::prepare_schema(&pool, worklog_backend::config::run_migrations_from_env())
        .await
        .unwrap_or_else(|e| die(&format!("schema: {e}")));
    let (exists,): (bool,) = sqlx::query_as("SELECT EXISTS (SELECT 1 FROM users WHERE role = 'hr' AND active)")
        .fetch_one(&pool)
        .await
        .unwrap_or_else(|e| die(&format!("query: {e}")));
    if exists {
        die("an active HR user already exists; refusing to create another");
    }
    // audit_log needs an actor and none exists yet: the nil UUID marks the CLI.
    let nu = NewUser { email, name, role: Role::Hr, department_id: None, manager_id: None };
    match create_user(&pool, uuid::Uuid::nil(), nu).await {
        Ok((_, pw)) => println!("{pw}"),
        Err(e) => die(&format!("failed: {e}")),
    }
}

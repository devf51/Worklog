// ใช้: cargo run --bin manage -- add <username> <password> <name> <employee|hr> [manager_username]
#[tokio::main]
async fn main() {
    dotenvy::from_path("../.env").ok();
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 5 || a[0] != "add" || !["employee", "hr"].contains(&a[4].as_str()) {
        eprintln!("usage: manage add <username> <password> <name> <employee|hr> [manager_username]");
        std::process::exit(2);
    }
    let db = worklog::connect(&std::env::var("DATABASE_URL").expect("DATABASE_URL")).await;
    let r = sqlx::query(
        "INSERT INTO users (username, pw_hash, name, role, manager_id)
         VALUES ($1, $2, $3, $4, (SELECT id FROM users WHERE username = $5))",
    )
    .bind(&a[1]).bind(worklog::hash_password(&a[2])).bind(&a[3]).bind(&a[4]).bind(a.get(5))
    .execute(&db).await;
    match r {
        Ok(_) => println!("added {}", a[1]),
        Err(e) => { eprintln!("failed: {e}"); std::process::exit(1) }
    }
}

use crate::{config::Config, db};

pub async fn run(config: &Config, args: &[String]) -> Result<(), String> {
    let [command, action, username] = args else {
        return Err(usage());
    };
    let enabled = match (command.as_str(), action.as_str()) {
        ("admin", "grant") => true,
        ("admin", "revoke") => false,
        _ => return Err(usage()),
    };
    let pool = db::init_pool(config)
        .await
        .map_err(|err| format!("could not initialize database: {err}"))?;
    let updated = sqlx::query_scalar::<_, String>(
        "UPDATE players SET is_admin = $1 WHERE username = $2::citext RETURNING username::text",
    )
    .bind(enabled)
    .bind(username)
    .fetch_optional(&pool)
    .await
    .map_err(|err| format!("could not update administrator access: {err}"))?;
    let username =
        updated.ok_or("no account with that username; create it through normal signup first")?;
    println!(
        "Administrator access {} for {username}.",
        if enabled { "granted" } else { "revoked" }
    );
    Ok(())
}

fn usage() -> String {
    "Usage: cinder-srv [admin grant <username> | admin revoke <username>]".into()
}

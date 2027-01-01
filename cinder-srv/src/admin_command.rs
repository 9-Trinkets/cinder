use crate::{config::Config, db};

pub async fn run(config: &Config, args: &[String]) -> Result<(), String> {
    let [command, action, username] = args else {
        return Err(usage());
    };
    let (assignment, role, enabled) = match (command.as_str(), action.as_str()) {
        ("admin", "grant") => ("is_admin = true", "Administrator", true),
        ("admin", "revoke") => (
            "is_admin = false, can_inspect_plays = false",
            "Administrator",
            false,
        ),
        ("admin", "grant-inspection") => ("can_inspect_plays = true", "Play inspector", true),
        ("admin", "revoke-inspection") => ("can_inspect_plays = false", "Play inspector", false),
        _ => return Err(usage()),
    };
    let pool = db::init_pool(config)
        .await
        .map_err(|err| format!("could not initialize database: {err}"))?;
    let admin_only = if action == "grant-inspection" {
        " AND is_admin"
    } else {
        ""
    };
    let sql = format!(
        "UPDATE players SET {assignment} WHERE username = $1::citext{admin_only} RETURNING username::text"
    );
    let updated = sqlx::query_scalar::<_, String>(&sql)
        .bind(username)
        .fetch_optional(&pool)
        .await
        .map_err(|err| format!("could not update access: {err}"))?;
    let username = updated.ok_or(if action == "grant-inspection" {
        "no administrator with that username; grant administrator access first"
    } else {
        "no account with that username; create it through normal signup first"
    })?;
    println!(
        "{role} access {} for {username}.",
        if enabled { "granted" } else { "revoked" }
    );
    Ok(())
}

fn usage() -> String {
    "Usage: cinder-srv admin <grant|revoke|grant-inspection|revoke-inspection> <username>".into()
}

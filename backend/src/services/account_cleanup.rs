//! Suppression de comptes : rien de ce qui leur était lié ne doit leur
//! survivre (rôles, tuile, radios, documents, image de profil).

use sqlx::PgConnection;

/// Retire tout ce qui pointe vers ces comptes, avant leur suppression (même
/// transaction). Renvoie les images à effacer du stockage après le commit, et
/// si une tuile a perdu son compte.
pub async fn detach_accounts(
    db: &mut PgConnection,
    user_ids: &[i32],
) -> sqlx::Result<(Vec<String>, bool)> {
    if user_ids.is_empty() {
        return Ok((Vec::new(), false));
    }
    sqlx::query("DELETE FROM user_roles WHERE user_id = ANY($1)")
        .bind(user_ids)
        .execute(&mut *db)
        .await?;
    let unlinked = sqlx::query("UPDATE employees SET account_user_id = NULL, updated_at = now() WHERE account_user_id = ANY($1)")
        .bind(user_ids)
        .execute(&mut *db)
        .await?
        .rows_affected();
    sqlx::query(
        "UPDATE dispatch_radios SET doctor_id = NULL, updated_at = now() WHERE doctor_id = ANY($1)",
    )
    .bind(user_ids)
    .execute(&mut *db)
    .await?;
    sqlx::query(
        "UPDATE document_folders SET created_by_user_id = NULL WHERE created_by_user_id = ANY($1)",
    )
    .bind(user_ids)
    .execute(&mut *db)
    .await?;
    sqlx::query(
        "UPDATE documents SET created_by_user_id = NULL WHERE created_by_user_id = ANY($1)",
    )
    .bind(user_ids)
    .execute(&mut *db)
    .await?;
    sqlx::query(
        "UPDATE documents SET updated_by_user_id = NULL WHERE updated_by_user_id = ANY($1)",
    )
    .bind(user_ids)
    .execute(&mut *db)
    .await?;
    let keys: Vec<String> = sqlx::query_scalar(
        "DELETE FROM user_avatar_objects WHERE user_id = ANY($1) RETURNING object_key",
    )
    .bind(user_ids)
    .fetch_all(&mut *db)
    .await?;
    Ok((keys, unlinked > 0))
}

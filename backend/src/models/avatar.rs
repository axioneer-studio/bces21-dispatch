//! Image de profil d'un compte : la base ne garde que la clé de l'objet S3.

use sqlx::PgExecutor;

pub struct UserAvatar;

impl UserAvatar {
    pub async fn key_of(
        db: impl PgExecutor<'_>,
        user_id: i32,
    ) -> sqlx::Result<Option<String>> {
        sqlx::query_scalar(
            "SELECT object_key FROM user_avatar_objects WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_optional(db)
        .await
    }

    /// Enregistre la nouvelle clé ; renvoie l'ancienne.
    pub async fn upsert(
        db: impl PgExecutor<'_>,
        user_id: i32,
        key: &str,
        content_type: &str,
    ) -> sqlx::Result<Option<String>> {
        sqlx::query_scalar(
            "WITH previous AS (SELECT object_key FROM user_avatar_objects WHERE user_id = $1) \
             , saved AS (INSERT INTO user_avatar_objects (user_id, object_key, content_type, updated_at) \
               VALUES ($1, $2, $3, now()) ON CONFLICT (user_id) DO UPDATE \
               SET object_key = EXCLUDED.object_key, content_type = EXCLUDED.content_type, updated_at = now()) \
             SELECT object_key FROM previous",
        )
        .bind(user_id)
        .bind(key)
        .bind(content_type)
        .fetch_optional(db)
        .await
    }

    /// Retire l'image ; renvoie sa clé s'il y en avait une.
    pub async fn delete(
        db: impl PgExecutor<'_>,
        user_id: i32,
    ) -> sqlx::Result<Option<String>> {
        sqlx::query_scalar(
            "DELETE FROM user_avatar_objects WHERE user_id = $1 RETURNING object_key",
        )
        .bind(user_id)
        .fetch_optional(db)
        .await
    }
}

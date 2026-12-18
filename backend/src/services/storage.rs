//! Stockage compatible S3 (MinIO, AWS S3…) : JSON chiffré du compte de
//! service Google, images (profils, logo, fond) et fichiers des Documents.
//!
//! Les identifiants viennent de l'environnement ; ils ne sont jamais renvoyés
//! par l'API ni journalisés. Les objets sont privés (`ACL=private`), sauf le
//! dossier `images/` que le bucket rend lisible publiquement.

use aws_credential_types::Credentials;
use aws_sdk_s3::Client;
use aws_sdk_s3::config::{BehaviorVersion, Region};
use aws_sdk_s3::error::{ProvideErrorMetadata, SdkError};
use aws_sdk_s3::primitives::ByteStream;
use aws_sdk_s3::types::ObjectCannedAcl;

use super::fernet::Fernet;
use crate::config::Config;

/// Erreur de stockage ; le message est celui de l'ancienne API.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
#[error("{0}")]
pub struct StorageError(pub String);

#[derive(Clone)]
pub struct Storage {
    client: Option<Client>,
    /// Base des adresses publiques (`S3_PUBLIC_URL`, sinon `S3_ENDPOINT`).
    public_base: String,
    bucket: String,
    fernet: Option<Fernet>,
}

fn error_code<E: ProvideErrorMetadata, R>(error: &SdkError<E, R>) -> String {
    match error {
        SdkError::ServiceError(service) => {
            service.err().code().unwrap_or("Unknown").to_owned()
        }
        other => other.to_string(),
    }
}

fn is_not_found<E: ProvideErrorMetadata>(
    error: &SdkError<E, aws_sdk_s3::config::http::HttpResponse>,
) -> bool {
    match error {
        SdkError::ServiceError(service) => {
            matches!(service.err().code(), Some("NoSuchKey" | "404" | "NotFound"))
                || service.raw().status().as_u16() == 404
        }
        _ => false,
    }
}

impl Storage {
    pub fn new(config: &Config) -> Self {
        let configured = !config.s3_endpoint.is_empty()
            && !config.s3_bucket.is_empty()
            && !config.s3_access_key.is_empty()
            && !config.s3_secret_key.is_empty();
        let client = configured.then(|| {
            let credentials = Credentials::new(
                &config.s3_access_key,
                &config.s3_secret_key,
                None,
                None,
                "environment",
            );
            let s3_config = aws_sdk_s3::config::Builder::new()
                .behavior_version(BehaviorVersion::latest())
                .region(Region::new(config.s3_region.clone()))
                .endpoint_url(config.s3_endpoint.clone())
                .credentials_provider(credentials)
                // Services compatibles S3 : adresses « style chemin ».
                .force_path_style(true)
                .build();
            Client::from_conf(s3_config)
        });
        let fernet = match config.google_sa_encryption_key.as_str() {
            "" => None,
            key => match Fernet::new(key) {
                Ok(fernet) => Some(fernet),
                Err(_) => {
                    tracing::error!(
                        "GOOGLE_SA_ENCRYPTION_KEY n'est pas une clé Fernet valide"
                    );
                    None
                }
            },
        };
        Self {
            client,
            public_base: if config.s3_public_url.is_empty() {
                config.s3_endpoint.clone()
            } else {
                config.s3_public_url.clone()
            },
            bucket: config.s3_bucket.clone(),
            fernet,
        }
    }

    pub fn configured(&self) -> bool {
        self.client.is_some()
    }

    pub fn encryption_configured(&self) -> bool {
        self.fernet.is_some()
    }

    fn client(&self) -> Result<&Client, StorageError> {
        self.client.as_ref().ok_or_else(|| {
            StorageError(
                "Stockage S3 non configuré (variables d'environnement manquantes)."
                    .into(),
            )
        })
    }

    fn fernet(&self) -> Result<&Fernet, StorageError> {
        self.fernet.as_ref().ok_or_else(|| {
            StorageError(
                "Clé de chiffrement non configurée (GOOGLE_SA_ENCRYPTION_KEY).".into(),
            )
        })
    }

    /// Adresse publique d'un objet : `endpoint/bucket/clé`.
    pub fn public_url(&self, key: &str) -> String {
        format!("{}/{}/{}", self.public_base.trim_end_matches('/'), self.bucket, key)
    }

    // --- Compte de service Google (chiffré) ---

    pub async fn upload_service_account(
        &self,
        key: &str,
        content: &[u8],
    ) -> Result<String, StorageError> {
        let client = self.client()?;
        let encrypted = self.fernet()?.encrypt(content);
        client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .body(ByteStream::from(encrypted))
            .content_type("application/json")
            .acl(ObjectCannedAcl::Private)
            .send()
            .await
            .map_err(|error| {
                let code = error_code(&error);
                tracing::error!(key, code, "échec S3 upload");
                StorageError(format!("Échec de l'upload vers S3 : {code}"))
            })?;
        tracing::info!(key, "JSON du compte de service envoyé sur S3");
        Ok(key.to_owned())
    }

    pub async fn download_service_account(
        &self,
        key: &str,
    ) -> Result<Vec<u8>, StorageError> {
        let client = self.client()?;
        let fernet = self.fernet()?;
        let response = client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
            .map_err(|error| {
                if is_not_found(&error) {
                    tracing::warn!(key, "JSON du compte de service introuvable sur S3");
                    return StorageError("Aucun compte de service configuré.".into());
                }
                let code = error_code(&error);
                tracing::error!(key, code, "échec S3 download");
                StorageError(format!("Échec du téléchargement depuis S3 : {code}"))
            })?;
        let body = response
            .body
            .collect()
            .await
            .map_err(|error| {
                StorageError(format!("Échec du téléchargement depuis S3 : {error}"))
            })?
            .into_bytes();
        fernet.decrypt(&body).map_err(|_| {
            StorageError("Échec du déchiffrement du compte de service.".into())
        })
    }

    pub async fn delete_service_account(&self, key: &str) -> Result<(), StorageError> {
        self.delete_key(key).await
    }

    // --- Objets bruts ---

    /// Envoie un objet privé tel quel.
    pub async fn put_bytes(
        &self,
        key: &str,
        content: Vec<u8>,
        content_type: &str,
    ) -> Result<(), StorageError> {
        self.put_stream(key, ByteStream::from(content), content_type, None).await
    }

    pub async fn put_stream(
        &self,
        key: &str,
        body: ByteStream,
        content_type: &str,
        content_length: Option<i64>,
    ) -> Result<(), StorageError> {
        let client = self.client()?;
        let mut request = client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .body(body)
            .content_type(content_type)
            .acl(ObjectCannedAcl::Private);
        if let Some(length) = content_length {
            request = request.content_length(length);
        }
        request.send().await.map_err(|error| {
            let code = error_code(&error);
            tracing::error!(key, code, "échec S3 put");
            StorageError(format!("Échec de l'envoi vers S3 : {code}"))
        })?;
        Ok(())
    }

    /// Contenu de l'objet, ou `None` s'il n'existe pas.
    pub async fn get_bytes(&self, key: &str) -> Result<Option<Vec<u8>>, StorageError> {
        match self.get_stream(key).await? {
            None => Ok(None),
            Some(object) => Ok(Some(
                object
                    .body
                    .collect()
                    .await
                    .map_err(|error| {
                        StorageError(format!("Échec de la lecture depuis S3 : {error}"))
                    })?
                    .into_bytes()
                    .to_vec(),
            )),
        }
    }

    /// Objet en flux (téléchargement des Documents), ou `None` s'il n'existe pas.
    pub async fn get_stream(
        &self,
        key: &str,
    ) -> Result<Option<StoredObject>, StorageError> {
        let client = self.client()?;
        match client.get_object().bucket(&self.bucket).key(key).send().await {
            Ok(output) => Ok(Some(StoredObject {
                content_length: output.content_length,
                content_type: output.content_type.clone(),
                body: output.body,
            })),
            Err(error) if is_not_found(&error) => Ok(None),
            Err(error) => {
                let code = error_code(&error);
                tracing::error!(key, code, "échec S3 get");
                Err(StorageError(format!("Échec de la lecture depuis S3 : {code}")))
            }
        }
    }

    pub async fn delete_key(&self, key: &str) -> Result<(), StorageError> {
        let client = self.client()?;
        client.delete_object().bucket(&self.bucket).key(key).send().await.map_err(
            |error| {
                let code = error_code(&error);
                tracing::error!(key, code, "échec S3 delete");
                StorageError(format!("Échec de la suppression depuis S3 : {code}"))
            },
        )?;
        Ok(())
    }

    pub async fn object_exists(&self, key: &str) -> Result<bool, StorageError> {
        let client = self.client()?;
        match client.head_object().bucket(&self.bucket).key(key).send().await {
            Ok(_) => Ok(true),
            Err(error) if is_not_found(&error) => Ok(false),
            Err(error) => {
                let code = error_code(&error);
                tracing::error!(key, code, "échec S3 head_object");
                Err(StorageError(format!("Échec de la vérification S3 : {code}")))
            }
        }
    }
}

/// Objet lu en flux.
pub struct StoredObject {
    pub content_length: Option<i64>,
    pub content_type: Option<String>,
    pub body: ByteStream,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_url_is_path_style() {
        let mut config = Config::for_tests();
        config.s3_endpoint = "https://s3.example.com/".into();
        config.s3_bucket = "bces".into();
        let storage = Storage::new(&config);
        assert!(!storage.configured());
        assert_eq!(
            storage.public_url("images/logos/a.webp"),
            "https://s3.example.com/bces/images/logos/a.webp"
        );
    }

    #[test]
    fn public_url_prefers_the_public_base() {
        let mut config = Config::for_tests();
        config.s3_endpoint = "http://rustfs:9000".into();
        config.s3_public_url = "http://localhost:9000/".into();
        config.s3_bucket = "bces".into();
        assert_eq!(
            Storage::new(&config).public_url("images/a.webp"),
            "http://localhost:9000/bces/images/a.webp"
        );
    }

    #[tokio::test]
    async fn unconfigured_storage_reports_error() {
        let storage = Storage::new(&Config::for_tests());
        let error = storage.get_bytes("x").await.unwrap_err();
        assert_eq!(
            error.0,
            "Stockage S3 non configuré (variables d'environnement manquantes)."
        );
    }
}

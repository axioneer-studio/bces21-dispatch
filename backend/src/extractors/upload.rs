//! Fichiers envoyés en `multipart/form-data` (`UploadFile` de l'ancienne API).

use axum::extract::multipart::Field;
use axum::extract::{FromRequest, Multipart, Request};
use serde_json::Value;

use crate::errors::{AppError, ValidationIssue};

/// Corps `multipart/form-data`. Un autre corps est lu comme un formulaire
/// vide : la lecture du fichier attendu donne alors l'erreur « champ requis »
/// sur son nom, comme FastAPI.
pub struct Form(Option<Multipart>);

impl<S: Send + Sync> FromRequest<S> for Form {
    type Rejection = AppError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        Ok(Form(Multipart::from_request(req, state).await.ok()))
    }
}

impl Form {
    async fn next_field(&mut self) -> Result<Option<Field<'_>>, AppError> {
        match &mut self.0 {
            Some(multipart) => multipart
                .next_field()
                .await
                .map_err(|_| AppError::bad_request("Formulaire illisible.")),
            None => Ok(None),
        }
    }
}

/// Fichier reçu, lu au plus jusqu'à la limite demandée (+1 octet).
#[derive(Debug)]
pub struct UploadedFile {
    pub filename: Option<String>,
    pub content_type: Option<String>,
    pub data: Vec<u8>,
}

/// Erreur pydantic « Field required » sur un champ du formulaire.
pub fn missing_field(name: &str) -> AppError {
    AppError::Validation(vec![ValidationIssue::new(
        "missing",
        vec!["body".into(), name.into()],
        "Field required",
        Value::Null,
    )])
}

async fn read_limited(mut field: Field<'_>, limit: usize) -> Result<Vec<u8>, AppError> {
    let mut data = Vec::new();
    while let Some(chunk) = field
        .chunk()
        .await
        .map_err(|_| AppError::bad_request("Envoi interrompu."))?
    {
        let room = (limit + 1).saturating_sub(data.len());
        data.extend_from_slice(&chunk[..chunk.len().min(room)]);
        if data.len() > limit {
            break;
        }
    }
    Ok(data)
}

impl Form {
    /// Lit les champs : le fichier `file_field` (au plus `limit` + 1 octets) et
    /// les champs texte, renvoyés à part.
    pub async fn read(
        mut self,
        file_field: &str,
        limit: usize,
    ) -> Result<(Option<UploadedFile>, Vec<(String, String)>), AppError> {
        let mut file = None;
        let mut texts = Vec::new();
        while let Some(field) = self.next_field().await? {
            let name = field.name().unwrap_or_default().to_owned();
            if name == file_field && field.file_name().is_some() && file.is_none() {
                let filename = field.file_name().map(str::to_owned);
                let content_type = field.content_type().map(str::to_owned);
                let data = read_limited(field, limit).await?;
                file = Some(UploadedFile {
                    filename,
                    content_type,
                    data,
                });
            } else if field.file_name().is_none() {
                let value = field
                    .text()
                    .await
                    .map_err(|_| AppError::bad_request("Formulaire illisible."))?;
                texts.push((name, value));
            }
        }
        Ok((file, texts))
    }

    /// Plusieurs fichiers `file_field` (au plus `max_files` + 1 lus, chacun au
    /// plus `limit` + 1 octets ; on s'arrête au premier trop lourd) et les
    /// champs texte.
    pub async fn read_many(
        mut self,
        file_field: &str,
        limit: usize,
        max_files: usize,
    ) -> Result<(Vec<UploadedFile>, Vec<(String, String)>), AppError> {
        let mut files = Vec::new();
        let mut texts = Vec::new();
        while let Some(field) = self.next_field().await? {
            let name = field.name().unwrap_or_default().to_owned();
            if name == file_field && field.file_name().is_some() {
                let filename = field.file_name().map(str::to_owned);
                let content_type = field.content_type().map(str::to_owned);
                let data = read_limited(field, limit).await?;
                let too_big = data.len() > limit;
                files.push(UploadedFile {
                    filename,
                    content_type,
                    data,
                });
                if too_big || files.len() > max_files {
                    break;
                }
            } else if field.file_name().is_none() {
                let value = field
                    .text()
                    .await
                    .map_err(|_| AppError::bad_request("Formulaire illisible."))?;
                texts.push((name, value));
            }
        }
        Ok((files, texts))
    }

    /// Le fichier obligatoire `file_field`.
    pub async fn file(self, file_field: &str, limit: usize) -> Result<UploadedFile, AppError> {
        self.read(file_field, limit)
            .await?
            .0
            .ok_or_else(|| missing_field(file_field))
    }
}

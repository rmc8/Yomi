//! Delivery target abstraction for Standard.site publications and Mochott profiles.
//!
//! Frontend payloads identify a target by publication URI (plus the optional Mochott mirror
//! checkbox). This module resolves that into a [`DeliveryTarget`] once and dispatches
//! publish/update/delete per target, keeping collection and mirror rules out of Tauri commands.

use crate::auth::AuthClient;
use crate::auth::PublishDocumentInput;
use crate::auth::PublishDocumentResult;
use crate::db::Database;
use crate::error::AppError;

/// Resolved destination for an article write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeliveryTarget {
    /// Standard.site publication destination, optionally also mirrored to `site.mochott.article`.
    Standard {
        publication_uri: Option<String>,
        mirror_mochott: bool,
        /// True when the publication is hosted on Mochott, so the mirror shares the document rkey.
        mochott_host: bool,
    },
    /// Mochott profile-only destination: writes `site.mochott.article` directly.
    MochottProfile,
}

impl DeliveryTarget {
    /// Resolves the target from a publication URI and optional mirror request.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if cached publications cannot be read.
    pub fn resolve(
        db: &Database,
        author_did: &str,
        site_uri: Option<&str>,
        mirror_mochott: bool,
    ) -> Result<Self, AppError> {
        if site_uri == Some(crate::auth::PDS_ONLY_SITE_URI) {
            return Ok(Self::Standard {
                publication_uri: None,
                mirror_mochott: false,
                mochott_host: false,
            });
        }
        if site_uri.is_some_and(is_mochott_profile_uri) {
            return Ok(Self::MochottProfile);
        }
        let mochott_host = match site_uri {
            Some(uri) => db
                .list_publications(author_did)?
                .into_iter()
                .any(|publication| publication.uri == uri && is_mochott_host(&publication.url)),
            None => false,
        };
        Ok(Self::Standard {
            publication_uri: site_uri.map(str::to_string),
            mirror_mochott: mirror_mochott || mochott_host,
            mochott_host,
        })
    }

    /// Resolves how an existing document URI should be updated or deleted.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if cached publications cannot be read.
    pub fn for_document(
        db: &Database,
        author_did: &str,
        document_uri: &str,
        site_uri: Option<&str>,
        mirror_mochott: bool,
    ) -> Result<Self, AppError> {
        if is_mochott_article_uri(document_uri) {
            return Ok(Self::MochottProfile);
        }
        let resolved_site = site_uri
            .map(str::to_string)
            .or_else(|| db.get_document(document_uri).ok().map(|doc| doc.site_ref));
        Self::resolve(db, author_did, resolved_site.as_deref(), mirror_mochott)
    }

    /// Publishes a new article to this delivery target.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if PDS writes or local mirror bookkeeping fail.
    pub async fn publish(
        self,
        auth: &AuthClient,
        db: &Database,
        input: &PublishDocumentInput,
    ) -> Result<PublishDocumentResult, AppError> {
        match self {
            Self::MochottProfile => {
                let created_at = scheduled_created_at(input);
                crate::auth::publish_mochott_article(auth, input, &created_at).await
            }
            Self::Standard {
                mirror_mochott: false,
                ..
            } => crate::auth::publish_document(auth, input).await,
            Self::Standard {
                mirror_mochott: true,
                mochott_host,
                ..
            } => {
                let mut result = crate::auth::publish_document(auth, input).await?;
                let created_at = scheduled_created_at(input);
                let mirror = if mochott_host {
                    if let Some(mirror_uri) = mochott_mirror_uri_for_document(auth, &result.uri) {
                        if let Ok(res) =
                            crate::auth::update_mochott_mirror(auth, &mirror_uri, input).await
                        {
                            Ok(Some(res))
                        } else {
                            crate::auth::publish_mochott_mirror(auth, input, &created_at).await
                        }
                    } else {
                        crate::auth::publish_mochott_mirror(auth, input, &created_at).await
                    }
                } else {
                    crate::auth::publish_mochott_mirror(auth, input, &created_at).await
                };
                if let Ok(Some(mirror)) = mirror {
                    db.set_setting(&mochott_mirror_key(&result.uri), &mirror.uri)?;
                    result.mochott_uri = Some(mirror.uri);
                }
                Ok(result)
            }
        }
    }

    /// Updates an existing article through this delivery target.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if PDS writes or local mirror bookkeeping fail.
    pub async fn update(
        self,
        auth: &AuthClient,
        db: &Database,
        document_uri: &str,
        input: &PublishDocumentInput,
    ) -> Result<PublishDocumentResult, AppError> {
        match self {
            Self::MochottProfile => {
                crate::auth::update_mochott_mirror(auth, document_uri, input).await
            }
            Self::Standard {
                mirror_mochott,
                mochott_host,
                ..
            } => {
                let mut result = crate::auth::update_document(auth, document_uri, input).await?;
                let key = mochott_mirror_key(document_uri);
                let existing_mirror = db.get_setting(&key)?;
                if mirror_mochott {
                    let mirror_target = existing_mirror
                        .clone()
                        .filter(|uri| !uri.is_empty())
                        .or_else(|| {
                            if mochott_host {
                                mochott_mirror_uri_for_document(auth, document_uri)
                            } else {
                                None
                            }
                        });
                    if let Some(mirror_uri) = mirror_target {
                        if let Ok(mirror) =
                            crate::auth::update_mochott_mirror(auth, &mirror_uri, input).await
                        {
                            if mochott_host {
                                db.set_setting(&key, &mirror.uri)?;
                            }
                            result.mochott_uri = Some(mirror.uri);
                        }
                    } else {
                        let created_at = scheduled_created_at(input);
                        if let Ok(Some(mirror)) =
                            crate::auth::publish_mochott_mirror(auth, input, &created_at).await
                        {
                            db.set_setting(&key, &mirror.uri)?;
                            result.mochott_uri = Some(mirror.uri);
                        }
                    }
                } else if let Some(mirror_uri) = existing_mirror.as_deref() {
                    if crate::auth::delete_mochott_mirror(auth, mirror_uri)
                        .await
                        .is_ok()
                    {
                        db.set_setting(&key, "")?;
                    }
                }
                Ok(result)
            }
        }
    }

    /// Deletes an article through this delivery target, including any mirror record.
    ///
    /// # Errors
    ///
    /// Returns [`AppError`] if the PDS rejects the deletion.
    pub async fn delete(
        self,
        auth: &AuthClient,
        db: &Database,
        document_uri: &str,
    ) -> Result<(), AppError> {
        match self {
            Self::MochottProfile => crate::auth::delete_mochott_mirror(auth, document_uri).await,
            Self::Standard { mochott_host, .. } => {
                crate::auth::delete_document(auth, document_uri).await?;
                let key = mochott_mirror_key(document_uri);
                if let Some(mirror_uri) = db.get_setting(&key)?.filter(|uri| !uri.is_empty()) {
                    let _ = crate::auth::delete_mochott_mirror(auth, &mirror_uri).await;
                    let _ = db.set_setting(&key, "");
                } else if mochott_host {
                    if let Some(mirror_uri) = mochott_mirror_uri_for_document(auth, document_uri) {
                        let _ = crate::auth::delete_mochott_mirror(auth, &mirror_uri).await;
                    }
                }
                Ok(())
            }
        }
    }
}

/// Key used in SQLite settings to map a Standard document URI to its Mochott mirror URI.
#[must_use]
pub fn mochott_mirror_key(document_uri: &str) -> String {
    format!("mochott_mirror:{document_uri}")
}

fn scheduled_created_at(input: &PublishDocumentInput) -> String {
    input
        .scheduled_at
        .as_deref()
        .and_then(|s| crate::auth::normalize_public_timestamp(s).ok().flatten())
        .unwrap_or_else(|| chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
}

fn is_mochott_profile_uri(uri: &str) -> bool {
    uri.starts_with("at://") && uri.contains("/site.mochott.profile/")
}

fn is_mochott_article_uri(uri: &str) -> bool {
    uri.starts_with("at://") && uri.contains("/site.mochott.article/")
}

fn is_mochott_host(url: &str) -> bool {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .is_some_and(|host| {
            let host = host.to_ascii_lowercase();
            host == "mochott.site" || host.ends_with(".mochott.site")
        })
}

fn mochott_mirror_uri_for_document(auth: &AuthClient, document_uri: &str) -> Option<String> {
    let rkey = document_uri.rsplit('/').next().filter(|s| !s.is_empty())?;
    Some(format!("at://{}/site.mochott.article/{rkey}", auth.did()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atproto::RemotePublication;

    #[test]
    fn resolve_marks_mochott_host_publications_and_profile_uris() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        db.upsert_publication(&RemotePublication {
            uri: "at://did:plc:test/site.standard.publication/pub".to_string(),
            author_did: "did:plc:test".to_string(),
            url: "https://mochott.site/k.rmc-8.com".to_string(),
            name: "K".to_string(),
            description: None,
            show_in_discover: Some(true),
        })?;
        let target = DeliveryTarget::resolve(
            &db,
            "did:plc:test",
            Some("at://did:plc:test/site.standard.publication/pub"),
            false,
        )?;
        assert_eq!(
            target,
            DeliveryTarget::Standard {
                publication_uri: Some(
                    "at://did:plc:test/site.standard.publication/pub".to_string()
                ),
                mirror_mochott: true,
                mochott_host: true,
            }
        );
        assert_eq!(
            DeliveryTarget::resolve(
                &db,
                "did:plc:test",
                Some("at://did:plc:test/site.mochott.profile/self"),
                false,
            )?,
            DeliveryTarget::MochottProfile
        );
        Ok(())
    }

    #[test]
    fn resolve_maps_pds_only_to_standard_without_mirror() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        let target = DeliveryTarget::resolve(
            &db,
            "did:plc:test",
            Some(crate::auth::PDS_ONLY_SITE_URI),
            true,
        )?;
        assert_eq!(
            target,
            DeliveryTarget::Standard {
                publication_uri: None,
                mirror_mochott: false,
                mochott_host: false,
            }
        );
        Ok(())
    }

    #[test]
    fn resolve_keeps_standard_hosts_separate_from_mochott_model() -> Result<(), AppError> {
        let db = Database::open_in_memory()?;
        db.upsert_publication(&RemotePublication {
            uri: "at://did:plc:test/site.standard.publication/pub".to_string(),
            author_did: "did:plc:test".to_string(),
            url: "https://rmc-8.com".to_string(),
            name: "Scriptone".to_string(),
            description: None,
            show_in_discover: Some(true),
        })?;
        let target = DeliveryTarget::resolve(
            &db,
            "did:plc:test",
            Some("at://did:plc:test/site.standard.publication/pub"),
            true,
        )?;
        assert_eq!(
            target,
            DeliveryTarget::Standard {
                publication_uri: Some(
                    "at://did:plc:test/site.standard.publication/pub".to_string()
                ),
                mirror_mochott: true,
                mochott_host: false,
            }
        );
        Ok(())
    }
}

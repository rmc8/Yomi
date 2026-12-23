use chrono::DateTime;
use serde::{Deserialize, Serialize};

use crate::error::AppError;

/// Collection NSID for Yomi reading-state records.
pub const READING_COLLECTION: &str = "app.yomi.reading";
/// Collection NSID for Yomi image-retention companion records.
pub const IMAGE_COLLECTION: &str = "app.yomi.image";
/// Maximum normalized scroll position in basis points (`100.00%`).
pub const SCROLL_BPS_MAX: i64 = 10_000;

fn reading_type() -> String {
    READING_COLLECTION.to_string()
}

fn image_type() -> String {
    IMAGE_COLLECTION.to_string()
}

fn is_at_record_uri(uri: &str) -> bool {
    let Some(rest) = uri.strip_prefix("at://") else {
        return false;
    };
    let mut parts = rest.split('/');
    let Some(authority) = parts.next().filter(|part| !part.is_empty()) else {
        return false;
    };
    let Some(collection) = parts.next().filter(|part| !part.is_empty()) else {
        return false;
    };
    let Some(rkey) = parts.next().filter(|part| !part.is_empty()) else {
        return false;
    };
    parts.next().is_none()
        && (authority.starts_with("did:") || collection.contains('.'))
        && !rkey.is_empty()
}

/// Converts a normalized `0.0..=1.0` scroll position into basis points.
#[must_use]
pub fn scroll_to_bps(position: f64) -> i64 {
    if !position.is_finite() {
        return 0;
    }
    (position.clamp(0.0, 1.0) * SCROLL_BPS_MAX as f64).round() as i64
}

/// Converts basis points back into a normalized `0.0..=1.0` scroll position.
#[must_use]
pub fn bps_to_scroll(bps: i64) -> f64 {
    bps.clamp(0, SCROLL_BPS_MAX) as f64 / SCROLL_BPS_MAX as f64
}

/// Reads the scroll position from a record value, accepting the legacy float `scroll`
/// field for records written before `scrollBps` existed.
#[must_use]
pub fn reading_scroll_from_value(value: &serde_json::Value) -> Option<f64> {
    if let Some(bps) = value.get("scrollBps").and_then(serde_json::Value::as_i64) {
        return Some(bps_to_scroll(bps));
    }
    value
        .get("scroll")
        .and_then(serde_json::Value::as_f64)
        .map(|position| position.clamp(0.0, 1.0))
}

/// Record value for `app.yomi.reading`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadingRecord {
    #[serde(rename = "$type", default = "reading_type")]
    pub record_type: String,
    pub document: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bookmarked: Option<bool>,
    #[serde(rename = "scrollBps", skip_serializing_if = "Option::is_none")]
    pub scroll_bps: Option<i64>,
    #[serde(rename = "updatedAt")]
    pub updated_at: String,
}

impl ReadingRecord {
    #[must_use]
    pub fn new(
        document: String,
        read: Option<bool>,
        bookmarked: Option<bool>,
        scroll_bps: Option<i64>,
        updated_at: String,
    ) -> Self {
        Self {
            record_type: READING_COLLECTION.to_string(),
            document,
            read,
            bookmarked,
            scroll_bps,
            updated_at,
        }
    }

    /// Validates the record against the `app.yomi.reading` lexicon constraints.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::InvalidInput`] if any field violates the lexicon.
    pub fn validate(&self) -> Result<(), AppError> {
        if self.record_type != READING_COLLECTION {
            return Err(AppError::InvalidInput(format!(
                "unexpected $type for reading record: {}",
                self.record_type
            )));
        }
        if !is_at_record_uri(&self.document) {
            return Err(AppError::InvalidInput(format!(
                "invalid document AT-URI: {}",
                self.document
            )));
        }
        if let Some(bps) = self.scroll_bps {
            if !(0..=SCROLL_BPS_MAX).contains(&bps) {
                return Err(AppError::InvalidInput(format!(
                    "scrollBps out of range: {bps}"
                )));
            }
        }
        DateTime::parse_from_rfc3339(&self.updated_at).map_err(|_| {
            AppError::InvalidInput(format!("invalid updatedAt datetime: {}", self.updated_at))
        })?;
        Ok(())
    }
}

/// Record value for `app.yomi.image`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageRecord {
    #[serde(rename = "$type", default = "image_type")]
    pub record_type: String,
    pub image: serde_json::Value,
    #[serde(rename = "createdAt")]
    pub created_at: String,
}

impl ImageRecord {
    #[must_use]
    pub fn new(image: serde_json::Value, created_at: String) -> Self {
        Self {
            record_type: IMAGE_COLLECTION.to_string(),
            image,
            created_at,
        }
    }

    /// Validates the record against the `app.yomi.image` lexicon constraints.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::InvalidInput`] if the blob reference or timestamp violates the lexicon.
    pub fn validate(&self) -> Result<(), AppError> {
        if self.record_type != IMAGE_COLLECTION {
            return Err(AppError::InvalidInput(format!(
                "unexpected $type for image record: {}",
                self.record_type
            )));
        }
        let blob = self
            .image
            .as_object()
            .ok_or_else(|| AppError::InvalidInput("image must be a blob object".to_string()))?;
        if let Some(kind) = blob.get("$type") {
            if kind.as_str() != Some("blob") {
                return Err(AppError::InvalidInput(
                    "image blob $type must be 'blob'".to_string(),
                ));
            }
        }
        let cid = blob
            .get("ref")
            .and_then(|value| value.get("$link"))
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.is_empty());
        if cid.is_none() {
            return Err(AppError::InvalidInput(
                "image blob is missing ref.$link".to_string(),
            ));
        }
        let mime = blob
            .get("mimeType")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if !mime.starts_with("image/") {
            return Err(AppError::InvalidInput(format!(
                "image blob mimeType must be image/*: {mime}"
            )));
        }
        let size = blob
            .get("size")
            .and_then(serde_json::Value::as_u64)
            .ok_or_else(|| AppError::InvalidInput("image blob is missing size".to_string()))?;
        if size == 0 || size > 5 * 1024 * 1024 {
            return Err(AppError::InvalidInput(format!(
                "image blob size out of range: {size}"
            )));
        }
        DateTime::parse_from_rfc3339(&self.created_at).map_err(|_| {
            AppError::InvalidInput(format!("invalid createdAt datetime: {}", self.created_at))
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_lexicon_matches_record_fields() {
        let doc: serde_json::Value =
            serde_json::from_str(include_str!("../../lexicons/app.yomi.reading.json"))
                .expect("valid lexicon json");
        assert_eq!(doc["id"], READING_COLLECTION);
        let record = &doc["defs"]["main"]["record"];
        assert_eq!(record["required"], serde_json::json!(["document", "updatedAt"]));
        let mut keys: Vec<&str> = record["properties"]
            .as_object()
            .expect("properties")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            vec!["bookmarked", "document", "read", "scrollBps", "updatedAt"]
        );
        assert_eq!(record["properties"]["scrollBps"]["type"], "integer");
        assert_eq!(record["properties"]["scrollBps"]["minimum"], 0);
        assert_eq!(record["properties"]["scrollBps"]["maximum"], 10_000);
    }

    #[test]
    fn image_lexicon_matches_record_fields() {
        let doc: serde_json::Value =
            serde_json::from_str(include_str!("../../lexicons/app.yomi.image.json"))
                .expect("valid lexicon json");
        assert_eq!(doc["id"], IMAGE_COLLECTION);
        let record = &doc["defs"]["main"]["record"];
        assert_eq!(record["required"], serde_json::json!(["image", "createdAt"]));
        let mut keys: Vec<&str> = record["properties"]
            .as_object()
            .expect("properties")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, vec!["createdAt", "image"]);
    }

    #[test]
    fn scroll_basis_points_round_trip() {
        assert_eq!(scroll_to_bps(0.0), 0);
        assert_eq!(scroll_to_bps(0.425), 4_250);
        assert_eq!(scroll_to_bps(1.0), 10_000);
        assert_eq!(scroll_to_bps(2.0), 10_000);
        assert_eq!(scroll_to_bps(f64::NAN), 0);
        assert!((bps_to_scroll(4_250) - 0.425).abs() < f64::EPSILON);
        assert_eq!(bps_to_scroll(-5), 0.0);
        assert_eq!(bps_to_scroll(20_000), 1.0);
    }

    #[test]
    fn reading_record_validation() {
        let valid = ReadingRecord::new(
            "at://did:plc:abc123/site.standard.document/rkey".to_string(),
            Some(true),
            Some(false),
            Some(4_250),
            "2026-12-24T00:00:00.000Z".to_string(),
        );
        assert!(valid.validate().is_ok());

        let mut invalid_scroll = valid.clone();
        invalid_scroll.scroll_bps = Some(10_001);
        assert!(invalid_scroll.validate().is_err());

        let mut invalid_uri = valid.clone();
        invalid_uri.document = "https://example.com".to_string();
        assert!(invalid_uri.validate().is_err());

        let mut invalid_time = valid;
        invalid_time.updated_at = "yesterday".to_string();
        assert!(invalid_time.validate().is_err());
    }

    #[test]
    fn image_record_validation() {
        let valid = ImageRecord::new(
            serde_json::json!({
                "$type": "blob",
                "ref": { "$link": "bafkreiexample" },
                "mimeType": "image/png",
                "size": 1024
            }),
            "2026-12-24T00:00:00.000Z".to_string(),
        );
        assert!(valid.validate().is_ok());

        let mut bad_mime = valid.clone();
        bad_mime.image["mimeType"] = serde_json::json!("text/plain");
        assert!(bad_mime.validate().is_err());

        let mut too_big = valid.clone();
        too_big.image["size"] = serde_json::json!(5 * 1024 * 1024 + 1);
        assert!(too_big.validate().is_err());

        let mut missing_cid = valid;
        missing_cid.image = serde_json::json!({});
        assert!(missing_cid.validate().is_err());
    }

    #[test]
    fn scroll_reads_legacy_float_field() {
        let legacy = serde_json::json!({ "scroll": 0.25 });
        assert_eq!(reading_scroll_from_value(&legacy), Some(0.25));
        let current = serde_json::json!({ "scrollBps": 2_500 });
        assert_eq!(reading_scroll_from_value(&current), Some(0.25));
        assert_eq!(reading_scroll_from_value(&serde_json::json!({})), None);
    }
}

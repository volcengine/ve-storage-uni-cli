//! V2 Favorite API request/response models and strict contract validation.
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::client::{Error, HasResponseInfo, Result};
use super::endpoint::validate_component;
use super::types::ResponseInfo;

pub const MAX_FAVORITE_NAME_CHARS: usize = 100;
pub const MAX_FAVORITE_MARKER_BYTES: usize = 4096;
const FAVORITE_PATH_FORBIDDEN_CHARS: &str = "<>:\"\\|?*";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct ModifyFavoriteInput {
    pub space_id: String,
    pub path: String,
}

impl ModifyFavoriteInput {
    pub fn validate(&self) -> Result<()> {
        validate_component(&self.space_id, "SpaceId")?;
        validate_favorite_path(&self.path)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct SearchFavoritesInput {
    pub space_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marker: Option<String>,
}

impl SearchFavoritesInput {
    pub fn validate(&self) -> Result<()> {
        validate_component(&self.space_id, "SpaceId")?;
        if let Some(query) = self.query.as_deref() {
            if query.chars().any(char::is_control) {
                return Err(Error::Client(
                    "--name must not contain control characters".into(),
                ));
            }
            if query.trim().chars().count() > MAX_FAVORITE_NAME_CHARS {
                return Err(Error::Client(format!(
                    "--name must be at most {MAX_FAVORITE_NAME_CHARS} Unicode characters after trimming"
                )));
            }
        }
        if let Some(limit) = self.limit {
            if !(1..=100).contains(&limit) {
                return Err(Error::Client("--limit must be between 1 and 100".into()));
            }
        }
        if let Some(marker) = self.marker.as_deref() {
            if marker.trim().is_empty()
                || marker.len() > MAX_FAVORITE_MARKER_BYTES
                || marker.chars().any(char::is_control)
            {
                return Err(Error::Client(format!(
                    "--marker must be a nonempty opaque token of at most {MAX_FAVORITE_MARKER_BYTES} bytes without control characters"
                )));
            }
        }
        Ok(())
    }
}

/// Public favorite search result item. Preserves any future server fields in `extra`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct FavoriteItem {
    pub instance_id: String,
    pub space_id: String,
    pub path: String,
    pub name: String,
    #[serde(rename = "Type")]
    pub item_type: String,
    pub content_type: String,
    pub updated_at: String,
    pub size: i64,
    #[serde(rename = "ETag")]
    pub etag: String,
    pub starred: bool,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SearchFavoritesOutput {
    pub items: Vec<FavoriteItem>,
    pub next_marker: String,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
    #[serde(skip)]
    pub response_info: ResponseInfo,
}

impl SearchFavoritesOutput {
    /// Fail closed if the server returns malformed public favorite items.
    pub fn validate_public_contract(&self) -> Result<()> {
        for (idx, item) in self.items.iter().enumerate() {
            if item.path.is_empty() || item.path.starts_with('/') {
                return Err(Error::InvalidResponse(format!(
                    "favorite search item[{idx}] has invalid Path {:?}",
                    item.path
                )));
            }
            if item.size < 0 {
                return Err(Error::InvalidResponse(format!(
                    "favorite search item[{idx}] has negative Size {}",
                    item.size
                )));
            }
            if !item.starred {
                return Err(Error::InvalidResponse(format!(
                    "favorite search item[{idx}] must have Starred=true"
                )));
            }
            match item.item_type.as_str() {
                "file" if !item.path.ends_with('/') => {}
                "folder" if item.path.ends_with('/') => {}
                other => {
                    return Err(Error::InvalidResponse(format!(
                        "favorite search item[{idx}] has inconsistent Type={other:?} and Path={:?}",
                        item.path
                    )));
                }
            }
        }
        Ok(())
    }
}

impl HasResponseInfo for SearchFavoritesOutput {
    fn set_response_info(&mut self, info: ResponseInfo) {
        self.response_info = info;
    }
}

/// Validate a Favorite target relative path (file without trailing '/', folder ending with '/').
pub(crate) fn validate_favorite_path(path: &str) -> Result<()> {
    if path.is_empty() {
        return Err(Error::Client(
            "target path must be a nonempty relative path".into(),
        ));
    }
    if path.starts_with('/') {
        return Err(Error::Client(
            "target path must be relative without a leading '/'".into(),
        ));
    }
    if path
        .chars()
        .any(|c| c.is_control() || FAVORITE_PATH_FORBIDDEN_CHARS.contains(c))
    {
        return Err(Error::Client(
            "target path must not contain control characters or any of <>:\"\\|?*".into(),
        ));
    }
    let trimmed = path.strip_suffix('/').unwrap_or(path);
    if trimmed.is_empty() {
        return Err(Error::Client(
            "target path must reference a file or folder, not the Space root".into(),
        ));
    }
    if trimmed
        .split('/')
        .any(|segment| segment.is_empty() || matches!(segment, "." | ".."))
    {
        return Err(Error::Client(
            "target path must not contain empty, '.' or '..' segments".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn favorite_path_validation_accepts_files_and_folders() {
        assert!(validate_favorite_path("docs/report.pdf").is_ok());
        assert!(validate_favorite_path("docs/sub/").is_ok());
        assert!(validate_favorite_path("single.txt").is_ok());
        assert!(validate_favorite_path("folder/").is_ok());
        assert!(validate_favorite_path("中文 目录/报告.txt").is_ok());
    }

    #[test]
    fn favorite_path_validation_rejects_invalid_paths() {
        for invalid in [
            "",
            "/",
            "/docs/report.pdf",
            "docs//report.pdf",
            "docs/sub//",
            "./report.pdf",
            "../report.pdf",
            "docs/./report.pdf",
            "docs/../report.pdf",
            "docs\\report.pdf",
            "docs/a<b.txt",
            "docs/a>b.txt",
            "docs/a:b.txt",
            "docs/a\"b.txt",
            "docs/a|b.txt",
            "docs/a?b.txt",
            "docs/a*b.txt",
            "docs/a\0b.txt",
            "docs/bad\nname.txt",
        ] {
            assert!(
                validate_favorite_path(invalid).is_err(),
                "expected invalid path to fail: {invalid:?}"
            );
        }
    }

    #[test]
    fn search_input_counts_unicode_chars_not_utf8_bytes() {
        let hundred_hanzi = "藏".repeat(100);
        let ok_input = SearchFavoritesInput {
            space_id: "space1".into(),
            query: Some(hundred_hanzi),
            limit: Some(50),
            marker: Some("opaque-marker".into()),
        };
        assert!(ok_input.validate().is_ok());

        let too_long = SearchFavoritesInput {
            space_id: "space1".into(),
            query: Some("藏".repeat(101)),
            limit: None,
            marker: None,
        };
        assert!(too_long.validate().is_err());
    }

    #[test]
    fn search_input_validates_limit_and_marker() {
        assert!(SearchFavoritesInput {
            space_id: "space1".into(),
            query: None,
            limit: Some(0),
            marker: None,
        }
        .validate()
        .is_err());
        assert!(SearchFavoritesInput {
            space_id: "space1".into(),
            query: None,
            limit: Some(101),
            marker: None,
        }
        .validate()
        .is_err());
        assert!(SearchFavoritesInput {
            space_id: "space1".into(),
            query: None,
            limit: None,
            marker: Some("   ".into()),
        }
        .validate()
        .is_err());
        assert!(SearchFavoritesInput {
            space_id: "space1".into(),
            query: None,
            limit: None,
            marker: Some("x".repeat(MAX_FAVORITE_MARKER_BYTES + 1)),
        }
        .validate()
        .is_err());
        assert!(SearchFavoritesInput {
            space_id: "space1".into(),
            query: None,
            limit: None,
            marker: Some("x".repeat(MAX_FAVORITE_MARKER_BYTES)),
        }
        .validate()
        .is_ok());
    }

    #[test]
    fn search_input_omits_unset_optional_fields_in_json() {
        let encoded = serde_json::to_string(&SearchFavoritesInput {
            space_id: "space1".into(),
            query: None,
            limit: None,
            marker: None,
        })
        .unwrap();
        assert_eq!(encoded, r#"{"SpaceId":"space1"}"#);
    }

    #[test]
    fn search_output_preserves_extra_fields() {
        let raw = r#"{"Items":[{"InstanceId":"inst1","SpaceId":"space1","Path":"docs/a.txt","Name":"a.txt","Type":"file","ContentType":"text/plain","UpdatedAt":"2026-12-08T12:00:00.000Z","Size":12,"ETag":"\"e1\"","Starred":true,"FutureField":"keep"}],"NextMarker":"m1","FutureTop":42}"#;
        let parsed: SearchFavoritesOutput = serde_json::from_str(raw).unwrap();
        parsed.validate_public_contract().unwrap();
        assert_eq!(parsed.items.len(), 1);
        assert_eq!(parsed.items[0].path, "docs/a.txt");
        assert_eq!(parsed.items[0].item_type, "file");
        assert_eq!(parsed.items[0].etag, "\"e1\"");
        assert!(parsed.items[0].starred);
        assert_eq!(parsed.items[0].extra["FutureField"], "keep");
        assert_eq!(parsed.next_marker, "m1");
        assert_eq!(parsed.extra["FutureTop"], 42);
    }

    #[test]
    fn search_output_rejects_missing_required_fields_and_invalid_invariants() {
        for malformed in [
            r#"{"NextMarker":""}"#,
            r#"{"Items":[]}"#,
            r#"{"Items":[{"InstanceId":"inst1","SpaceId":"space1","Name":"a.txt","Type":"file","ContentType":"text/plain","UpdatedAt":"2026-12-08T12:00:00.000Z","Size":1,"ETag":"\"e\"","Starred":true}],"NextMarker":""}"#,
            r#"{"Items":[{"InstanceId":"inst1","SpaceId":"space1","Path":"a.txt","Name":"a.txt","ContentType":"text/plain","UpdatedAt":"2026-12-08T12:00:00.000Z","Size":1,"ETag":"\"e\"","Starred":true}],"NextMarker":""}"#,
            r#"{"Items":[{"InstanceId":"inst1","SpaceId":"space1","Path":"a.txt","Name":"a.txt","Type":"file","ContentType":"text/plain","UpdatedAt":"2026-12-08T12:00:00.000Z","Size":1,"ETag":"\"e\""}],"NextMarker":""}"#,
        ] {
            assert!(
                serde_json::from_str::<SearchFavoritesOutput>(malformed).is_err(),
                "expected deserialization failure for {malformed}"
            );
        }

        for broken in [
            r#"{"Items":[{"InstanceId":"inst1","SpaceId":"space1","Path":"a.txt","Name":"a.txt","Type":"file","ContentType":"text/plain","UpdatedAt":"2026-12-08T12:00:00.000Z","Size":-1,"ETag":"\"e\"","Starred":true}],"NextMarker":""}"#,
            r#"{"Items":[{"InstanceId":"inst1","SpaceId":"space1","Path":"a.txt","Name":"a.txt","Type":"file","ContentType":"text/plain","UpdatedAt":"2026-12-08T12:00:00.000Z","Size":1,"ETag":"\"e\"","Starred":false}],"NextMarker":""}"#,
            r#"{"Items":[{"InstanceId":"inst1","SpaceId":"space1","Path":"docs","Name":"docs","Type":"folder","ContentType":"","UpdatedAt":"2026-12-08T12:00:00.000Z","Size":0,"ETag":"","Starred":true}],"NextMarker":""}"#,
            r#"{"Items":[{"InstanceId":"inst1","SpaceId":"space1","Path":"docs/","Name":"docs","Type":"file","ContentType":"text/plain","UpdatedAt":"2026-12-08T12:00:00.000Z","Size":1,"ETag":"\"e\"","Starred":true}],"NextMarker":""}"#,
        ] {
            let parsed: SearchFavoritesOutput = serde_json::from_str(broken).unwrap();
            assert!(
                parsed.validate_public_contract().is_err(),
                "expected invariant violation for {broken}"
            );
        }
    }
}

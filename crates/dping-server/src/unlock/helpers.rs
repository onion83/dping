use dping::proto::UnlockItem;
use super::UnlockStatus;

/// Build a quick UnlockItem
pub fn item(name: &str, status: UnlockStatus, region: &str, info: &str) -> UnlockItem {
    UnlockItem {
        name: name.to_string(),
        status: status.as_str().to_string(),
        region: region.to_string(),
        info: info.to_string(),
    }
}

/// Extract a quoted value after a marker string: `"key":"value"` -> value
pub fn extract_quoted(body: &str, marker: &str) -> Option<String> {
    let start = body.find(marker)? + marker.len();
    let rest = &body[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

/// Extract Cloudflare cdn-cgi/trace `loc=XX` value
pub fn extract_cf_loc(body: &str) -> Option<String> {
    let marker = "loc=";
    let start = body.find(marker)? + marker.len();
    let rest = &body[start..];
    let end = rest.find('\n')?;
    Some(rest[..end].trim().to_string())
}

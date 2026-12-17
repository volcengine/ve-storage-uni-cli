//! Shared instance business-subdomain endpoint routing helpers for V2 APIs.
use super::client::{Error, Result};

const INSTANCE_SUBDOMAIN_BASE_HOSTS: [&str; 2] = ["idsapi.volces.com", "idsapi-boe.volces.com"];

pub(crate) fn validate_component(value: &str, label: &str) -> Result<()> {
    if value.is_empty()
        || matches!(value, "." | "..")
        || value
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || "/\\%?#:@".contains(c))
    {
        return Err(Error::Client(format!(
            "{label} must be a nonempty ID path segment"
        )));
    }
    Ok(())
}

/// Resolve the instance-subdomain origin for V2 business endpoints.
///
/// Maps standard prod (`idsapi.volces.com`) and BOE (`idsapi-boe.volces.com`)
/// root hosts to `<instance>.<base>`, preserving scheme and port. Rejects
/// standard hosts already bound to a different Instance ID. Custom endpoints
/// are kept unchanged while OAuth instance scope validation still enforces
/// instance identity on every request.
pub(crate) fn instance_business_endpoint(endpoint: &str, instance: &str) -> Result<String> {
    validate_component(instance, "InstanceId")?;
    let mut url = reqwest::Url::parse(endpoint)
        .map_err(|_| Error::Client("invalid instance resource endpoint".into()))?;
    let host = url.host_str().unwrap_or_default().to_string();
    for base in INSTANCE_SUBDOMAIN_BASE_HOSTS {
        if host.eq_ignore_ascii_case(base) {
            url.set_host(Some(&format!("{instance}.{base}")))
                .map_err(|_| Error::Client("invalid instance resource host".into()))?;
            return Ok(url.to_string().trim_end_matches('/').to_string());
        }
        let suffix = format!(".{base}");
        if host.len() > suffix.len()
            && host[host.len() - suffix.len()..].eq_ignore_ascii_case(&suffix)
        {
            let configured_instance = &host[..host.len() - suffix.len()];
            if configured_instance != instance {
                return Err(Error::Client(
                    "endpoint belongs to a different Instance".into(),
                ));
            }
            return Ok(url.to_string().trim_end_matches('/').to_string());
        }
    }
    Ok(url.to_string().trim_end_matches('/').to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_business_endpoint_maps_prod_and_boe_hosts() {
        assert_eq!(
            instance_business_endpoint("https://idsapi.volces.com", "inst-1").unwrap(),
            "https://inst-1.idsapi.volces.com"
        );
        assert_eq!(
            instance_business_endpoint("https://inst-1.idsapi.volces.com", "inst-1").unwrap(),
            "https://inst-1.idsapi.volces.com"
        );
        assert!(instance_business_endpoint("https://other.idsapi.volces.com", "inst-1").is_err());

        assert_eq!(
            instance_business_endpoint("https://idsapi-boe.volces.com", "inst-1").unwrap(),
            "https://inst-1.idsapi-boe.volces.com"
        );
        assert_eq!(
            instance_business_endpoint("http://idsapi-boe.volces.com:8443/", "inst-1").unwrap(),
            "http://inst-1.idsapi-boe.volces.com:8443"
        );
        assert_eq!(
            instance_business_endpoint("https://inst-1.idsapi-boe.volces.com:443", "inst-1")
                .unwrap(),
            "https://inst-1.idsapi-boe.volces.com"
        );
        assert!(
            instance_business_endpoint("https://other.idsapi-boe.volces.com", "inst-1").is_err()
        );
    }

    #[test]
    fn instance_business_endpoint_preserves_custom_hosts() {
        assert_eq!(
            instance_business_endpoint("http://127.0.0.1:9000/", "inst-1").unwrap(),
            "http://127.0.0.1:9000"
        );
        assert_eq!(
            instance_business_endpoint("https://ids.internal.example:8080/api/", "inst-1").unwrap(),
            "https://ids.internal.example:8080/api"
        );
    }
}

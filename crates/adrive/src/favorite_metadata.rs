//! Favorite command discovery, Describe metadata, and MCP typed argument validation.
use crate::domain::favorite::{MAX_FAVORITE_MARKER_BYTES, MAX_FAVORITE_NAME_CHARS};
use crate::registry::{find_capability, CapabilityRow, RegistryParameter};
use serde_json::{json, Value};

const TARGET_MODIFY: RegistryParameter = RegistryParameter {
    name: "target",
    required: false,
    description: "ADrive file or folder URI (adrive://instance/space/path; folders end with '/'); conflicts with explicit selectors",
};
const TARGET_SEARCH: RegistryParameter = RegistryParameter {
    name: "target",
    required: false,
    description: "ADrive Space root URI (adrive://instance/space or adrive://instance/space/); conflicts with explicit selectors",
};
const INSTANCE: RegistryParameter = RegistryParameter {
    name: "instance",
    required: false,
    description: "Instance ID; required with explicit selectors",
};
const SPACE: RegistryParameter = RegistryParameter {
    name: "space",
    required: false,
    description: "Space ID; required with explicit selectors",
};
const PATH: RegistryParameter = RegistryParameter {
    name: "path",
    required: false,
    description: "Relative path inside the Space (no leading '/'; folders must end with '/')",
};

pub(crate) const CAPABILITIES: &[CapabilityRow] = &[
    CapabilityRow {
        command: "ve-adrive favorite add",
        description: "Add a file or folder to the current user's favorites",
        domain: "favorite",
        group: "favorite",
        layer: "low-level",
        risk_level: "low",
        destructive: false,
        supports_force: false,
        supports_dry_run: true,
        api_actions: &["AddFavorite"],
        parameters: &[TARGET_MODIFY, INSTANCE, SPACE, PATH],
        examples: &[
            "ve-adrive-cli favorite add adrive://instance-id/space-id/docs/report.pdf --output json",
        ],
    },
    CapabilityRow {
        command: "ve-adrive favorite remove",
        description: "Remove a file or folder from the current user's favorites",
        domain: "favorite",
        group: "favorite",
        layer: "low-level",
        risk_level: "low",
        destructive: false,
        supports_force: false,
        supports_dry_run: true,
        api_actions: &["RemoveFavorite"],
        parameters: &[TARGET_MODIFY, INSTANCE, SPACE, PATH],
        examples: &[
            "ve-adrive-cli favorite remove adrive://instance-id/space-id/docs/report.pdf --output json",
        ],
    },
    CapabilityRow {
        command: "ve-adrive favorite search",
        description: "Search or list the current user's favorites in one Space",
        domain: "favorite",
        group: "favorite",
        layer: "low-level",
        risk_level: "low",
        destructive: false,
        supports_force: false,
        supports_dry_run: true,
        api_actions: &["SearchFavorites"],
        parameters: &[
            TARGET_SEARCH,
            INSTANCE,
            SPACE,
            RegistryParameter {
                name: "name",
                required: false,
                description: "Optional name substring filter; at most 100 Unicode characters after trimming",
            },
            RegistryParameter {
                name: "limit",
                required: false,
                description: "Maximum returned favorites per page, 1 through 100 (omit for server default 50)",
            },
            RegistryParameter {
                name: "marker",
                required: false,
                description: "Opaque pagination marker returned by a previous search, passed back unchanged",
            },
        ],
        examples: &[
            "ve-adrive-cli favorite search adrive://instance-id/space-id --name report --limit 20 --output json",
        ],
    },
];

pub fn parameter_schema(name: &str) -> Value {
    match name {
        "limit" => json!({"type":"integer","minimum":1,"maximum":100}),
        "name" => json!({"type":"string"}),
        "marker" => json!({"type":"string","minLength":1,"maxLength":MAX_FAVORITE_MARKER_BYTES}),
        _ => json!({"type":"string","minLength":1}),
    }
}

pub fn describe(command: &str) -> Option<Value> {
    if command == "ve-adrive favorite" {
        return Some(json!({
            "command": command,
            "kind": "command_group",
            "layer": "low-level",
            "description": "Manage and search user favorites",
            "supports_describe": true,
            "supports_help": true,
            "subcommands": CAPABILITIES
                .iter()
                .map(|row| json!({"name": row.command.rsplit(' ').next(), "description": row.description}))
                .collect::<Vec<_>>()
        }));
    }
    if !command.starts_with("ve-adrive favorite ") {
        return None;
    }
    let row = find_capability(command)?;
    let is_search = command == "ve-adrive favorite search";
    let semantics = if is_search {
        vec![crate::cli::favorite::FAVORITE_SEARCH_HELP]
    } else {
        vec![crate::cli::favorite::FAVORITE_MODIFY_HELP]
    };
    let output_schema = if is_search {
        json!({
            "type": "object",
            "required": ["items", "next_marker"],
            "properties": {
                "items": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "InstanceId": {"type": "string"},
                            "SpaceId": {"type": "string"},
                            "Path": {"type": "string"},
                            "Name": {"type": "string"},
                            "Type": {"type": "string"},
                            "ContentType": {"type": "string"},
                            "UpdatedAt": {"type": "string"},
                            "Size": {"type": "integer"},
                            "ETag": {"type": "string"},
                            "Starred": {"type": "boolean"}
                        }
                    }
                },
                "next_marker": {"type": "string"},
                "request_id": {"type": "string"}
            }
        })
    } else {
        json!({
            "type": "object",
            "required": ["operation", "instance_id", "space_id", "path", "status"],
            "properties": {
                "operation": {"type": "string"},
                "instance_id": {"type": "string"},
                "space_id": {"type": "string"},
                "path": {"type": "string"},
                "status": {"type": "string"},
                "request_id": {"type": "string"}
            }
        })
    };
    Some(json!({
        "command": command,
        "layer": row.layer,
        "description": row.description,
        "risk_level": row.risk_level,
        "supports_dry_run": true,
        "supports_pipe": true,
        "destructive": false,
        "supports_force": false,
        "parameters": row.parameters.iter().map(|p| json!({
            "name": p.name,
            "required": p.required,
            "description": p.description,
            "location": if p.name == "target" { "positional" } else { "flag" },
            "schema": parameter_schema(p.name)
        })).collect::<Vec<_>>(),
        "semantics": semantics,
        "low_level_apis": row.api_actions,
        "wraps_apis": row.api_actions,
        "examples": row.examples,
        "output_schema": output_schema,
        "side_effects": if is_search {
            json!(["oauth_token_refresh"])
        } else {
            json!(["oauth_token_refresh", "favorite_link_mutation"])
        },
        "resource_mutations": !is_search,
        "authentication": "oauth"
    }))
}

pub(crate) fn validate_mcp_arguments(
    command: &str,
    arguments: &serde_json::Map<String, Value>,
) -> Result<(), tos_core::agent::error::CliError> {
    use crate::cli::favorite::{FavoriteAction, ModifyFavoriteArgs, SearchFavoritesArgs};
    use tos_core::agent::error::CliError;
    let row = find_capability(command)
        .ok_or_else(|| CliError::ValidationError("unknown Favorite command".into()))?;
    for parameter in row.parameters {
        let Some(value) = arguments.get(parameter.name) else {
            continue;
        };
        let valid = match parameter.name {
            "limit" => value.as_u64().is_some_and(|n| (1..=100).contains(&n)),
            "name" => value.as_str().is_some_and(|s| {
                !s.chars().any(char::is_control)
                    && s.trim().chars().count() <= MAX_FAVORITE_NAME_CHARS
            }),
            "marker" => value.as_str().is_some_and(|s| {
                !s.trim().is_empty()
                    && s.len() <= MAX_FAVORITE_MARKER_BYTES
                    && !s.chars().any(char::is_control)
            }),
            "target" | "path" | "instance" | "space" => value.as_str().is_some(),
            _ => value.as_str().is_some_and(|s| !s.trim().is_empty()),
        };
        if !valid {
            return Err(CliError::ValidationError(format!(
                "invalid typed Favorite MCP argument: {}",
                parameter.name
            )));
        }
    }
    if let Some(auth_mode) = arguments.get("auth_mode") {
        if auth_mode.as_str() != Some("oauth") {
            return Err(CliError::ValidationError(
                "Favorite commands require --auth-mode oauth; AK/SK and Unified authentication are not supported".into(),
            ));
        }
    }
    if arguments
        .get("describe")
        .and_then(Value::as_bool)
        .unwrap_or(false)
        && !arguments.contains_key("target")
        && !["instance", "space", "path"]
            .iter()
            .any(|key| arguments.contains_key(*key))
    {
        return Ok(());
    }
    let has_target = arguments.contains_key("target");
    let explicit_keys: &[&str] = if command == "ve-adrive favorite search" {
        &["instance", "space"]
    } else {
        &["instance", "space", "path"]
    };
    let has_any_explicit = explicit_keys.iter().any(|key| arguments.contains_key(*key));
    if has_target && has_any_explicit {
        return Err(CliError::ValidationError(
            "Favorite target conflicts with explicit selectors".into(),
        ));
    }
    if !has_target {
        for required_key in explicit_keys {
            if !arguments.contains_key(*required_key) {
                return Err(CliError::ValidationError(format!(
                    "Favorite MCP call requires either target or explicit {required_key}"
                )));
            }
        }
    }
    let string = |key: &str| {
        arguments
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    let action = match command {
        "ve-adrive favorite add" => FavoriteAction::Add(ModifyFavoriteArgs {
            target: string("target"),
            instance: string("instance"),
            space: string("space"),
            path: string("path"),
        }),
        "ve-adrive favorite remove" => FavoriteAction::Remove(ModifyFavoriteArgs {
            target: string("target"),
            instance: string("instance"),
            space: string("space"),
            path: string("path"),
        }),
        "ve-adrive favorite search" => FavoriteAction::Search(SearchFavoritesArgs {
            target: string("target"),
            instance: string("instance"),
            space: string("space"),
            name: string("name"),
            limit: arguments
                .get("limit")
                .and_then(Value::as_u64)
                .map(|n| n as u32),
            marker: string("marker"),
        }),
        _ => return Err(CliError::ValidationError("unknown Favorite command".into())),
    };
    crate::handler::favorite::prepare(&action)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_validation_enforces_target_and_explicit_selector_xor() {
        let valid_uri = serde_json::from_value::<serde_json::Map<String, Value>>(json!({
            "target": "adrive://inst1/space1/docs/report.pdf"
        }))
        .unwrap();
        assert!(validate_mcp_arguments("ve-adrive favorite add", &valid_uri).is_ok());

        let valid_explicit = serde_json::from_value::<serde_json::Map<String, Value>>(json!({
            "instance": "inst1",
            "space": "space1",
            "path": "docs/"
        }))
        .unwrap();
        assert!(validate_mcp_arguments("ve-adrive favorite remove", &valid_explicit).is_ok());

        let conflict = serde_json::from_value::<serde_json::Map<String, Value>>(json!({
            "target": "adrive://inst1/space1/docs/",
            "space": "space1"
        }))
        .unwrap();
        assert!(validate_mcp_arguments("ve-adrive favorite add", &conflict).is_err());

        let missing_path = serde_json::from_value::<serde_json::Map<String, Value>>(json!({
            "instance": "inst1",
            "space": "space1"
        }))
        .unwrap();
        assert!(validate_mcp_arguments("ve-adrive favorite add", &missing_path).is_err());
        assert!(validate_mcp_arguments("ve-adrive favorite search", &missing_path).is_ok());

        // Matches CLI --dry-run prepare validation and OAuth-only constraint
        let space_root = serde_json::from_value::<serde_json::Map<String, Value>>(json!({
            "target": "adrive://inst1/space1/"
        }))
        .unwrap();
        assert!(validate_mcp_arguments("ve-adrive favorite add", &space_root).is_err());
        assert!(validate_mcp_arguments("ve-adrive favorite remove", &space_root).is_err());
        assert!(validate_mcp_arguments("ve-adrive favorite search", &space_root).is_ok());

        let search_subdir = serde_json::from_value::<serde_json::Map<String, Value>>(json!({
            "target": "adrive://inst1/space1/docs/"
        }))
        .unwrap();
        assert!(validate_mcp_arguments("ve-adrive favorite search", &search_subdir).is_err());

        let aksk = serde_json::from_value::<serde_json::Map<String, Value>>(json!({
            "target": "adrive://inst1/space1",
            "auth_mode": "aksk"
        }))
        .unwrap();
        assert!(validate_mcp_arguments("ve-adrive favorite search", &aksk).is_err());

        let oauth_padded_100 = serde_json::from_value::<serde_json::Map<String, Value>>(json!({
            "target": "adrive://inst1/space1",
            "auth_mode": "oauth",
            "name": format!(" {} ", "中".repeat(100))
        }))
        .unwrap();
        assert!(validate_mcp_arguments("ve-adrive favorite search", &oauth_padded_100).is_ok());

        let over_100 = serde_json::from_value::<serde_json::Map<String, Value>>(json!({
            "target": "adrive://inst1/space1",
            "name": "中".repeat(101)
        }))
        .unwrap();
        assert!(validate_mcp_arguments("ve-adrive favorite search", &over_100).is_err());
    }

    #[test]
    fn favorite_discovery_uses_low_level_for_group_and_leaf_contracts() {
        assert_eq!(describe("ve-adrive favorite").unwrap()["layer"], "low-level");
        assert!(parameter_schema("name").get("maxLength").is_none());
        for row in CAPABILITIES {
            assert_eq!(row.layer, "low-level");
            assert_eq!(describe(row.command).unwrap()["layer"], row.layer);
            assert_eq!(
                crate::registry::business_domain(row.command),
                "adrive-favorite"
            );
        }
    }
}

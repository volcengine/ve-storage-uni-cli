//! Execute canonical V2 Favorite commands; --describe and --dry-run stay strictly offline.
use super::common::{
    build_adrive_runtime, map_ids_error, output_result, parse_adrive_uri, resolve_auth_mode,
};
use crate::cli::{favorite::*, ADriveAuthArgs};
use crate::domain::auth::AuthMode;
use crate::domain::endpoint::{instance_business_endpoint, validate_component};
use crate::domain::favorite::{ModifyFavoriteInput, SearchFavoritesInput};
use serde::Serialize;
use serde_json::json;
use tos_core::agent::{
    envelope::{Envelope, PaginationInfo},
    error::CliError,
    global_args::GlobalArgs,
};

pub async fn handle_favorite_command(
    global: &GlobalArgs,
    auth: &ADriveAuthArgs,
    group: &FavoriteCommand,
) -> Result<i32, CliError> {
    let command = group
        .action
        .as_ref()
        .map(|action| format!("ve-adrive favorite {}", action.name()))
        .unwrap_or_else(|| "ve-adrive favorite".into());
    if global.describe {
        output_result(
            global,
            &Envelope::success(&command, crate::favorite_metadata::describe(&command)),
        )?;
        return Ok(0);
    }
    let Some(action) = &group.action else {
        use clap::CommandFactory;
        #[derive(clap::Parser)]
        struct Help {
            #[command(flatten)]
            favorite: FavoriteCommand,
        }
        Help::command().name("ve-adrive-cli favorite").print_help()?;
        println!();
        return Ok(0);
    };
    let (instance, input) = prepare(action)?;
    let mode = if global.dry_run {
        auth.auth_mode.unwrap_or(AuthMode::Oauth)
    } else {
        resolve_auth_mode(global, auth.auth_mode)?.mode
    };
    if mode != AuthMode::Oauth {
        return Err(CliError::ValidationError(
            "Favorite commands require --auth-mode oauth".into(),
        ));
    }
    if global.dry_run {
        let endpoint = global
            .endpoint
            .as_deref()
            .map(|endpoint| instance_business_endpoint(endpoint, &instance))
            .transpose()
            .map_err(map_ids_error)?;
        output_result(
            global,
            &Envelope::success(
                &command,
                json!({
                    "dry_run": true,
                    "execution_status": "planned_not_executed",
                    "method": "POST",
                    "path": format!("/v2/favorite/{}", action.name()),
                    "instance_id": instance,
                    "endpoint_routing": "instance_subdomain",
                    "endpoint": endpoint,
                    "body": input,
                    "authentication": "oauth",
                    "network_requests": 0
                }),
            ),
        )?;
        return Ok(0);
    }
    let runtime = build_adrive_runtime(global, Some(mode))?;
    match &input {
        PreparedFavoriteRequest::Add(req) => {
            let info = runtime
                .client
                .add_favorite(&instance, req)
                .await
                .map_err(map_ids_error)?;
            output_result(
                global,
                &Envelope::success(
                    command,
                    json!({
                        "operation": "add",
                        "instance_id": instance,
                        "space_id": req.space_id,
                        "path": req.path,
                        "status": "succeeded",
                        "request_id": info.request_id,
                    }),
                ),
            )?;
        }
        PreparedFavoriteRequest::Remove(req) => {
            let info = runtime
                .client
                .remove_favorite(&instance, req)
                .await
                .map_err(map_ids_error)?;
            output_result(
                global,
                &Envelope::success(
                    command,
                    json!({
                        "operation": "remove",
                        "instance_id": instance,
                        "space_id": req.space_id,
                        "path": req.path,
                        "status": "succeeded",
                        "request_id": info.request_id,
                    }),
                ),
            )?;
        }
        PreparedFavoriteRequest::Search(req) => {
            let out = runtime
                .client
                .search_favorites(&instance, req)
                .await
                .map_err(map_ids_error)?;
            let total = out.items.len() as u64;
            let pagination = PaginationInfo {
                next_token: None,
                next_marker: (!out.next_marker.is_empty()).then(|| out.next_marker.clone()),
                total_returned: total,
            };
            output_result(
                global,
                &Envelope::success(
                    command,
                    json!({
                        "items": out.items,
                        "next_marker": out.next_marker,
                        "request_id": out.response_info.request_id,
                    }),
                )
                .with_pagination(pagination),
            )?;
        }
    }
    Ok(0)
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(crate) enum PreparedFavoriteRequest {
    Add(ModifyFavoriteInput),
    Remove(ModifyFavoriteInput),
    Search(SearchFavoritesInput),
}

pub(crate) fn prepare(action: &FavoriteAction) -> Result<(String, PreparedFavoriteRequest), CliError> {
    match action {
        FavoriteAction::Add(args) => {
            let (instance, input) = prepare_modify(args)?;
            Ok((instance, PreparedFavoriteRequest::Add(input)))
        }
        FavoriteAction::Remove(args) => {
            let (instance, input) = prepare_modify(args)?;
            Ok((instance, PreparedFavoriteRequest::Remove(input)))
        }
        FavoriteAction::Search(args) => {
            let (instance, input) = prepare_search(args)?;
            Ok((instance, PreparedFavoriteRequest::Search(input)))
        }
    }
}

fn prepare_modify(args: &ModifyFavoriteArgs) -> Result<(String, ModifyFavoriteInput), CliError> {
    let (instance, space, path) = if let Some(uri) = args.target.as_deref() {
        if uri.contains(['?', '#', '\\']) {
            return Err(CliError::ValidationError(
                "encode reserved URI characters or use explicit --instance/--space/--path selectors"
                    .into(),
            ));
        }
        let parsed = parse_adrive_uri(uri, false)?;
        let decoded_path =
            crate::domain::share_url::decode_component(&parsed.path, false).map_err(|_| {
                CliError::ValidationError("invalid percent-encoding in Favorite target".into())
            })?;
        (parsed.instance, parsed.space, decoded_path)
    } else {
        let instance = args.instance.as_deref().ok_or_else(|| {
            CliError::ValidationError(
                "missing target: provide adrive://instance/space/path or --instance/--space/--path"
                    .into(),
            )
        })?;
        let space = args.space.as_deref().ok_or_else(|| {
            CliError::ValidationError("missing --space: required with --instance".into())
        })?;
        let path = args.path.as_deref().ok_or_else(|| {
            CliError::ValidationError("missing --path: required with --instance/--space".into())
        })?;
        (instance.to_string(), space.to_string(), path.to_string())
    };
    validate_component(&instance, "InstanceId").map_err(map_ids_error)?;
    let input = ModifyFavoriteInput {
        space_id: space,
        path,
    };
    input.validate().map_err(map_ids_error)?;
    Ok((instance, input))
}

fn prepare_search(args: &SearchFavoritesArgs) -> Result<(String, SearchFavoritesInput), CliError> {
    let (instance, space) = if let Some(uri) = args.target.as_deref() {
        if uri.contains(['?', '#', '\\']) {
            return Err(CliError::ValidationError(
                "encode reserved URI characters or use explicit --instance/--space selectors"
                    .into(),
            ));
        }
        let parsed = parse_adrive_uri(uri, false)?;
        if !parsed.path.is_empty() {
            return Err(CliError::ValidationError(
                "Favorite search target must reference a Space root (adrive://instance/space or adrive://instance/space/), not a file or subfolder path".into(),
            ));
        }
        (parsed.instance, parsed.space)
    } else {
        let instance = args.instance.as_deref().ok_or_else(|| {
            CliError::ValidationError(
                "missing target: provide adrive://instance/space or --instance/--space".into(),
            )
        })?;
        let space = args.space.as_deref().ok_or_else(|| {
            CliError::ValidationError("missing --space: required with --instance".into())
        })?;
        (instance.to_string(), space.to_string())
    };
    validate_component(&instance, "InstanceId").map_err(map_ids_error)?;
    let query = match args.name.as_deref() {
        Some(raw) => {
            if raw.chars().any(char::is_control) {
                return Err(CliError::ValidationError(
                    "--name must not contain control characters".into(),
                ));
            }
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        None => None,
    };
    let input = SearchFavoritesInput {
        space_id: space,
        query,
        limit: args.limit,
        marker: args.marker.clone(),
    };
    input.validate().map_err(map_ids_error)?;
    Ok((instance, input))
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[derive(Parser)]
    struct TestCli {
        #[command(flatten)]
        favorite: FavoriteCommand,
    }

    fn parse_and_prepare(arguments: &[&str]) -> Result<(String, PreparedFavoriteRequest), CliError> {
        let command =
            TestCli::try_parse_from(std::iter::once("test").chain(arguments.iter().copied()))
                .map_err(|error| CliError::ValidationError(error.to_string()))?;
        prepare(command.favorite.action.as_ref().unwrap())
    }

    #[test]
    fn favorite_add_preserves_folder_trailing_slash_in_uri_and_flags() {
        let (inst, req) = parse_and_prepare(&["add", "adrive://inst1/space1/docs/sub/"]).unwrap();
        assert_eq!(inst, "inst1");
        assert_eq!(
            serde_json::to_value(req).unwrap(),
            json!({"SpaceId": "space1", "Path": "docs/sub/"})
        );

        let (inst, req) = parse_and_prepare(&[
            "remove",
            "--instance",
            "inst1",
            "--space",
            "space1",
            "--path",
            "docs/sub/",
        ])
        .unwrap();
        assert_eq!(inst, "inst1");
        assert_eq!(
            serde_json::to_value(req).unwrap(),
            json!({"SpaceId": "space1", "Path": "docs/sub/"})
        );
    }

    #[test]
    fn favorite_add_decodes_uri_percent_encoding_and_rejects_root() {
        let (_, req) =
            parse_and_prepare(&["add", "adrive://inst1/space1/docs/my%20report.pdf"]).unwrap();
        assert_eq!(
            serde_json::to_value(req).unwrap(),
            json!({"SpaceId": "space1", "Path": "docs/my report.pdf"})
        );
        assert!(parse_and_prepare(&["add", "adrive://inst1/space1/"]).is_err());
        assert!(parse_and_prepare(&["add", "adrive://inst1/space1"]).is_err());
        // Reject IDS V2 forbidden path chars both via explicit --path and percent-encoded URI.
        for bad_args in [
            vec!["add", "--instance", "inst1", "--space", "space1", "--path", "docs/a:b.txt"],
            vec!["add", "--instance", "inst1", "--space", "space1", "--path", "docs/a*b.txt"],
            vec!["add", "--instance", "inst1", "--space", "space1", "--path", "docs/a?b.txt"],
            vec!["add", "adrive://inst1/space1/docs/a%3Ab.txt"],
            vec!["add", "adrive://inst1/space1/docs/a%3Fb.txt"],
            vec!["add", "adrive://inst1/space1/docs/a%2Ab.txt"],
        ] {
            assert!(
                parse_and_prepare(&bad_args).is_err(),
                "expected forbidden char rejection for {bad_args:?}"
            );
        }
    }

    #[test]
    fn favorite_search_accepts_space_root_and_omits_unset_fields() {
        let (inst, req) = parse_and_prepare(&["search", "adrive://inst1/space1/"]).unwrap();
        assert_eq!(inst, "inst1");
        assert_eq!(serde_json::to_value(req).unwrap(), json!({"SpaceId": "space1"}));

        let (_, req) = parse_and_prepare(&[
            "search",
            "--instance",
            "inst1",
            "--space",
            "space1",
            "--name",
            "  report  ",
            "--limit",
            "20",
            "--marker",
            " opaque-1 ",
        ])
        .unwrap();
        assert_eq!(
            serde_json::to_value(req).unwrap(),
            json!({"SpaceId": "space1", "Query": "report", "Limit": 20, "Marker": " opaque-1 "})
        );

        // Blank --name lists all by omitting Query.
        let (_, req) = parse_and_prepare(&[
            "search",
            "adrive://inst1/space1",
            "--name",
            "   ",
        ])
        .unwrap();
        assert_eq!(serde_json::to_value(req).unwrap(), json!({"SpaceId": "space1"}));

        // Search URI must not carry a file or folder path.
        assert!(parse_and_prepare(&["search", "adrive://inst1/space1/docs/"]).is_err());
    }
}

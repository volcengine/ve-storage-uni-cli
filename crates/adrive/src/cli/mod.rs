/*
 * Copyright (c) 2025 Beijing Volcano Engine Technology Co., Ltd.
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */

pub mod auth;
pub mod chunk;
pub mod favorite;
pub mod file;
pub mod high_level;
pub mod meta;
pub mod share;

use clap::Subcommand;

pub use auth::ADriveAuthArgs;

const ADRIVE_EXAMPLE_PREFIX_ENV: &str = "VE_STORAGE_UNI_ADRIVE_EXAMPLE_PREFIX";

#[derive(Debug, Subcommand)]
pub enum ADriveCommand {
    /// Experimental one-shot storage CLI recommendations (never executes commands)
    #[command(
        long_about = tos_core::ask::cli::ASK_HELP_OVERVIEW,
        after_help = tos_core::ask::cli::question_help_examples("ve-adrive-cli"),
        override_usage = tos_core::ask::cli::question_help_usage("ve-adrive-cli")
    )]
    Ask(tos_core::ask::cli::AskArgs),
    // ─── High-Level Commands ───────────────────────────────
    /// Copy local files, ADrive files, or folders
    Cp(high_level::CpArgs),
    /// Move files or folders by copy plus source delete
    Mv(high_level::MvArgs),
    /// Synchronize source and destination incrementally
    Sync(high_level::SyncArgs),
    /// Create an instance or space
    Crt(high_level::CreateArgs),
    /// Delete an instance or space
    Del(high_level::DeleteArgs),
    /// Delete a file or folder
    Rm(high_level::RmArgs),
    /// List instances, spaces, files, or folders
    Ls(high_level::LsArgs),
    /// Show instance, space, file, or folder metadata
    Stat(high_level::StatArgs),
    /// Calculate file size statistics for a folder
    Du(high_level::DuArgs),
    /// Find files by name, size, or mtime
    Find(high_level::FindArgs),
    /// Stream file content
    Cat(high_level::CatArgs),
    /// Upload stdin to a file
    Put(high_level::PutArgs),
    /// Create a folder
    Mkdir(high_level::MkdirArgs),

    /// Manage and receive share links
    Share(share::ShareCommand),

    // ─── Low-Level Commands ────────────────────────────────
    /// File core APIs
    File(file::FileCommand),
    /// Search and read document chunks
    Chunk(chunk::ChunkCommand),
    /// Manage and search user favorites
    Favorite(favorite::FavoriteCommand),

    // ─── Meta / Utilities ───────────────────────────────────
    /// Discover CLI capabilities
    Capabilities(meta::CapabilitiesArgs),
    /// Inspect API metadata
    Api(meta::ApiArgs),
    /// Configuration management
    Config(meta::ConfigCommand),
    /// Generate shell completion
    Completion(meta::CompletionArgs),
    /// Start MCP server
    ///
    /// SSE is same-host only. After binding, it prints a fresh Bearer token once to stderr.
    /// Every HTTP request must send it in the Authorization header. The Host header must be
    /// exact loopback plus the configured port. Native clients may omit the Origin header;
    /// when present, the Origin header must be the matching HTTP loopback origin and port.
    Serve(meta::ServeArgs),
    /// Manage/export skill metadata
    Skill(meta::SkillCommand),
    /// Environment diagnostics
    Doctor(meta::DoctorArgs),
    /// Inspect or manage ADrive authentication
    Auth(auth::AuthCommand),
}

/// Stable, debug-syntax-free command path used by error envelopes.
pub fn command_path(command: &ADriveCommand) -> String {
    let suffix: &str = match command {
        ADriveCommand::Ask(_) => "ask",
        ADriveCommand::File(group) => {
            return group
                .action
                .as_ref()
                .map(|action| format!("ve-adrive file {}", action.name()))
                .unwrap_or_else(|| "ve-adrive file".into());
        }
        ADriveCommand::Chunk(group) => {
            return group
                .action
                .as_ref()
                .map(|action| format!("ve-adrive chunk {}", action.name()))
                .unwrap_or_else(|| "ve-adrive chunk".into());
        }
        // High-level
        ADriveCommand::Cp(_) => "cp",
        ADriveCommand::Mv(_) => "mv",
        ADriveCommand::Sync(_) => "sync",
        ADriveCommand::Crt(_) => "crt",
        ADriveCommand::Del(_) => "del",
        ADriveCommand::Rm(_) => "rm",
        ADriveCommand::Ls(_) => "ls",
        ADriveCommand::Stat(_) => "stat",
        ADriveCommand::Du(_) => "du",
        ADriveCommand::Find(_) => "find",
        ADriveCommand::Cat(_) => "cat",
        ADriveCommand::Put(_) => "put",
        ADriveCommand::Mkdir(_) => "mkdir",
        ADriveCommand::Share(group) => {
            return group
                .action
                .as_ref()
                .map(|action| format!("ve-adrive share {}", action.name()))
                .unwrap_or_else(|| "ve-adrive share".into())
        }
        ADriveCommand::Favorite(group) => {
            return group
                .action
                .as_ref()
                .map(|action| format!("ve-adrive favorite {}", action.name()))
                .unwrap_or_else(|| "ve-adrive favorite".into())
        }
        // Meta
        ADriveCommand::Capabilities(_) => "capabilities",
        ADriveCommand::Api(args) => return format!("ve-adrive api {} {}", args.group, args.action),
        ADriveCommand::Config(cmd) => return config_command_path(cmd),
        ADriveCommand::Completion(_) => "completion",
        ADriveCommand::Serve(_) => "serve",
        ADriveCommand::Skill(cmd) => return skill_command_path(cmd),
        ADriveCommand::Doctor(_) => "doctor",
        ADriveCommand::Auth(cmd) => return auth_command_path(cmd),
    };
    // [Review Fix #11] `command_path` feeds envelopes and describe recovery,
    // so it must use the actual public top-level command directly.
    format!("ve-adrive {suffix}")
}

fn auth_command_path(cmd: &auth::AuthCommand) -> String {
    let Some(action) = cmd.action.as_ref() else {
        return "ve-adrive auth".to_string();
    };
    let action = match action {
        auth::AuthAction::Status => "status",
        auth::AuthAction::Login(_) => "login",
        auth::AuthAction::Logout => "logout",
    };
    format!("ve-adrive auth {action}")
}

fn skill_command_path(cmd: &meta::SkillCommand) -> String {
    match &cmd.action {
        meta::SkillAction::List { .. } => "ve-adrive skill list".to_string(),
        meta::SkillAction::Export { .. } => "ve-adrive skill export".to_string(),
    }
}

fn config_command_path(cmd: &meta::ConfigCommand) -> String {
    match &cmd.action {
        Some(meta::ConfigAction::Init { .. }) => "ve-adrive config init".to_string(),
        Some(meta::ConfigAction::Show) => "ve-adrive config show".to_string(),
        Some(meta::ConfigAction::Set { .. }) => "ve-adrive config set".to_string(),
        None => "ve-adrive config".to_string(),
    }
}

/// Print grouped help output for the `adrive` tool.
pub fn print_grouped_help() {
    print!("{}", grouped_help_text());
}

fn grouped_help_text() -> String {
    // [Review Fix #6] Keep hand-authored grouped help synchronized with the ValueEnum.
    const HELP: &str = r#"ADrive CLI — Agent-Native

Usage:
  ve-adrive-cli <command> [options]

High-Level Commands:
  cp            Copy local files, ADrive files, or folders
  mv            Move files or folders by copy plus source delete
  sync          Synchronize source and destination incrementally
  crt           Create an instance or space
  del           Delete an instance or space
  mkdir         Create a folder
  rm            Delete a file or folder
  ls            List instances, spaces, files, or folders
  stat          Show instance, space, file, or folder metadata
  du            Calculate file size statistics for a folder
  find          Find files by name, size, or mtime
  cat           Stream file content
  put           Upload stdin to a file
  share         Manage and receive share links

Low-Level Commands:
  file          File core APIs
  chunk         Search and read document chunks
  favorite      Manage and search user favorites

Capabilities / Utilities:
  ask           Experimental storage CLI recommendations (never executes commands)
  capabilities  Discover CLI capabilities
  api           Inspect API metadata
  config        Configuration management
  completion    Generate shell completion
  serve         Start MCP server
  skill         Manage/export skill metadata
  doctor        Environment diagnostics
  auth          Inspect or manage ADrive authentication

ADrive Target Syntax:
  URI:     adrive://<instance>/<space>/<folder>/<file>
  Flags:   --instance <ID> --space <ID> --folder <PATH> --file <NAME>
  Names:   add --by-name when <instance> and <space> are names instead of IDs

Global Options:
  -P, --profile <PROFILE>          Configuration profile name
      --config-path <PATH>         Path to config TOML (env: TOS_CONFIG_PATH)
      --credentials-path <PATH>    Path to credentials TOML (env: TOS_CREDENTIALS_PATH)
      --auth-mode <MODE>           Authentication mode: aksk, oauth, or unified (env: ADRIVE_AUTH_MODE)
  -r, --region <REGION>            Region
  -e, --endpoint <ENDPOINT>        Custom ADrive endpoint
  -o, --output <FORMAT>            Output format (json, table, csv, yaml, markdown)
      --query <QUERY>              JMESPath filter expression
      --dry-run                    Preview the effect of the command without executing it
      --describe                   Print structured self-description of the command
  -y, --yes                        Auto-confirm destructive prompts in an interactive shell
      --confirm <RESOURCE>         Confirm critical deletes with the exact adrive:// target in non-interactive shells
      --no-color [<BOOL>]          Disable colored output (also honors `NO_COLOR=1`)
  -v, --verbose                    Include extra diagnostic output where supported
  -q, --quiet                      Disable prompts and progress output

OAuth Authentication:
  ve-adrive-cli config set auth_mode oauth
  ve-adrive-cli config set auth_endpoint https://idsauth.volces.com
  ve-adrive-cli auth login --instance inst-1
  ve-adrive-cli auth status
  ve-adrive-cli auth logout

  Login runs Device Authorization in the foreground. Business commands refresh
  file-backed credentials on demand and return login_required when user action
  is needed; they never start an interactive login automatically.

Unified Authentication:
  ve-adrive-cli --profile default --auth-mode unified ls
  ve-adrive-cli config set auth_mode unified
  ve login
  ve logout

  Unified selects the same-name externally managed profile, ignores local
  AK/SK and OAuth credentials, and delegates login and logout to `ve`.

Examples:
  ve-adrive-cli crt adrive://inst-1
  ve-adrive-cli crt adrive://inst-1/space-1
  ve-adrive-cli ls adrive://inst-name/space-name/docs/ --by-name
  ve-adrive-cli ls adrive://inst-1/space-1/docs/
  ve-adrive-cli cp ./a.txt adrive://inst-1/space-1/docs/a.txt
  ve-adrive-cli cat --instance inst-1 --space space-1 --folder docs --file a.txt
  ve-adrive-cli cat adrive://inst-1/space-1/docs/a.txt | gzip | ve-adrive-cli put adrive://inst-1/space-1/docs/a.txt.gz
  ve-adrive-cli file set-meta adrive://inst-1/space-1/docs/a.txt --meta 'owner=xsh#env=test'
  ve-adrive-cli rm adrive://inst-1/space-1/docs/a.txt --force --confirm adrive://inst-1/space-1/docs/a.txt
  ve-adrive-cli del adrive://inst-1/space-1 --force --confirm adrive://inst-1/space-1
  ve-adrive-cli --auth-mode oauth auth login --instance inst-1 --auth-endpoint https://idsauth.volces.com

General:
  -h, --help                        Print help
  -V, --version                     Print version

Language:
  --language <en|zh>                Help output language, e.g. --help --language zh

Run 've-adrive-cli <command> --help' for details on a specific command.
Run 've-adrive-cli capabilities --view groups' for machine-readable command listing.
Run 've-adrive-cli doctor' for environment diagnostics.
"#;
    contextualized_grouped_help(HELP)
}

fn contextualized_grouped_help(help: &str) -> String {
    let prefix =
        std::env::var(ADRIVE_EXAMPLE_PREFIX_ENV).unwrap_or_else(|_| "ve-adrive-cli".to_string());
    // [Review Fix #1] Rewrite the single canonical invocation for the unified entry.
    help.replace("ve-adrive-cli ", &format!("{prefix} "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_path_uses_public_ve_adrive_prefix() {
        let command = ADriveCommand::Capabilities(meta::CapabilitiesArgs {
            view: "groups".to_string(),
            group: None,
            search: None,
            layer: None,
        });

        assert_eq!(command_path(&command), "ve-adrive capabilities");
    }

    #[test]
    fn grouped_help_documents_unified_authentication() {
        let help = grouped_help_text();
        for expected in [
            "--auth-mode <MODE>",
            "ADRIVE_AUTH_MODE",
            "Unified Authentication:",
            "ve login",
            "ve logout",
        ] {
            assert!(help.contains(expected), "grouped help missing {expected}");
        }
    }

    #[test]
    fn grouped_help_keeps_share_and_chunk_in_their_command_layers() {
        let help = grouped_help_text();
        let (high_level, remaining) = help.split_once("Low-Level Commands:").unwrap();
        assert!(high_level.contains("  share         Manage and receive share links"));
        assert!(!high_level.contains("  favorite "));
        assert!(!high_level.contains("chunk search"));
        assert!(!high_level.contains("share create"));
        let low_level = remaining.split("Capabilities / Utilities:").next().unwrap();
        assert!(low_level.contains("  file          File core APIs"));
        assert!(low_level.contains("  chunk         Search and read document chunks"));
        assert!(low_level.contains("  favorite      Manage and search user favorites"));
        assert!(!help.contains("Document Chunks:"));
        assert!(!help.contains("Share Links:"));
    }
}

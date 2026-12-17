//! User favorite management and search command arguments.
use clap::{Args, Subcommand};

pub const FAVORITE_HELP: &str = "Manage and search the current OAuth user's favorites in one Space via canonical V2 routes (/v2/favorite/add, /v2/favorite/remove, /v2/favorite/search). Requires --auth-mode oauth and file:preview permission; never switches identity. Use add/remove with a file or folder target (relative path without a leading '/'; folders must end with '/'), and search with a Space root target (adrive://instance/space or adrive://instance/space/). HTTP 204 confirms add/remove acceptance; search and ListFiles visibility may lag briefly. Remove is idempotent for missing files, folders, or favorite links and never deletes source files.";
pub const FAVORITE_MODIFY_HELP: &str = "Uses canonical V2 routes (/v2/favorite/add, /v2/favorite/remove). Requires --auth-mode oauth and file:preview permission; never switches identity. Target must reference a file or folder inside a Space (relative path without a leading '/'; folders must end with '/'). HTTP 204 confirms acceptance; search and ListFiles visibility may lag briefly. Remove is idempotent for missing files, folders, or favorite links and never deletes source files.";
pub const FAVORITE_SEARCH_HELP: &str = "Uses canonical V2 route (/v2/favorite/search). Requires --auth-mode oauth and file:preview permission; never switches identity. Target must reference a Space root (adrive://instance/space or adrive://instance/space/) or explicit --instance and --space; file and subfolder paths are rejected. Filter with optional --name (up to 100 Unicode characters after trimming; omit or pass blank text to list all). Global --query remains a JMESPath output filter and is never sent to the server. Omit --limit to use the server default (50); pass --marker unchanged for the next page. Permission filtering may return short or empty pages while next_marker is still nonempty; stop only when next_marker is empty.";

pub const FAVORITE_ADD_EXAMPLES: &str = "Examples:\n  ve-adrive-cli favorite add adrive://instance-id/space-id/docs/report.pdf --output json\n  ve-adrive-cli favorite add adrive://instance-id/space-id/docs/ --output json\n  ve-adrive-cli favorite add --instance instance-id --space space-id --path docs/report.pdf --output json";
pub const FAVORITE_REMOVE_EXAMPLES: &str = "Examples:\n  ve-adrive-cli favorite remove adrive://instance-id/space-id/docs/report.pdf --output json\n  ve-adrive-cli favorite remove adrive://instance-id/space-id/docs/ --output json\n  ve-adrive-cli favorite remove --instance instance-id --space space-id --path docs/ --output json";
pub const FAVORITE_SEARCH_EXAMPLES: &str = "Examples:\n  ve-adrive-cli favorite search adrive://instance-id/space-id --output json\n  ve-adrive-cli favorite search adrive://instance-id/space-id/ --name report --limit 20 --output json\n  ve-adrive-cli favorite search --instance instance-id --space space-id --limit 20 --marker '<next_marker>' --output json";

#[derive(Debug, Args)]
#[command(about = "Manage and search user favorites", after_help = FAVORITE_HELP)]
pub struct FavoriteCommand {
    #[command(subcommand)]
    pub action: Option<FavoriteAction>,
}

#[derive(Debug, Subcommand)]
pub enum FavoriteAction {
    /// Add a file or folder to the current user's favorites
    #[command(after_help = format!("{FAVORITE_MODIFY_HELP}\n\n{FAVORITE_ADD_EXAMPLES}"))]
    Add(ModifyFavoriteArgs),
    /// Remove a file or folder from the current user's favorites
    #[command(after_help = format!("{FAVORITE_MODIFY_HELP}\n\n{FAVORITE_REMOVE_EXAMPLES}"))]
    Remove(ModifyFavoriteArgs),
    /// Search or list the current user's favorites in one Space
    #[command(after_help = format!("{FAVORITE_SEARCH_HELP}\n\n{FAVORITE_SEARCH_EXAMPLES}"))]
    Search(SearchFavoritesArgs),
}

impl FavoriteAction {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Add(_) => "add",
            Self::Remove(_) => "remove",
            Self::Search(_) => "search",
        }
    }
}

#[derive(Debug, Args)]
pub struct ModifyFavoriteArgs {
    /// ADrive file or folder URI (adrive://instance/space/path; folders end with '/'); conflicts with explicit selectors
    #[arg(conflicts_with_all = ["instance", "space", "path"])]
    pub target: Option<String>,
    /// Instance ID; required with explicit selectors
    #[arg(long)]
    pub instance: Option<String>,
    /// Space ID; required with explicit selectors
    #[arg(long)]
    pub space: Option<String>,
    /// Relative path inside the Space (no leading '/'; folders must end with '/')
    #[arg(long, conflicts_with = "target")]
    pub path: Option<String>,
}

#[derive(Debug, Args)]
pub struct SearchFavoritesArgs {
    /// ADrive Space root URI (adrive://instance/space or adrive://instance/space/); conflicts with explicit selectors
    #[arg(conflicts_with_all = ["instance", "space"])]
    pub target: Option<String>,
    /// Instance ID; required with explicit selectors
    #[arg(long)]
    pub instance: Option<String>,
    /// Space ID; required with explicit selectors
    #[arg(long)]
    pub space: Option<String>,
    /// Optional name substring filter; at most 100 Unicode characters after trimming
    #[arg(long)]
    pub name: Option<String>,
    /// Maximum returned favorites per page, 1 through 100 (omit for server default 50)
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=100))]
    pub limit: Option<u32>,
    /// Opaque pagination marker returned by a previous search, passed back unchanged
    #[arg(long)]
    pub marker: Option<String>,
}

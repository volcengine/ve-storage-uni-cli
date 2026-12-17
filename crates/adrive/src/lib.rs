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

/// Version of the `ve-adrive-cli` core package.
pub const CLI_VERSION: &str = env!("CARGO_PKG_VERSION");

mod chunk_metadata;
pub mod cli;
pub mod domain;
mod favorite_metadata;
mod file_metadata;
pub mod handler;
pub mod registry;

pub use cli::command_path;
pub use cli::print_grouped_help;
pub use cli::ADriveAuthArgs;
pub use cli::ADriveCommand;

pub mod share_metadata;
mod share_registry;

param(
    [string]$Project = "prose-kg"
)

$ErrorActionPreference = "Stop"

New-Item -ItemType Directory -Force -Path `
    "$Project\crates",
    "$Project\packs",
    "$Project\.github\workflows" | Out-Null

Set-Location $Project
git init -b develop

cargo new --lib crates/kg-core
cargo new --bin crates/kg-lsp
cargo new --bin crates/kg-cli

$rootCargo = @'
[workspace]
resolver = "2"
members = [
    "crates/kg-core",
    "crates/kg-lsp",
    "crates/kg-cli",
]

[workspace.package]
version = "0.1.0"
edition = "2024"
license = "AGPL-3.0-or-later"

[workspace.dependencies]
kg-core = { path = "crates/kg-core" }
serde = { version = "1", default-features = false, features = ["derive", "alloc"] }
serde_json = "1"
toml = { version = "0.8", default-features = false, features = ["parse", "display"] }
aho-corasick = { version = "1", default-features = false }
unicode-segmentation = "1"
lsp-server = "0.7"
lsp-types = "0.97"
url = "2"
'@

[System.IO.File]::WriteAllText("$PWD\Cargo.toml", $rootCargo)

cargo check --workspace

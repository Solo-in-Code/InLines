# SPDX-License-Identifier: GPL-3.0-or-later
# Build the Rust core for Windows and generate the C# bindings.
# Requirements: rustup (MSVC toolchain), Visual Studio 2022 Build Tools.
#   pwsh windows\build-core.ps1            # x64 + ARM64, release
param([string]$Profile = "release")
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
$flag = if ($Profile -eq "release") { "--release" } else { "" }

$targets = @{ "x64" = "x86_64-pc-windows-msvc"; "ARM64" = "aarch64-pc-windows-msvc" }
foreach ($arch in $targets.Keys) {
    $t = $targets[$arch]
    rustup target add $t | Out-Null
    cargo build -p inlines-ffi --lib $flag --target $t
    $dst = "windows\InLines\native\$arch"
    New-Item -ItemType Directory -Force $dst | Out-Null
    Copy-Item "target\$t\$Profile\inlines_ffi.dll" $dst -Force
}

# C# bindings: uniffi-bindgen-cs pinned to the UniFFI version of the core.
$bindgen = Get-Command uniffi-bindgen-cs -ErrorAction SilentlyContinue
if (-not $bindgen) {
    cargo install uniffi-bindgen-cs --git https://github.com/NordSecurity/uniffi-bindgen-cs --tag "v0.9.2+v0.28.3"
}
cargo build -p inlines-ffi --lib $flag
New-Item -ItemType Directory -Force "windows\InLines\Generated" | Out-Null
uniffi-bindgen-cs --library "target\$Profile\inlines_ffi.dll" --config core\inlines-ffi\uniffi.toml --out-dir windows\InLines\Generated
Get-ChildItem windows\InLines\Generated\*.cs | Where-Object { $_.Name -ne "InLinesCore.cs" } | ForEach-Object {
    Move-Item $_.FullName windows\InLines\Generated\InLinesCore.cs -Force
}
Write-Host "Core built. Open windows\InLines.sln in Visual Studio 2022."

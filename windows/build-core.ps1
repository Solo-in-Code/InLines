# SPDX-License-Identifier: GPL-3.0-or-later
# Builds the Rust core (inlines_ffi.dll) for the Windows app, into InLines\native\<arch>\.
# Requirements: rustup (MSVC toolchain), Visual Studio 2022 or later Build Tools (with ARM64 tools
# for ARM64). The Rust version comes from rust-toolchain.toml.
#
#   pwsh windows\build-core.ps1                  # x64 and ARM64
#   pwsh windows\build-core.ps1 -Arch x64        # one architecture
#   pwsh windows\build-core.ps1 -Bindings        # also regenerate Generated\InLinesCore.cs
param(
    [string[]]$Arch = @("x64", "ARM64"),
    [switch]$Bindings
)
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

$targets = @{ "x64" = "x86_64-pc-windows-msvc"; "ARM64" = "aarch64-pc-windows-msvc" }
foreach ($a in $Arch) {
    $t = $targets[$a]
    if (-not $t) { throw "Unknown architecture $a (x64 or ARM64)" }
    rustup target add $t | Out-Null
    # The C runtime linked in (crt-static): inlines_ffi.dll then needs no Visual C++ runtime,
    # in the zip as in the Store package.
    $env:RUSTFLAGS = "-C target-feature=+crt-static"
    cargo build -p inlines-ffi --lib --release --locked --target $t
    Remove-Item Env:RUSTFLAGS
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed for $t" }
    $dst = "windows\InLines\native\$a"
    New-Item -ItemType Directory -Force $dst | Out-Null
    Copy-Item "target\$t\release\inlines_ffi.dll" $dst -Force
}

if ($Bindings) {
    # The C# bindings: uniffi-bindgen-cs for the core's UniFFI version (0.28.3).
    if (-not (Get-Command uniffi-bindgen-cs -ErrorAction SilentlyContinue)) {
        cargo install uniffi-bindgen-cs --git https://github.com/NordSecurity/uniffi-bindgen-cs --tag "v0.9.2+v0.28.3" --locked
    }
    $t = $targets[$Arch[0]]
    $out = New-Item -ItemType Directory -Force (Join-Path ([IO.Path]::GetTempPath()) "inlines-cs")
    uniffi-bindgen-cs --library "target\$t\release\inlines_ffi.dll" --config core\inlines-ffi\uniffi.toml --out-dir $out
    if ($LASTEXITCODE -ne 0) { throw "uniffi-bindgen-cs failed" }
    $text = Get-Content (Join-Path $out "inlines_ffi.cs") -Raw
    [IO.File]::WriteAllText((Join-Path $PWD "windows\InLines\Generated\InLinesCore.cs"), $text.Replace("`r`n", "`n"))
}
Write-Host "Core built. Then: dotnet build windows\InLines\InLines.csproj -p:Platform=x64"

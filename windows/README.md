<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
# InLines for Windows

WinUI 3 app on .NET 10 and the Windows App SDK 2, on top of the Rust core.
Windows 10 (1809 or later) and Windows 11, on x64 and ARM64 PCs.

## Install

Unpack `InLines-…-windows-x64.zip` (or `…-arm64.zip` on an ARM PC) into a folder
of your choice, for example `C:\Users\you\Apps\InLines`, and run
`InLines.exe`. Nothing is installed: .NET, the Windows App SDK and the Visual
C++ runtime come with it. If InLines cannot start, it says why and writes the
details to `%LOCALAPPDATA%\InLines\startup-error.txt`; `startup.log` next to it
shows how far the last start got.
The app is not signed with a code-signing certificate, so the first time
SmartScreen may say *Windows protected your PC*: choose *More info › Run
anyway*. Check the download first (README, *Checking a download*).

To remove it: in InLines, turn off *Settings › Background* (which removes it
from start at sign-in), quit it from its icon in the notification area, and
delete its folder. Its data is in `%LOCALAPPDATA%\InLines`; your vaults stay
where they are.

## What it does

* **Vaults** in `%USERPROFILE%\InLines Vaults` (one folder per vault, marked
  with a hidden `.inlines-vault` file, as on Linux), or in any folder you
  choose. KeePassXC, KeePass or SaveKey for Desktop open the `.kdbx` files
  there directly.
* **Background:** after you close the window, InLines keeps running in the
  notification area and starts when you sign in (the current user's *Run*
  key), so changes arrive at any time. *Quit InLines* is on its icon there.
* **Block screenshots** (on by default): the window is left out of
  screenshots and screen recordings.
* The keys are encrypted with Windows DPAPI for the current user, in
  `%LOCALAPPDATA%\InLines\secrets`.
* Windows Firewall asks once whether InLines may accept connections: allow
  *private* networks only.

## Build

Requirements: Windows 10 or 11, the .NET 10 SDK, Visual Studio 2022 or later
Build Tools (C++ desktop, with the ARM64 tools for ARM64), and
[rustup](https://rustup.rs) with the MSVC toolchain.

```powershell
pwsh windows\build-core.ps1                 # the Rust core for x64 and ARM64
dotnet build windows\InLines\InLines.csproj -p:Platform=x64
dotnet publish windows\InLines\InLines.csproj -c Release -p:Platform=x64 -r win-x64 -o dist
```

GitHub Actions builds both zips on every push (*Actions › Windows*).

Pages are built in code, like the Linux app's (`InLines/Pages/`), with the
SaveKey look in `Services/Ui.cs` and `Services/Theme.cs`. Texts come from the
shared tables: `python3 i18n/make_strings.py` writes `Generated/Strings.cs`,
and fails if a `L.Tr("…")` text has no translation. The C# bindings
(`Generated/InLinesCore.cs`) are committed: after changing the core's FFI, run
`pwsh windows\build-core.ps1 -Bindings` (CI fails if they are stale).

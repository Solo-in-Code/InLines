# In Lines for Windows

Native WinUI 3 app (.NET 8, Windows App SDK) on top of the Rust core.

## Build

Requirements: Windows 10 1809+ or Windows 11, Visual Studio 2022 with the
*.NET desktop* and *Windows application development* workloads, and
[rustup](https://rustup.rs) with the MSVC toolchain.

```powershell
pwsh windows\build-core.ps1      # builds inlines_ffi.dll (x64, ARM64) and the C# bindings
```

Then open `windows\InLines.sln` and run, or:

```powershell
# Packaged (MSIX) — Microsoft Store or sideloading
dotnet build windows\InLines\InLines.csproj -c Release -p:Platform=x64
# Free, unpackaged, self-contained build (no Store, no MSIX)
dotnet publish windows\InLines\InLines.csproj -c Release -p:Platform=x64 -p:InLinesFree=true
```

## Security notes

* The identity seed and storage key are protected with DPAPI (current user)
  plus per-key entropy, in the app's local (non-roaming) data folder.
* Windows Firewall asks once whether In Lines may accept connections on
  private networks. Allow *private* networks only.
* Pick any folder for a vault; KeePassXC/KeePass open the `.kdbx` there
  directly.

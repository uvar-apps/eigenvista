# Windows 11 x64 development preview

[Issue #120](https://github.com/uvar-apps/eigenvista/issues/120) tracks the
Windows desktop build, installer and AI connector qualification. The baseline
is [EigenVista 0.10.6](https://github.com/uvar-apps/eigenvista/releases/tag/v0.10.6)
at source revision `576e80e0aad9cf643b1ff04c6f9b3db5c35cace3`.
The [living handoff](handoff.md) records the current test and artifact status.

## Set up a clean Windows machine

Install these x64 build tools before compiling. Use an ordinary PowerShell
window after the installers finish so it sees the current PATH.

- Git for Windows and Node.js 26 with npm.
- Visual Studio 2022 Build Tools with **Desktop development with C++** and
  the Windows 11 SDK. Rust uses the Microsoft linker and SDK for native
  dependencies and for the build scripts used by the WASM target.
- Rustup with the `x86_64-pc-windows-msvc` host. The repository selects the
  Rust compiler, components and WASM target in
  [rust-toolchain.toml](../rust-toolchain.toml).
- Microsoft Edge WebView2 Runtime for the desktop viewer. Verify it is installed
  before installing another copy. The clean Windows 11 Pro test installation
  already included the Evergreen Runtime.

[Tauri Windows prerequisites](https://v2.tauri.app/start/prerequisites/#windows)

From PowerShell, with Git available, clone the source and prepare the build.
Turning off automatic line-ending conversion preserves the files whose hashes
are checked by the release tooling, including the vendored Sesmesh source.

```powershell
git -c core.autocrlf=false clone https://github.com/uvar-apps/eigenvista.git
Set-Location eigenvista
New-Item -ItemType Directory -Path tmp -Force | Out-Null
$env:TEMP = Join-Path $PWD 'tmp'
$env:TMP = $env:TEMP
$env:TMPDIR = $env:TEMP
rustup show
cargo install wasm-bindgen-cli --version 0.2.108 --locked
npm.cmd --prefix app ci
```

Alternatively, verify and extract the matching official Windows CLI archive
and add its directory to this shell's PATH.
[wasm-bindgen 0.2.108](https://github.com/wasm-bindgen/wasm-bindgen/releases/tag/0.2.108)

## Compile the viewer and converter

Run this from the same shell at the repository root.

```powershell
cargo test --locked --target x86_64-pc-windows-msvc
npm.cmd --prefix app run build
cargo test --locked --target x86_64-pc-windows-msvc -p eigenvista-desktop
cargo build --locked --release --target x86_64-pc-windows-msvc -p eigenvista-convert
Push-Location app
try {
  .\node_modules\.bin\tauri.cmd build --ci --target x86_64-pc-windows-msvc --no-bundle -- --locked
} finally {
  Pop-Location
}
```

The release executables are under `target/x86_64-pc-windows-msvc/release/`.
Open `eigenvista-desktop.exe` from a logged-in Windows desktop session.
Use `eigenvista-convert.exe --help` from PowerShell for format conversion.
A plain SSH session can build the program and use the converter. The viewer
requires an interactive Windows session to open a visible window.

## Installer qualification

The 0.10.6 Windows preview uses an unsigned per-user NSIS installer with
the converter, examples, shaders, palettes and license notices. Running
the installed viewer requires WebView2. Git, Node, Rust and MSVC are
needed to build from source.

The [0.10.6 Windows installer](https://github.com/uvar-apps/eigenvista/releases/download/v0.10.6/EigenVista_0.10.6_x64-setup.exe)
is available on GitHub. The [release notes](releases/0.10.6.md) link the SHA-256,
build information and the matching source archive with the installer recipe
and dependencies. The [website](https://uvar-apps.github.io/eigenvista/install.html#windows)
has the installation and first-run steps.

On metabox, the tested installer is
`%USERPROFILE%\projects\eigenvista\tmp\windows-local-preview\EigenVista_0.10.6_x64-setup.exe`.
Run it and open EigenVista from the Start menu. The checksum and build
record are in the same folder.

The installed `Palettes` and `Shaders` folders are next to
`eigenvista-desktop.exe`. Use **Appearance → Atom colours → Colours file…**
to load a palette, and **Appearance → Surface shader** to apply a matching
vertex and fragment shader pair.

The installer includes the native confirmation fix from
[issue #121](https://github.com/uvar-apps/eigenvista/issues/121). Installed
Windows tests verified that Cancel preserves unsaved edits, Replace opens
the chosen document, and the preview installs and uninstalls per user.
The [handoff](handoff.md) records the build and test evidence.

## Scope

Windows port work starts with the viewer and the converter. In the 0.10.6
source, the native AI connector's connection-file protection and scoped I/O
are Unix-specific. The desktop analysis CSV export also uses that scoped
writer. See [issue #120](https://github.com/uvar-apps/eigenvista/issues/120)
for Windows equivalents and their acceptance checks.

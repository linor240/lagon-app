# Builds Lagon: the C# helper (helper\LagonHelper.exe) and the app (Lagon.exe, next to this script).
#   .\build.ps1            -> Lagon.exe
#   .\build.ps1 -Installer -> also an installer to share (src-tauri\target\...\bundle\nsis\Lagon_*_x64-setup.exe)
# The project path is long: Rust's build files go to a short folder, because Microsoft's linker can't
# write paths over 260 characters. Override with $env:LAGON_TARGET_DIR if you like.
param([switch]$Installer)
$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
$env:CARGO_TARGET_DIR = if ($env:LAGON_TARGET_DIR) { $env:LAGON_TARGET_DIR } else { Join-Path $env:LOCALAPPDATA 'lagon-build' }
# Rust writes the source paths into the program (error messages): without this, the published Lagon.exe
# would contain C:\Users\<Windows user name>\... (cargo's crates, this project). Paths under the user
# folder become ~\... (the "encoded" form keeps a path with spaces in one piece).
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=~"

# 1) helper, with the C# compiler built into Windows (rebuilt only when the source is newer)
$src = Join-Path $here 'helper\LagonHelper.cs'
$exe = Join-Path $here 'helper\LagonHelper.exe'
if (-not (Test-Path $exe) -or (Get-Item $src).LastWriteTime -gt (Get-Item $exe).LastWriteTime) {
  $fw = Join-Path $env:SystemRoot 'Microsoft.NET\Framework64\v4.0.30319'
  $winmd = Join-Path $env:SystemRoot 'System32\WinMetadata'
  $refs = @('Media', 'Foundation', 'Storage', 'UI', 'ApplicationModel', 'Networking', 'Devices' | ForEach-Object { "/r:$winmd\Windows.$_.winmd" }) +
          @('System.Runtime.dll', 'System.Management.dll', 'System.Runtime.InteropServices.WindowsRuntime.dll', 'System.Runtime.WindowsRuntime.dll' | ForEach-Object { "/r:$fw\$_" })
  & "$fw\csc.exe" /nologo /optimize+ /target:exe /platform:x64 @refs "/out:$exe" $src
  if ($LASTEXITCODE -ne 0) { throw 'helper build failed' }
  Write-Host "built $exe"
}

# 2) app. With -Installer, the installer is signed with the update key (kept outside the project,
#    in %USERPROFILE%\.tauri\lagon-updater.key) so installed copies accept it as an update.
$keyFile = Join-Path $env:USERPROFILE '.tauri\lagon-updater.key'
if ($Installer) {
  if (-not (Test-Path $keyFile)) { throw "update key missing: $keyFile (cargo tauri signer generate --ci -w `"$keyFile`")" }
  $env:TAURI_SIGNING_PRIVATE_KEY = (Get-Content $keyFile -Raw).Trim()
  $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ''
}
Push-Location (Join-Path $here 'src-tauri')
try {
  if ($Installer) { cargo tauri build } else { cargo build --release }
  if ($LASTEXITCODE -ne 0) { throw "build failed ($LASTEXITCODE)" }
} finally {
  Pop-Location
  Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY, Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -ErrorAction SilentlyContinue
}
Copy-Item (Join-Path $env:CARGO_TARGET_DIR 'release\Lagon.exe') (Join-Path $here 'Lagon.exe') -Force
Write-Host "built $(Join-Path $here 'Lagon.exe')"

# 3) with -Installer: dist\ gets the installer, its signature and latest.json, the file installed
#    copies read to find updates (all three go into the GitHub release).
if ($Installer) {
  $version = (Get-Content (Join-Path $here 'src-tauri\tauri.conf.json') -Raw | ConvertFrom-Json).version
  $name = "Lagon_${version}_x64-setup.exe"
  $built = Join-Path $env:CARGO_TARGET_DIR "release\bundle\nsis\$name"
  if (-not (Test-Path "$built.sig")) { throw "no signature next to $built" }
  $dist = Join-Path $here 'dist'
  New-Item -ItemType Directory -Force $dist | Out-Null
  Copy-Item $built, "$built.sig" $dist -Force
  $latest = [ordered]@{
    version   = $version
    notes     = "Lagon $version"
    pub_date  = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    platforms = [ordered]@{
      'windows-x86_64' = [ordered]@{
        signature = (Get-Content "$built.sig" -Raw).Trim()
        url       = "https://github.com/linor240/lagon/releases/download/v$version/$name"
      }
    }
  }
  [IO.File]::WriteAllText((Join-Path $dist 'latest.json'), ($latest | ConvertTo-Json -Depth 5), (New-Object Text.UTF8Encoding $false))
  Write-Host "installer: $(Join-Path $dist $name) (+ .sig, latest.json)"
}

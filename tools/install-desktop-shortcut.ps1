# Installs the native Project Polemos Windows Desktop shortcut (Polemos.lnk) (D-026 / GW-T09).
param(
    [string]$ShortcutPath = (Join-Path ([Environment]::GetFolderPath("Desktop")) "Polemos.lnk")
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
$exePath = Join-Path $repoRoot "target\release\desktop-tauri.exe"
$iconPath = Join-Path $repoRoot "apps\desktop-tauri\icons\icon.ico"

if (-not (Test-Path -LiteralPath $exePath)) {
    throw "Release binary not found at $exePath. Build with: cargo build --release --locked -p desktop-tauri -p cloud-gateway --features desktop-tauri/custom-protocol"
}
if (-not (Test-Path -LiteralPath $iconPath)) {
    throw "Desktop icon not found at $iconPath. Run: node tools/generate-polemos-icons.mjs"
}

$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($ShortcutPath)
$shortcut.TargetPath = $exePath
$shortcut.WorkingDirectory = $repoRoot
$shortcut.IconLocation = "$iconPath,0"
$shortcut.Description = "Project Polemos -- Global Coalition & Multi-Domain Conventional Wargaming Platform"
$shortcut.WindowStyle = 1
$shortcut.Save()

$item = Get-Item -LiteralPath $ShortcutPath
Write-Output ("SHORTCUT_CREATED|{0}|bytes={1}|target={2}|icon={3}" -f $item.FullName, $item.Length, $shortcut.TargetPath, $shortcut.IconLocation)

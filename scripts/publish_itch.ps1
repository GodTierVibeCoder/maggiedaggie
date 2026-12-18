# Downloads the latest green Multi-Platform Release CI artifacts from GitHub Actions
# into dist\itch_multiplatform\ and optionally pushes all 4 channels via itch.io `butler`.
#
# Usage:
#   powershell -ExecutionPolicy Bypass -File scripts\publish_itch.ps1 -DownloadLatest
#   powershell -ExecutionPolicy Bypass -File scripts\publish_itch.ps1 -DownloadLatest -ButlerPush

param(
    [string]$Repo = "GodTierVibeCoder/maggiedaggie",
    [string]$ItchTarget = "nubyll/xianlu",
    [string]$Version = "0.5.11",
    [string]$FileSuffix = "v0511",
    [string]$RunId = "",
    [switch]$DownloadLatest,
    [switch]$ButlerPush
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$outDir = Join-Path $root 'dist\itch_multiplatform'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

if ($DownloadLatest) {
    if (-not $RunId) {
        $RunId = (gh run list -R $Repo --workflow multiplatform-release.yml --status success --limit 1 --json databaseId --jq '.[0].databaseId').Trim()
    }
    if (-not $RunId) {
        throw "No completed successful multiplatform-release.yml run found for $Repo."
    }
    Write-Host "Downloading all 4 platform artifacts from CI run $RunId -> $outDir ..."
    Get-ChildItem $outDir -ErrorAction SilentlyContinue | Remove-Item -Recurse -Force
    gh run download $RunId -R $Repo -D $outDir
    if ($LASTEXITCODE -ne 0) { throw "gh run download failed ($LASTEXITCODE)" }
}

$channels = @(
    @{ name = "Windows x86_64";   channel = "windows"; file = "xianlu-win64-alpha-$FileSuffix\xianlu-win64-alpha-$FileSuffix.zip" },
    @{ name = "Linux & SteamDeck";channel = "linux";   file = "xianlu-linux-x86_64-$FileSuffix\xianlu-linux-x86_64-$FileSuffix.tar.gz" },
    @{ name = "macOS Universal";  channel = "macos";   file = "xianlu-macos-universal-$FileSuffix\xianlu-macos-universal-$FileSuffix.zip" },
    @{ name = "Android APK";      channel = "android"; file = "xianlu-android-arm64-$FileSuffix\xianlu-android-arm64-$FileSuffix.apk" }
)

Write-Host "`nAvailable itch.io Release Packages:"
foreach ($c in $channels) {
    $full = Join-Path $outDir $c.file
    if (Test-Path $full) {
        $flat = Join-Path $outDir (Split-Path -Leaf $full)
        Copy-Item $full $flat -Force
        $mb = [Math]::Round((Get-Item $flat).Length / 1MB, 2)
        Write-Host ("  [READY] {0,-18} ({1} MB) -> {2}" -f $c.name, $mb, $flat)
        if ($ButlerPush) {
            if (-not (Get-Command butler -ErrorAction SilentlyContinue)) {
                throw "butler CLI not found on PATH; install itch.io butler or upload via the itch.io web dashboard."
            }
            & butler push $flat "${ItchTarget}:$($c.channel)" --userversion $Version
            if ($LASTEXITCODE -ne 0) { throw "butler push failed for $($c.channel)" }
        }
    } else {
        Write-Host ("  [MISS ] {0,-18} -> expected {1}" -f $c.name, $full)
    }
}
Write-Host "`nReady-to-post itch.io Devlog ($Version) -> $(Join-Path $root 'docs\ITCH_DEVLOG_LATEST.md')"

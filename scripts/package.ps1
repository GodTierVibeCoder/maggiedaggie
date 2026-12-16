# Builds a playable release of xianlu into dist\xianlu and refreshes the
# "Play Xianlu" shortcut in the repository folder.
#
#   powershell -ExecutionPolicy Bypass -File scripts\package.ps1
#
# Saves in dist\xianlu\saves are kept between builds.

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

# Build label shown in the window title, so you always know which version you're playing.
$hash = (git rev-parse --short HEAD 2>$null)
if (-not $hash) { $hash = 'local' }
$dirty = (git status --porcelain 2>$null)
if ($dirty) { $hash = "$hash+" }
$env:XIANLU_BUILD = "$hash $(Get-Date -Format 'yyyy-MM-dd HH:mm')"

# Use the MSVC environment if the linker isn't already on PATH.
$build = 'cargo build --release -p client'
if (-not (Get-Command link.exe -ErrorAction SilentlyContinue)) {
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    $vcvars = $null
    if (Test-Path $vswhere) {
        $vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
        if ($vs) { $vcvars = Join-Path $vs 'VC\Auxiliary\Build\vcvars64.bat' }
    }
    if ($vcvars -and (Test-Path $vcvars)) {
        $build = "call `"$vcvars`" >nul && $build"
    }
}
cmd /c $build
if ($LASTEXITCODE -ne 0) { throw "cargo build failed ($LASTEXITCODE)" }

$dest = Join-Path $root 'dist\xianlu'
New-Item -ItemType Directory -Force -Path $dest | Out-Null
# One-time migration from the old working title: keep saves, drop the old build and shortcut.
$old = Join-Path $root 'dist\maggiedaggie'
if (Test-Path $old) {
    if ((Test-Path (Join-Path $old 'saves')) -and -not (Test-Path (Join-Path $dest 'saves'))) {
        Copy-Item -Recurse (Join-Path $old 'saves') (Join-Path $dest 'saves')
    }
    # May fail while the old build is still running; it's retried on the next package.
    Remove-Item -Recurse -Force $old -ErrorAction SilentlyContinue
}
Remove-Item (Join-Path $root 'Play maggiedaggie.lnk') -ErrorAction SilentlyContinue
Copy-Item (Join-Path $root 'target\release\xianlu.exe') $dest -Force
# Mirror the mods folder (removes files deleted from the repo); saves are untouched.
robocopy (Join-Path $root 'mods') (Join-Path $dest 'mods') /MIR /NFL /NDL /NJH /NJS /NP | Out-Null
if ($LASTEXITCODE -ge 8) { throw "copying mods failed ($LASTEXITCODE)" }
Copy-Item (Join-Path $root 'docs\PLAYING.md') (Join-Path $dest 'PLAYING.md') -Force
Set-Content -Path (Join-Path $dest 'BUILD.txt') -Value "xianlu build $env:XIANLU_BUILD" -Encoding UTF8

# Shortcut next to the repo for one-click play.
$shell = New-Object -ComObject WScript.Shell
$link = $shell.CreateShortcut((Join-Path $root 'Play Xianlu.lnk'))
$link.TargetPath = Join-Path $dest 'xianlu.exe'
$link.WorkingDirectory = $dest
$link.Description = "xianlu ($env:XIANLU_BUILD)"
$link.Save()

Write-Host "Packaged xianlu $env:XIANLU_BUILD -> $dest"
exit 0

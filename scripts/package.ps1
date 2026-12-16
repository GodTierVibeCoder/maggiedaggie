# Builds a playable release of Xianlu (Godot 4.8 + godot_bridge) into dist\xianlu and
# refreshes the "Play Xianlu" shortcut.
#
#   powershell -ExecutionPolicy Bypass -File scripts\package.ps1
#
# Saves in dist\xianlu\saves are kept between builds.

param(
    [string]$GodotExe = "",
    [switch]$NoShortcut
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not $GodotExe) { $GodotExe = $env:GODOT_EXE }
if (-not $GodotExe) {
    $candidate = 'C:\Users\tqt12\Downloads\Godot_v4.8-stable_win64.exe\Godot_v4.8-stable_win64.exe'
    if (Test-Path $candidate) { $GodotExe = $candidate }
}
if (-not $GodotExe -or -not (Test-Path $GodotExe)) {
    throw "Could not locate Godot 4.8 executable; pass -GodotExe <path> or set GODOT_EXE."
}

$hash = (git rev-parse --short HEAD 2>$null)
if (-not $hash) { $hash = 'local' }
$dirty = (git status --porcelain 2>$null)
if ($dirty) { $hash = "$hash+" }
$buildLabel = "$hash $(Get-Date -Format 'yyyy-MM-dd HH:mm')"
$env:XIANLU_BUILD = $buildLabel

# Use the MSVC environment if the linker isn't already on PATH.
$build = 'cargo build --release -p godot_bridge'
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

# Runtime executables + GDExtension library.
Copy-Item $GodotExe (Join-Path $dest 'xianlu.exe') -Force
$godotDir = Split-Path -Parent $GodotExe
$consoleExe = Get-ChildItem -Path $godotDir -Filter '*console*.exe' -ErrorAction SilentlyContinue | Select-Object -First 1
if ($consoleExe) {
    Copy-Item $consoleExe.FullName (Join-Path $dest 'xianlu_console.exe') -Force
}
Copy-Item (Join-Path $root 'target\release\godot_bridge.dll') (Join-Path $dest 'godot_bridge.dll') -Force

# Godot project scenes, scripts, shader (strip editor-only MCP plugin/autoload for standalone runtime).
foreach ($f in @('main.tscn', 'main.gd', 'palette.gdshader', 'icon.svg')) {
    Copy-Item (Join-Path $root "godot\xianlu\$f") (Join-Path $dest $f) -Force
}
$gdext = @"
[configuration]
entry_symbol = "gdext_rust_init"
compatibility_minimum = 4.1
reloadable = true

[libraries]
windows.debug.x86_64 = "res://godot_bridge.dll"
windows.release.x86_64 = "res://godot_bridge.dll"
"@
[System.IO.File]::WriteAllText((Join-Path $dest 'xianlu.gdextension'), $gdext, [System.Text.UTF8Encoding]::new($false))

$proj = [System.IO.File]::ReadAllText((Join-Path $root 'godot\xianlu\project.godot'))
$proj = $proj -replace 'config/name="xianlu"', "config/name=`"Xianlu - build $buildLabel`""
$proj = [System.Text.RegularExpressions.Regex]::Replace($proj, '\[autoload\]\r?\n\r?\n?GodotAntigravityRuntime=.*\r?\n?', '')
$proj = [System.Text.RegularExpressions.Regex]::Replace($proj, '\[editor_plugins\]\r?\n\r?\n?enabled=.*\r?\n?', '')
[System.IO.File]::WriteAllText((Join-Path $dest 'project.godot'), $proj, [System.Text.UTF8Encoding]::new($false))

$destGodot = Join-Path $dest '.godot'
New-Item -ItemType Directory -Force -Path $destGodot | Out-Null
[System.IO.File]::WriteAllText((Join-Path $destGodot 'extension_list.cfg'), "res://xianlu.gdextension`n", [System.Text.UTF8Encoding]::new($false))

# Mirror mods folder (keeps saves/ untouched).
robocopy (Join-Path $root 'mods') (Join-Path $dest 'mods') /MIR /NFL /NDL /NJH /NJS /NP | Out-Null
if ($LASTEXITCODE -ge 8) { throw "copying mods failed ($LASTEXITCODE)" }
Copy-Item (Join-Path $root 'docs\PLAYING.md') (Join-Path $dest 'PLAYING.md') -Force
[System.IO.File]::WriteAllText((Join-Path $dest 'BUILD.txt'), "xianlu build $buildLabel`n", [System.Text.UTF8Encoding]::new($false))

if (-not $NoShortcut) {
    $shell = New-Object -ComObject WScript.Shell
    foreach ($dir in @($root, 'C:\Users\tqt12\Downloads\maggiedaggie')) {
        if (Test-Path $dir) {
            $link = $shell.CreateShortcut((Join-Path $dir 'Play Xianlu.lnk'))
            $link.TargetPath = Join-Path $dest 'xianlu.exe'
            $link.WorkingDirectory = $dest
            $link.Description = "Xianlu ($buildLabel)"
            $link.Save()
        }
    }
}

Write-Host "Packaged xianlu $buildLabel -> $dest"
exit 0

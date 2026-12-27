# Builds a playable release of Xianlu (Godot 4.8 + godot_bridge) into dist\xianlu and
# refreshes the "Play Xianlu" shortcut.
#
#   powershell -ExecutionPolicy Bypass -File scripts\package.ps1
#
# Saves in dist\xianlu\saves are kept between builds.

param(
    [string]$GodotExe = "",
    [string]$TemplateExe = "",
    [switch]$Fast,
    [switch]$FastRelease,
    [switch]$PruneTarget,
    [switch]$NoShortcut,
    [switch]$Itch,
    [string]$FileSuffix = "v0530"
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

function New-GlobalScriptClassCache {
    param([string]$GdDir)
    $entries = @()
    Get-ChildItem -Path $GdDir -Filter '*.gd' | Sort-Object Name | ForEach-Object {
        $lines = [System.IO.File]::ReadAllLines($_.FullName)
        $clsName = $null
        $baseName = 'Node'
        $isTool = 'false'
        foreach ($line in $lines) {
            if ($line -match '^\s*@tool\b') { $isTool = 'true' }
            elseif (-not $clsName -and $line -match '^\s*class_name\s+([A-Za-z_][A-Za-z0-9_]*)') { $clsName = $Matches[1] }
            elseif ($line -match '^\s*extends\s+([A-Za-z_][A-Za-z0-9_]*)') { $baseName = $Matches[1] }
        }
        if ($clsName) {
            $resPath = "res://$($_.Name)"
            $entries += "{`n`"base`": &`"$baseName`",`n`"class`": &`"$clsName`",`n`"icon`": `"`",`n`"is_abstract`": false,`n`"is_tool`": $isTool,`n`"language`": &`"GDScript`",`n`"path`": `"$resPath`"`n}"
        }
    }
    if ($entries.Count -eq 0) {
        return "list=[]`n"
    }
    return "list=[" + ($entries -join ', ') + "]`n"
}

if ($Itch -and ($Fast -or $FastRelease)) {
    throw "-Itch requires a full release build; omit -Fast and -FastRelease."
}

if (-not $GodotExe) { $GodotExe = $env:GODOT_EXE }
if (-not $GodotExe) {
    $candidate = 'C:\Users\tqt12\Downloads\Godot_v4.8-stable_win64.exe\Godot_v4.8-stable_win64.exe'
    if (Test-Path $candidate) { $GodotExe = $candidate }
}

if (-not $TemplateExe) { $TemplateExe = $env:GODOT_RELEASE_TEMPLATE }
if (-not $TemplateExe) {
    $tplCandidate = Join-Path $env:APPDATA 'Godot\export_templates\4.8.stable\windows_release_x86_64.exe'
    if (Test-Path $tplCandidate) { $TemplateExe = $tplCandidate }
}

$runtimeExe = if ($TemplateExe -and (Test-Path $TemplateExe)) { $TemplateExe } else { $GodotExe }
if (-not $runtimeExe -or -not (Test-Path $runtimeExe)) {
    throw "Could not locate Godot 4.8 executable or export template; pass -GodotExe / -TemplateExe or set GODOT_EXE."
}

$hash = (git rev-parse --short HEAD 2>$null)
if (-not $hash) { $hash = 'local' }
$dirty = (git status --porcelain 2>$null)
if ($dirty) { $hash = "$hash+" }
$buildLabel = "$hash $(Get-Date -Format 'yyyy-MM-dd HH:mm')"
$env:XIANLU_BUILD = $buildLabel

# Use the MSVC environment if the linker isn't already on PATH.
$profileDir = if ($Fast) { 'debug' } elseif ($FastRelease) { 'release-fast' } else { 'release' }
$build = if ($Fast) { 'cargo build -p godot_bridge' } elseif ($FastRelease) { 'cargo build --profile release-fast -p godot_bridge' } else { 'cargo build --release -p godot_bridge' }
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
Copy-Item $runtimeExe (Join-Path $dest 'xianlu.exe') -Force
$runtimeDir = Split-Path -Parent $runtimeExe
$consoleExe = Get-ChildItem -Path $runtimeDir -Filter '*console*.exe' -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $consoleExe -and $GodotExe -and (Test-Path $GodotExe)) {
    $consoleExe = Get-ChildItem -Path (Split-Path -Parent $GodotExe) -Filter '*console*.exe' -ErrorAction SilentlyContinue | Select-Object -First 1
}
if ($consoleExe) {
    Copy-Item $consoleExe.FullName (Join-Path $dest 'xianlu_console.exe') -Force
}
Copy-Item (Join-Path $root "target\$profileDir\godot_bridge.dll") (Join-Path $dest 'godot_bridge.dll') -Force

# Godot project scenes, scripts, shader, icons (strip editor-only MCP plugin/autoload for standalone runtime).
foreach ($f in @('main.tscn', 'icon.png', 'icon.ico', 'icon.svg')) {
    $src = Join-Path $root "godot\xianlu\$f"
    if (Test-Path $src) { Copy-Item $src (Join-Path $dest $f) -Force }
}
Get-ChildItem $dest -Filter '*.gdshader' -ErrorAction SilentlyContinue | Remove-Item -Force
Get-ChildItem (Join-Path $root 'godot\xianlu') -Filter '*.gdshader' | ForEach-Object {
    Copy-Item $_.FullName (Join-Path $dest $_.Name) -Force
}
Get-ChildItem $dest -Filter '*.gd' -ErrorAction SilentlyContinue | Remove-Item -Force
Get-ChildItem (Join-Path $root 'godot\xianlu') -Filter '*.gd' | ForEach-Object {
    Copy-Item $_.FullName (Join-Path $dest $_.Name) -Force
}
if (Test-Path (Join-Path $root 'godot\xianlu\scenes')) {
    New-Item -ItemType Directory -Force -Path (Join-Path $dest 'scenes') | Out-Null
    Copy-Item (Join-Path $root 'godot\xianlu\scenes\*.tscn') (Join-Path $dest 'scenes') -Force
}
if (Test-Path (Join-Path $root 'godot\xianlu\assets')) {
    robocopy (Join-Path $root 'godot\xianlu\assets') (Join-Path $dest 'assets') /MIR /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "copying assets failed ($LASTEXITCODE)" }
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
$classCache = New-GlobalScriptClassCache -GdDir (Join-Path $root 'godot\xianlu')
[System.IO.File]::WriteAllText((Join-Path $destGodot 'global_script_class_cache.cfg'), $classCache, [System.Text.UTF8Encoding]::new($false))

# Mirror mods folder (keeps saves/ untouched).
robocopy (Join-Path $root 'mods') (Join-Path $dest 'mods') /MIR /NFL /NDL /NJH /NJS /NP | Out-Null
if ($LASTEXITCODE -ge 8) { throw "copying mods failed ($LASTEXITCODE)" }
Copy-Item (Join-Path $root 'docs\PLAYING.md') (Join-Path $dest 'PLAYING.md') -Force
Copy-Item (Join-Path $root 'CHANGELOG.md') (Join-Path $dest 'CHANGELOG.md') -Force
Copy-Item (Join-Path $root 'LICENSE') (Join-Path $dest 'LICENSE') -Force
[System.IO.File]::WriteAllText((Join-Path $dest 'BUILD.txt'), "xianlu build $buildLabel`n", [System.Text.UTF8Encoding]::new($false))

if (-not $NoShortcut) {
    $shell = New-Object -ComObject WScript.Shell
    foreach ($dir in @($root, 'C:\Users\tqt12\Downloads\maggiedaggie', 'C:\Users\tqt12\maggiedaggie')) {
        if (Test-Path $dir) {
            $link = $shell.CreateShortcut((Join-Path $dir 'Play Xianlu.lnk'))
            $link.TargetPath = Join-Path $dest 'xianlu.exe'
            $link.WorkingDirectory = $dest
            $ico = Join-Path $dest 'icon.ico'
            if (Test-Path $ico) { $link.IconLocation = $ico }
            $link.Description = "Xianlu ($buildLabel)"
            $link.Save()
        }
    }
}

if ($Itch) {
    $itchDest = Join-Path $root 'dist\xianlu-itch'
    $zipPath = Join-Path $root "dist\xianlu-win64-alpha-$FileSuffix.zip"
    $legacyZip = Join-Path $root 'dist\xianlu-win64-alpha.zip'
    $assetsDir = Join-Path $root 'dist\itch_assets'
    if (Test-Path $itchDest) { Remove-Item $itchDest -Recurse -Force }
    if (Test-Path $zipPath) { Remove-Item $zipPath -Force }
    if ($legacyZip -ne $zipPath -and (Test-Path $legacyZip)) { Remove-Item $legacyZip -Force }
    New-Item -ItemType Directory -Force -Path $itchDest | Out-Null
    New-Item -ItemType Directory -Force -Path $assetsDir | Out-Null

    # Clean player-only runtime binary + GDExtension (no console exe, no saves, no dev clutter).
    Copy-Item $runtimeExe (Join-Path $itchDest 'xianlu.exe') -Force
    Copy-Item (Join-Path $root "target\$profileDir\godot_bridge.dll") (Join-Path $itchDest 'godot_bridge.dll') -Force

    foreach ($f in @('main.tscn', 'icon.png', 'icon.ico')) {
        $src = Join-Path $root "godot\xianlu\$f"
        if (Test-Path $src) { Copy-Item $src (Join-Path $itchDest $f) -Force }
    }
    Get-ChildItem (Join-Path $root 'godot\xianlu') -Filter '*.gdshader' | ForEach-Object {
        Copy-Item $_.FullName (Join-Path $itchDest $_.Name) -Force
    }
    Get-ChildItem (Join-Path $root 'godot\xianlu') -Filter '*.gd' | ForEach-Object {
        Copy-Item $_.FullName (Join-Path $itchDest $_.Name) -Force
    }
    if (Test-Path (Join-Path $root 'godot\xianlu\scenes')) {
        New-Item -ItemType Directory -Force -Path (Join-Path $itchDest 'scenes') | Out-Null
        Copy-Item (Join-Path $root 'godot\xianlu\scenes\*.tscn') (Join-Path $itchDest 'scenes') -Force
    }
    if (Test-Path (Join-Path $root 'godot\xianlu\assets')) {
        robocopy (Join-Path $root 'godot\xianlu\assets') (Join-Path $itchDest 'assets') /MIR /NFL /NDL /NJH /NJS /NP | Out-Null
        if ($LASTEXITCODE -ge 8) { throw "copying assets to itch package failed ($LASTEXITCODE)" }
    }

    $itchGdext = @"
[configuration]
entry_symbol = "gdext_rust_init"
compatibility_minimum = 4.1
reloadable = false

[libraries]
windows.debug.x86_64 = "res://godot_bridge.dll"
windows.release.x86_64 = "res://godot_bridge.dll"
"@
    [System.IO.File]::WriteAllText((Join-Path $itchDest 'xianlu.gdextension'), $itchGdext, [System.Text.UTF8Encoding]::new($false))

    $itchProj = [System.IO.File]::ReadAllText((Join-Path $root 'godot\xianlu\project.godot'))
    $itchProj = $itchProj -replace 'config/name="xianlu"', 'config/name="Xianlu"'
    $itchProj = [System.Text.RegularExpressions.Regex]::Replace($itchProj, '\[autoload\]\r?\n\r?\n?GodotAntigravityRuntime=.*\r?\n?', '')
    $itchProj = [System.Text.RegularExpressions.Regex]::Replace($itchProj, '\[editor_plugins\]\r?\n\r?\n?enabled=.*\r?\n?', '')
    [System.IO.File]::WriteAllText((Join-Path $itchDest 'project.godot'), $itchProj, [System.Text.UTF8Encoding]::new($false))

    $itchGodot = Join-Path $itchDest '.godot'
    New-Item -ItemType Directory -Force -Path $itchGodot | Out-Null
    [System.IO.File]::WriteAllText((Join-Path $itchGodot 'extension_list.cfg'), "res://xianlu.gdextension`n", [System.Text.UTF8Encoding]::new($false))
    [System.IO.File]::WriteAllText((Join-Path $itchGodot 'global_script_class_cache.cfg'), $classCache, [System.Text.UTF8Encoding]::new($false))

    robocopy (Join-Path $root 'mods') (Join-Path $itchDest 'mods') /MIR /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "copying mods to itch package failed ($LASTEXITCODE)" }

    Copy-Item (Join-Path $root 'docs\ITCH_README.txt') (Join-Path $itchDest 'README.txt') -Force
    Copy-Item (Join-Path $root 'CHANGELOG.md') (Join-Path $itchDest 'CHANGELOG.md') -Force
    Copy-Item (Join-Path $root 'docs\ROADMAP_PUBLIC.md') (Join-Path $itchDest 'ROADMAP.md') -Force
    Copy-Item (Join-Path $root 'docs\PLAYING.md') (Join-Path $itchDest 'PLAYING.md') -Force
    Copy-Item (Join-Path $root 'docs\MODDING.md') (Join-Path $itchDest 'MODDING.md') -Force
    Copy-Item (Join-Path $root 'LICENSE') (Join-Path $itchDest 'LICENSE') -Force
    [System.IO.File]::WriteAllText((Join-Path $itchDest 'BUILD.txt'), "Xianlu Early Alpha ($buildLabel)`n", [System.Text.UTF8Encoding]::new($false))

    Compress-Archive -Path (Join-Path $itchDest '*') -DestinationPath $zipPath -CompressionLevel Optimal
    foreach ($cover in @('itch_cover_630x500.png', 'itch_cover_1260x1000.png')) {
        $cs = Join-Path $root "art\$cover"
        if (Test-Path $cs) { Copy-Item $cs (Join-Path $assetsDir $cover) -Force }
    }
    $zipInfo = Get-Item $zipPath
    $zipMb = [Math]::Round($zipInfo.Length / 1MB, 2)
    Write-Host "Packaged clean itch.io release -> $itchDest"
    Write-Host "Compressed archive -> $zipPath ($zipMb MB / $($zipInfo.Length) bytes)"
}

if ($PruneTarget) {
    foreach ($inc in @('target\debug\incremental', 'target\release\incremental', 'target\release-fast\incremental')) {
        $p = Join-Path $root $inc
        if (Test-Path $p) { Remove-Item $p -Recurse -Force -ErrorAction SilentlyContinue }
    }
}

Write-Host "Packaged xianlu $buildLabel -> $dest"
exit 0

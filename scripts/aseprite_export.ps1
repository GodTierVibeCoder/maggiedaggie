param(
    [string]$Name = "",
    [string]$Import = "",
    [ValidateSet("reference", "portrait")]
    [string]$Mode = "reference",
    [switch]$Open,
    [switch]$RequireTransparentCorner,
    [switch]$NoSplitOutline,
    [switch]$Sheet
)

$ErrorActionPreference = "Stop"

function Find-AsepriteExe {
    $candidates = @()
    if ($env:ASEPRITE_EXE) {
        $candidates += $env:ASEPRITE_EXE
    }
    $candidates += "C:\Program Files\Aseprite\Aseprite.exe"
    $candidates += "C:\Program Files (x86)\Steam\steamapps\common\Aseprite\Aseprite.exe"
    $cmd = Get-Command aseprite -ErrorAction SilentlyContinue
    if ($cmd) {
        $candidates += $cmd.Source
    }
    foreach ($path in $candidates) {
        if ($path -and (Test-Path -LiteralPath $path)) {
            return (Resolve-Path -LiteralPath $path).Path
        }
    }
    throw "Aseprite.exe not found. Install Aseprite or set ASEPRITE_EXE to its full path."
}

function Invoke-AsepriteBatch {
    param(
        [string]$ExePath,
        [string[]]$ArgList
    )
    $outLog = Join-Path $env:TEMP ("xianlu_ase_out_" + [guid]::NewGuid().ToString("N") + ".txt")
    $errLog = Join-Path $env:TEMP ("xianlu_ase_err_" + [guid]::NewGuid().ToString("N") + ".txt")
    try {
        $proc = Start-Process -FilePath $ExePath -ArgumentList $ArgList -Wait -PassThru `
            -NoNewWindow -RedirectStandardOutput $outLog -RedirectStandardError $errLog
        if (Test-Path -LiteralPath $outLog) {
            Get-Content -LiteralPath $outLog | ForEach-Object { Write-Host $_ }
        }
        if (Test-Path -LiteralPath $errLog) {
            Get-Content -LiteralPath $errLog | ForEach-Object { Write-Host $_ }
        }
        return $proc.ExitCode
    } finally {
        Remove-Item -LiteralPath $outLog, $errLog -ErrorAction SilentlyContinue
    }
}

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$aseExe = Find-AsepriteExe
$aseDir = Join-Path $repoRoot "art\aseprite"
$targetDir = if ($Mode -eq "portrait") {
    Join-Path $repoRoot "mods\core\portraits"
} else {
    Join-Path $repoRoot "mods\core\sprites"
}

if ($Import) {
    $cleanName = $Import.Trim() -replace '\.(png|aseprite|ase)$', ''
    $inPng = Join-Path $targetDir "$cleanName.png"
    if (-not (Test-Path -LiteralPath $inPng)) {
        throw "Input PNG not found: $inPng"
    }
    New-Item -ItemType Directory -Force -Path $aseDir | Out-Null
    $outAse = Join-Path $aseDir "$cleanName.aseprite"
    $importLua = Join-Path $PSScriptRoot "aseprite\cli\import_png_to_aseprite.lua"
    $splitFlag = if ($NoSplitOutline) { "false" } else { "true" }

    $exit = Invoke-AsepriteBatch -ExePath $aseExe -ArgList @(
        "-b",
        "--script-param", "`"in=$inPng`"",
        "--script-param", "`"out=$outAse`"",
        "--script-param", "mode=$Mode",
        "--script-param", "split_outline=$splitFlag",
        "--script", "`"$importLua`""
    )
    if ($exit -ne 0) {
        throw "Import failed for $cleanName (exit $exit)"
    }

    if ($Open) {
        Start-Process -FilePath $aseExe -ArgumentList @("`"$outAse`"") | Out-Null
    }
    exit 0
}

$exportLua = Join-Path $PSScriptRoot "aseprite\cli\export_sprite.lua"
$reqCornerFlag = if ($RequireTransparentCorner) { "true" } else { "false" }
$sheetFlag = if ($Sheet) { "true" } else { "false" }

if ($Name) {
    $cleanName = $Name.Trim() -replace '\.(png|aseprite|ase)$', ''
    $asePath = Join-Path $aseDir "$cleanName.aseprite"
    if (-not (Test-Path -LiteralPath $asePath)) {
        $altPath = Join-Path $aseDir "$cleanName.ase"
        if (Test-Path -LiteralPath $altPath) {
            $asePath = $altPath
        } else {
            throw "Aseprite source not found: $asePath"
        }
    }
    $outPng = Join-Path $targetDir "$cleanName.png"
    $exit = Invoke-AsepriteBatch -ExePath $aseExe -ArgList @(
        "-b",
        "`"$asePath`"",
        "--script-param", "`"out=$outPng`"",
        "--script-param", "mode=$Mode",
        "--script-param", "snap=true",
        "--script-param", "require_transparent_corner=$reqCornerFlag",
        "--script-param", "sheet=$sheetFlag",
        "--script", "`"$exportLua`""
    )
    if ($exit -ne 0) {
        throw "Export failed for $cleanName (exit $exit)"
    }
    if ($Open) {
        Start-Process -FilePath $aseExe -ArgumentList @("`"$asePath`"") | Out-Null
    }
    exit 0
}

if (-not (Test-Path -LiteralPath $aseDir)) {
    Write-Host "No art/aseprite directory yet; nothing to batch export."
    exit 0
}

$files = Get-ChildItem -LiteralPath $aseDir -File | Where-Object {
    ($_.Extension -eq ".aseprite" -or $_.Extension -eq ".ase") -and (-not $_.Name.StartsWith("_"))
} | Sort-Object Name

if ($files.Count -eq 0) {
    Write-Host "No editable sprite files found in $aseDir (underscore-prefixed templates are skipped)."
    exit 0
}

$exported = 0
foreach ($file in $files) {
    $stem = [System.IO.Path]::GetFileNameWithoutExtension($file.Name)
    $outPng = Join-Path $targetDir "$stem.png"
    $exit = Invoke-AsepriteBatch -ExePath $aseExe -ArgList @(
        "-b",
        "`"$($file.FullName)`"",
        "--script-param", "`"out=$outPng`"",
        "--script-param", "mode=$Mode",
        "--script-param", "snap=true",
        "--script-param", "require_transparent_corner=$reqCornerFlag",
        "--script-param", "sheet=$sheetFlag",
        "--script", "`"$exportLua`""
    )
    if ($exit -ne 0) {
        throw "Batch export failed for $($file.Name) (exit $exit)"
    }
    $exported++
}

Write-Host "Batch exported $exported Aseprite file(s) into $targetDir"

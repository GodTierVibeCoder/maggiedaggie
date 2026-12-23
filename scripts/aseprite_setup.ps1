param(
    [switch]$Force,
    [switch]$SkipSmokeTest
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
Write-Host "Using Aseprite: $aseExe"

# 1. Sync palettes from mods/core/*.toml into art/palettes/ and %APPDATA%\Aseprite\extensions\xianlu-palettes\
$syncPy = Join-Path $PSScriptRoot "aseprite_sync_palettes.py"
python $syncPy
if ($LASTEXITCODE -ne 0) {
    throw "aseprite_sync_palettes.py failed with exit code $LASTEXITCODE"
}

# 2. Install interactive GUI scripts + shared library + generated palette table into Aseprite scripts folder
$aseAppData = Join-Path $env:APPDATA "Aseprite"
$scriptsTarget = Join-Path $aseAppData "scripts\Xianlu"
New-Item -ItemType Directory -Force -Path $scriptsTarget | Out-Null

$luaLibSrc = Join-Path $PSScriptRoot "aseprite\xianlu_lib.lua"
$luaPalSrc = Join-Path $repoRoot "art\palettes\xianlu_palettes.lua"
$guiSrcDir = Join-Path $PSScriptRoot "aseprite\gui"

Copy-Item -LiteralPath $luaLibSrc -Destination (Join-Path $scriptsTarget "xianlu_lib.lua") -Force
Copy-Item -LiteralPath $luaPalSrc -Destination (Join-Path $scriptsTarget "xianlu_palettes.lua") -Force

$guiScripts = Get-ChildItem -LiteralPath $guiSrcDir -Filter "*.lua" -File
foreach ($gs in $guiScripts) {
    Copy-Item -LiteralPath $gs.FullName -Destination (Join-Path $scriptsTarget $gs.Name) -Force
}
Write-Host "Installed $($guiScripts.Count) GUI script(s) + helper library into $scriptsTarget"

# 3. Generate reusable layered .aseprite templates in art/aseprite/
$aseDir = Join-Path $repoRoot "art\aseprite"
New-Item -ItemType Directory -Force -Path $aseDir | Out-Null
$createTemplateLua = Join-Path $PSScriptRoot "aseprite\cli\create_template.lua"

$templates = @(
    @{ File = "_template_48x48.aseprite"; Width = 48; Height = 48; Mode = "reference" },
    @{ File = "_template_96x96_portrait.aseprite"; Width = 96; Height = 96; Mode = "portrait" }
)

foreach ($tpl in $templates) {
    $tplPath = Join-Path $aseDir $tpl.File
    if ($Force -or -not (Test-Path -LiteralPath $tplPath)) {
        $exit = Invoke-AsepriteBatch -ExePath $aseExe -ArgList @(
            "-b",
            "--script-param", "`"out=$tplPath`"",
            "--script-param", "width=$($tpl.Width)",
            "--script-param", "height=$($tpl.Height)",
            "--script-param", "mode=$($tpl.Mode)",
            "--script", "`"$createTemplateLua`""
        )
        if ($exit -ne 0) {
            throw "Failed creating template $tplPath (exit $exit)"
        }
    } else {
        Write-Host "Template already exists (use -Force to rebuild): $tplPath"
    }
}

# 4. Headless round-trip smoke test inside %TEMP%\xianlu_aseprite_smoke\
if (-not $SkipSmokeTest) {
    $smokeDir = Join-Path $env:TEMP "xianlu_aseprite_smoke"
    if (Test-Path -LiteralPath $smokeDir) {
        Remove-Item -LiteralPath $smokeDir -Recurse -Force
    }
    New-Item -ItemType Directory -Force -Path $smokeDir | Out-Null

    try {
        $samplePng = Join-Path $repoRoot "mods\core\sprites\starfall_heaven_jian.png"
        if (-not (Test-Path -LiteralPath $samplePng)) {
            throw "Smoke test sample sprite not found: $samplePng"
        }
        $tempAse = Join-Path $smokeDir "roundtrip.aseprite"
        $tempPng = Join-Path $smokeDir "roundtrip.png"
        $importLua = Join-Path $PSScriptRoot "aseprite\cli\import_png_to_aseprite.lua"
        $exportLua = Join-Path $PSScriptRoot "aseprite\cli\export_sprite.lua"

        $exit = Invoke-AsepriteBatch -ExePath $aseExe -ArgList @(
            "-b",
            "--script-param", "`"in=$samplePng`"",
            "--script-param", "`"out=$tempAse`"",
            "--script-param", "mode=reference",
            "--script-param", "split_outline=true",
            "--script", "`"$importLua`""
        )
        if ($exit -ne 0) {
            throw "Smoke import failed with exit code $exit"
        }

        $exit = Invoke-AsepriteBatch -ExePath $aseExe -ArgList @(
            "-b",
            "`"$tempAse`"",
            "--script-param", "`"out=$tempPng`"",
            "--script-param", "mode=reference",
            "--script-param", "snap=true",
            "--script", "`"$exportLua`""
        )
        if ($exit -ne 0) {
            throw "Smoke export failed with exit code $exit"
        }

        $compareLua = Join-Path $smokeDir "compare_png.lua"
        $compareCode = @'
local pc = app.pixelColor
local a_path = app.params["a"]
local b_path = app.params["b"]
local sa = app.open(a_path)
local sb = app.open(b_path)
if not sa or not sb then error("failed to open PNGs for comparison") end
if sa.width ~= sb.width or sa.height ~= sb.height then
  error(string.format("dimension mismatch: %dx%d vs %dx%d", sa.width, sa.height, sb.width, sb.height))
end
local ia = Image(sa.width, sa.height, ColorMode.RGB)
local ib = Image(sb.width, sb.height, ColorMode.RGB)
ia:clear(pc.rgba(0, 0, 0, 0))
ib:clear(pc.rgba(0, 0, 0, 0))
ia:drawSprite(sa, 1)
ib:drawSprite(sb, 1)
local diffs = 0
for y = 0, sa.height - 1 do
  for x = 0, sa.width - 1 do
    local pa = ia:getPixel(x, y)
    local pb = ib:getPixel(x, y)
    local aa, ab = pc.rgbaA(pa), pc.rgbaA(pb)
    if aa ~= ab then
      diffs = diffs + 1
    elseif aa > 0 then
      if pc.rgbaR(pa) ~= pc.rgbaR(pb) or pc.rgbaG(pa) ~= pc.rgbaG(pb) or pc.rgbaB(pa) ~= pc.rgbaB(pb) then
        diffs = diffs + 1
      end
    end
  end
end
local w, h = sa.width, sa.height
sa:close()
sb:close()
if diffs > 0 then
  error(string.format("round-trip pixel mismatch: %d differing pixels (%dx%d)", diffs, w, h))
end
print(string.format("SMOKE TEST OK: %dx%d round-trip exact match (0 diff pixels)", w, h))
'@
        [System.IO.File]::WriteAllText($compareLua, $compareCode, (New-Object System.Text.UTF8Encoding($false)))
        $exit = Invoke-AsepriteBatch -ExePath $aseExe -ArgList @(
            "-b",
            "--script-param", "`"a=$samplePng`"",
            "--script-param", "`"b=$tempPng`"",
            "--script", "`"$compareLua`""
        )
        if ($exit -ne 0) {
            throw "Smoke round-trip comparison failed with exit code $exit"
        }
    } finally {
        if (Test-Path -LiteralPath $smokeDir) {
            Remove-Item -LiteralPath $smokeDir -Recurse -Force
        }
    }
}

Write-Host ""
Write-Host "Aseprite setup complete."
Write-Host "If Aseprite is already open, run File -> Scripts -> Rescan Scripts Folder (or restart Aseprite) to see Xianlu palettes and scripts."

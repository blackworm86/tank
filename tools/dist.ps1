# Rustline Commander: builds the game in release and puts it in dist\rustline\, a folder that runs anywhere with a
# double click on rustline.exe (ADR-0001; production/porting-plan.md). dist\ is in .gitignore: the folder is rebuilt,
# never committed.
#
#   powershell -ExecutionPolicy Bypass -File tools\dist.ps1
#
# The game finds config\game.toml next to its executable (src/config.rs, find_config), so the folder can be copied
# or zipped as it is.

$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..')
$out = Join-Path $root 'dist\rustline'

Push-Location $root
try {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed ($LASTEXITCODE)" }

    if (Test-Path $out) { Remove-Item -Recurse -Force $out }
    New-Item -ItemType Directory -Force $out | Out-Null
    Copy-Item 'target\release\rustline.exe' $out
    Copy-Item -Recurse 'config' (Join-Path $out 'config')
    Copy-Item -Recurse 'data' (Join-Path $out 'data')
    if (Test-Path 'assets') { Copy-Item -Recurse 'assets' (Join-Path $out 'assets') }

    $commit = (git rev-parse --short HEAD).Trim()
    $dirty = if (git status --porcelain -- src config Cargo.toml Cargo.lock) { ' (with uncommitted changes)' } else { '' }
    @"
Rustline Commander, build $commit$dirty of $(Get-Date -Format 'yyyy-MM-dd HH:mm').

Start: double click rustline.exe. It opens on the title screen: pick the hull with the arrows or a click,
Enter for a new campaign, C to go on with the saved one. Close the window to quit.
The game values are in config\game.toml and data\: change them and start again. The campaign is saved in saves\.
From a terminal in this folder:
  .\rustline.exe                    the title screen, as the double click
  .\rustline.exe --test             the test scene, played straight (no title, no campaign)
  .\rustline.exe --test --hull mbt  the test scene with another hull (apc, light, mbt)
  .\rustline.exe --smoke            draws a few frames and prints the frame numbers
  .\rustline.exe --shot shot.png    takes one screenshot and exits
"@ | Set-Content -Encoding utf8 (Join-Path $out 'LEGGIMI.txt')

    $mb = [math]::Round((Get-ChildItem -Recurse $out | Measure-Object Length -Sum).Sum / 1MB, 1)
    Write-Host "dist ready: $out ($mb MB, build $commit$dirty)"
}
finally {
    Pop-Location
}

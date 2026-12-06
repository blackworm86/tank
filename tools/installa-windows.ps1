<#
.SYNOPSIS
    Installa tutto cio' che serve per Rustline Commander su Windows 10/11, scarica il gioco e lo avvia.

.DESCRIPTION
    Passi, ognuno saltato se e' gia' fatto:
      1. Git                               (winget: Git.Git)
      2. Visual Studio 2022 Build Tools    (winget: Microsoft.VisualStudio.2022.BuildTools,
         con il carico "Sviluppo di applicazioni desktop con C++": il compilatore e il linker MSVC e
         Windows SDK, che Rust usa su Windows)
      3. Rust                              (winget: Rustlang.Rustup, poi la toolchain stable)
      4. Il gioco                          (git clone di https://github.com/blackworm86/tank, o git pull se c'e' gia')
      5. Compila e avvia                   (cargo run --release)

    Usa winget, che c'e' gia' su Windows 10 (21H1 e successivi) e Windows 11 ("Programma di installazione app" del
    Microsoft Store). L'installazione di Visual Studio chiede il permesso di amministratore: rispondi Si.
    Le installazioni richiedono internet e, la prima volta, 20-40 minuti in tutto.

.PARAMETER Cartella
    Dove mettere il gioco. Predefinita: la cartella "tank" nella tua cartella utente.

.PARAMETER NonAvviare
    Installa e compila, ma non avvia il gioco.

.PARAMETER SoloControllo
    Non installa niente: dice soltanto cosa c'e' gia' e cosa manca.

.EXAMPLE
    # Da una finestra di PowerShell, senza aver scaricato niente:
    powershell -ExecutionPolicy Bypass -Command "& ([scriptblock]::Create((irm https://raw.githubusercontent.com/blackworm86/tank/main/tools/installa-windows.ps1)))"

.EXAMPLE
    # Dalla cartella del gioco gia' scaricato:
    powershell -ExecutionPolicy Bypass -File .\tools\installa-windows.ps1
#>
param(
    [string]$Cartella = (Join-Path $HOME 'tank'),
    [switch]$NonAvviare,
    [switch]$SoloControllo
)

$ErrorActionPreference = 'Stop'
$Repo = 'https://github.com/blackworm86/tank.git'

function Write-Passo([string]$testo) { Write-Host ''; Write-Host "==> $testo" -ForegroundColor Cyan }
function Write-Ok([string]$testo) { Write-Host "    OK: $testo" -ForegroundColor Green }
function Write-Manca([string]$testo) { Write-Host "    MANCA: $testo" -ForegroundColor Yellow }

# Rilegge il PATH dal registro, cosi' i programmi appena installati si trovano senza riaprire la finestra.
function Update-Percorso {
    $macchina = [Environment]::GetEnvironmentVariable('Path', 'Machine')
    $utente = [Environment]::GetEnvironmentVariable('Path', 'User')
    $env:Path = "$macchina;$utente"
    $cargo = Join-Path $HOME '.cargo\bin'
    if ((Test-Path $cargo) -and ($env:Path -notlike "*$cargo*")) { $env:Path = "$cargo;$env:Path" }
}

function Test-Comando([string]$nome) { [bool](Get-Command $nome -ErrorAction SilentlyContinue) }

# Il compilatore C++ di Visual Studio (MSVC) c'e' se vswhere trova un'installazione con gli strumenti x64.
function Test-Msvc {
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (-not (Test-Path $vswhere)) { return $false }
    $dove = & $vswhere -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    return [bool]$dove
}

function Install-ConWinget([string]$id, [string[]]$altro) {
    $argomenti = @('install', '--id', $id, '-e', '--source', 'winget', '--accept-package-agreements', '--accept-source-agreements') + $altro
    & winget @argomenti
    # winget restituisce un codice diverso da 0 anche per "gia' installato": il controllo vero lo fa chi chiama.
}

Write-Host 'Rustline Commander: installazione per Windows' -ForegroundColor White

if (-not $SoloControllo -and -not (Test-Comando 'winget')) {
    Write-Host ''
    Write-Host 'winget non c''e''. Installa "Programma di installazione app" (App Installer) dal Microsoft Store:' -ForegroundColor Red
    Write-Host '  https://apps.microsoft.com/detail/9NBLGGH4NNS1' -ForegroundColor Red
    Write-Host 'poi riapri PowerShell e rilancia questo script.' -ForegroundColor Red
    exit 1
}

Update-Percorso

# ---- 1. Git -------------------------------------------------------------------------------------------------------
Write-Passo '1/5 Git'
if (Test-Comando 'git') {
    Write-Ok (git --version)
} elseif ($SoloControllo) {
    Write-Manca 'Git'
} else {
    Install-ConWinget 'Git.Git' @()
    Update-Percorso
    if (-not (Test-Comando 'git')) { throw 'Git non risulta installato: chiudi e riapri PowerShell, poi rilancia lo script.' }
    Write-Ok (git --version)
}

# ---- 2. Visual Studio Build Tools (C++) ---------------------------------------------------------------------------
Write-Passo '2/5 Visual Studio 2022 Build Tools, carico "Sviluppo di applicazioni desktop con C++"'
if (Test-Msvc) {
    Write-Ok 'il compilatore C++ (MSVC) c''e'''
} elseif ($SoloControllo) {
    Write-Manca 'Visual Studio Build Tools con il C++'
} else {
    Write-Host '    Scarica circa 2-3 GB e ci mette 10-20 minuti. Windows chiede il permesso di amministratore: rispondi Si.'
    Install-ConWinget 'Microsoft.VisualStudio.2022.BuildTools' @(
        '--override', '--wait --passive --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended'
    )
    if (-not (Test-Msvc)) {
        throw ('Il compilatore C++ non risulta installato. Apri "Visual Studio Installer", scegli Modifica su ' +
            '"Build Tools 2022", spunta "Sviluppo di applicazioni desktop con C++" e premi Modifica; poi rilancia lo script.')
    }
    Write-Ok 'il compilatore C++ (MSVC) c''e'''
}

# ---- 3. Rust ------------------------------------------------------------------------------------------------------
Write-Passo '3/5 Rust (rustup e la toolchain stable)'
if ((Test-Comando 'cargo') -and (Test-Comando 'rustup')) {
    Write-Ok (cargo --version)
} elseif ($SoloControllo) {
    Write-Manca 'Rust'
} else {
    Install-ConWinget 'Rustlang.Rustup' @()
    Update-Percorso
    if (-not (Test-Comando 'rustup')) { throw 'rustup non risulta installato: chiudi e riapri PowerShell, poi rilancia lo script.' }
}
if (-not $SoloControllo) {
    # La toolchain stable per Windows con MSVC; il progetto chiede almeno Rust 1.97.1 (Cargo.toml, rust-version).
    & rustup toolchain install stable-x86_64-pc-windows-msvc --profile minimal
    & rustup default stable-x86_64-pc-windows-msvc
    Write-Ok (cargo --version)
}

# ---- 4. Il gioco --------------------------------------------------------------------------------------------------
Write-Passo "4/5 Il gioco, in $Cartella"
if (Test-Path (Join-Path $Cartella 'Cargo.toml')) {
    if ($SoloControllo) {
        Write-Ok 'gia'' scaricato'
    } else {
        & git -C $Cartella pull --ff-only
        Write-Ok 'aggiornato all''ultima versione'
    }
} elseif ($SoloControllo) {
    Write-Manca "il gioco non e' in $Cartella"
} else {
    # Solo l'ultima versione, senza la storia: molto piu' leggera.
    & git clone --depth 1 $Repo $Cartella
    if (-not (Test-Path (Join-Path $Cartella 'Cargo.toml'))) { throw "Il download del gioco non e' riuscito." }
    Write-Ok 'scaricato'
}

if ($SoloControllo) {
    Write-Host ''
    Write-Host 'Solo controllo: non ho installato niente.' -ForegroundColor White
    exit 0
}

# ---- 5. Compila e avvia -------------------------------------------------------------------------------------------
Write-Passo '5/5 Compilazione (la prima volta 10-20 minuti; le volte dopo pochi secondi)'
Push-Location $Cartella
try {
    & cargo build --release
    if ($LASTEXITCODE -ne 0) { throw 'La compilazione non e'' riuscita: guarda i messaggi sopra.' }
    Write-Ok 'compilato'
    if ($NonAvviare) {
        Write-Host ''
        Write-Host "Pronto. Per giocare: apri PowerShell in $Cartella e scrivi:  cargo run --release" -ForegroundColor White
        Write-Host "Si apre la schermata del titolo; la scena di prova:  cargo run --release -- --test" -ForegroundColor White
    } else {
        Write-Host ''
        Write-Host 'Avvio il gioco (schermata del titolo)...' -ForegroundColor White
        & cargo run --release
    }
} finally {
    Pop-Location
}

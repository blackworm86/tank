@echo off
rem Doppio clic: scarica l'ultima versione del gioco, la compila e la apre.
rem Con l'argomento --solo-compila aggiorna e compila senza aprire il gioco.
setlocal
title Rustline - aggiorna e gioca
cd /d "%~dp0"

where git >nul 2>nul || (echo Manca Git. Installalo con tools\installa-windows.ps1, vedi il README. & goto :errore)
where cargo >nul 2>nul || (echo Manca Rust. Installalo con tools\installa-windows.ps1, vedi il README. & goto :errore)

echo.
echo === 1/3 Scarico l'aggiornamento ===
git pull --ff-only
if errorlevel 1 (
  echo.
  echo Non riesco a scaricare l'aggiornamento: manca la rete, oppure qualche file del gioco e' stato cambiato a mano.
  echo Premi un tasto per compilare e aprire la versione che hai gia'.
  pause >nul
)

echo.
echo === 2/3 Compilo il gioco: la prima volta 10-15 minuti, poi di solito pochi minuti ===
cargo build --release
if errorlevel 1 (
  echo.
  echo La compilazione non e' riuscita. Copia le righe qui sopra e mandamele.
  goto :errore
)

if /i "%~1"=="--solo-compila" goto :eof

echo.
echo === 3/3 Apro il gioco: nel titolo premi M per il menu delle mappe ===
start "" /d "%~dp0" "target\release\rustline.exe"
goto :eof

:errore
echo.
pause
exit /b 1

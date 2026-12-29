@echo off
setlocal EnableExtensions EnableDelayedExpansion

for /f "tokens=2 delims=:" %%p in ('chcp') do set "PAGE_INITIALE=%%p"
chcp 65001 >nul

where git >nul 2>&1 || (
  echo git est introuvable dans le PATH.
  goto :erreur
)

set "DEPOT="
for /f "delims=" %%d in ('git -C "%~dp0." rev-parse --show-toplevel 2^>nul') do set "DEPOT=%%d"
if not defined DEPOT for /f "delims=" %%d in ('git rev-parse --show-toplevel 2^>nul') do set "DEPOT=%%d"
if not defined DEPOT (
  echo Dépôt git introuvable : placer ce script dans le dépôt ou le lancer depuis le dépôt.
  goto :erreur
)
cd /d "!DEPOT:/=\!" || goto :erreur

set "COMPOSANTS=security aegis entracte sablier regie tirelire griffon escale pellicule vigie grenier sentinelle taniere ui estompe-api estompe-app virage"

echo Récupération de main et des tags depuis origin...
git -c maintenance.auto=false -c gc.auto=0 fetch --quiet --tags origin main || (
  echo Échec de la récupération depuis origin.
  goto :erreur
)
for /f %%h in ('git rev-parse --short origin/main') do set "CIBLE=%%h"
for /f "delims=" %%m in ('git log -1 --format^=%%s origin/main') do set "CIBLE_SUJET=%%m"

for /f "tokens=1,2 delims=:, " %%a in ('git show origin/main:.version') do (
  if not "%%~b"=="" set "FICHIER_%%~a=%%~b"
)

set /a N=0
for %%c in (%COMPOSANTS%) do (
  set /a N+=1
  set "NOM_!N!=%%c"
  set "DERNIER_!N!="
  for /f "delims=" %%t in ('git tag -l "%%c-v*" --sort^=-v:refname') do (
    if not defined DERNIER_!N! set "DERNIER_!N!=%%t"
  )
  set "CLE=%%c"
  set "CLE=!CLE:estompe-=!"
  for %%k in (!CLE!) do set "ATTENDUE_!N!=!FICHIER_%%k!"
)

echo.
echo Cible : origin/main (!CIBLE!) !CIBLE_SUJET!
echo.
set "FICHIER_CHOIX=%TEMP%\creer-tags-%RANDOM%.txt"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0creer-tags-menu.ps1" "!FICHIER_CHOIX!"
if errorlevel 1 (
  del "!FICHIER_CHOIX!" 2>nul
  goto :annule
)
set "SELECTION="
set /p SELECTION=<"!FICHIER_CHOIX!"
del "!FICHIER_CHOIX!" 2>nul
if not defined SELECTION goto :annule

echo.
for %%i in (!SELECTION!) do call :demander_version %%i

echo.
echo Tags à créer sur origin/main (!CIBLE!) :
for %%i in (!SELECTION!) do echo   !TAG_%%i!
echo.
choice /c ON /m "Créer et pousser ces tags "
if errorlevel 2 goto :annule

set "ECHECS="
for %%i in (!SELECTION!) do call :publier %%i
echo.
if defined ECHECS (
  echo Échec pour :!ECHECS!
  goto :erreur
)
echo Tous les tags ont été poussés.
goto :fin

:demander_version
set "I=%~1"
set "NOM=!NOM_%I%!"
set "DERNIER=!DERNIER_%I%!"
set "PROPOSEE=!ATTENDUE_%I%!"
if not defined DERNIER set "DERNIER=aucun"
:saisir_version
set "VERSION="
if defined PROPOSEE (
  set /p "VERSION=Version de !NOM! (dernier tag : !DERNIER!, Entrée = !PROPOSEE!) : "
  if not defined VERSION set "VERSION=!PROPOSEE!"
) else (
  set /p "VERSION=Version de !NOM! (dernier tag : !DERNIER!) : "
)
if not defined VERSION goto :saisir_version
if /i "!VERSION:~0,1!"=="v" set "VERSION=!VERSION:~1!"
echo !VERSION!| findstr /r /x "[0-9][0-9]*\.[0-9][0-9]*\.[0-9][0-9]*" >nul || (
  echo Format attendu : X.Y.Z
  goto :saisir_version
)
set "TAG=!NOM!-v!VERSION!"
git rev-parse -q --verify "refs/tags/!TAG!" >nul && (
  echo Le tag !TAG! existe déjà.
  goto :saisir_version
)
if defined PROPOSEE if not "!VERSION!"=="!PROPOSEE!" (
  echo Attention : .version indique !PROPOSEE! pour !NOM!.
)
set "TAG_%I%=!TAG!"
goto :eof

:publier
set "TAG=!TAG_%~1!"
echo.
echo === !TAG!
git tag -a "!TAG!" -m "!TAG!" origin/main || (
  set "ECHECS=!ECHECS! !TAG!"
  goto :eof
)
git push origin "refs/tags/!TAG!" || (
  echo Le tag local !TAG! est conservé ; le supprimer avec : git tag -d !TAG!
  set "ECHECS=!ECHECS! !TAG!"
)
goto :eof

:annule
echo Aucun tag créé.
goto :fin

:erreur
echo.
pause
if defined PAGE_INITIALE chcp !PAGE_INITIALE: =! >nul
exit /b 1

:fin
echo.
pause
if defined PAGE_INITIALE chcp !PAGE_INITIALE: =! >nul
exit /b 0

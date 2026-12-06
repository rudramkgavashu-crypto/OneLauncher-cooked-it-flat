@echo off
rem Starts OneClient in portable mode: settings, logs, database and instances
rem stay in OneClient-data next to this file instead of the user profile.
rem
rem Needs oneclient_app.exe and the Microsoft.VC*.CRT DLLs in this folder, as
rem shipped in the release asset OneClient-Offline-Windows-x64.exe and
rem target/crt. Portable mode is also available anywhere with:
rem     oneclient_app.exe --portable

setlocal
cd /d "%~dp0"

if not exist "oneclient_app.exe" (
  echo oneclient_app.exe is missing from this folder.
  echo Copy the release exe here, next to this script.
  pause
  exit /b 1
)

if not exist "OneClient-data" mkdir "OneClient-data"
echo Starting OneClient (portable), data in "%cd%\OneClient-data"
start "" "oneclient_app.exe" --portable

@echo off
set "ARGS=%*"
wsl bash -c "xbps-install %ARGS%"
@echo off
set "ARGS=%*"
wsl bash -c "xbps-rindex %ARGS%"
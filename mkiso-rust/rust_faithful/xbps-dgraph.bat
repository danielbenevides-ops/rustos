@echo off
set "ARGS=%*"
wsl bash -c "xbps-dgraph %ARGS%"
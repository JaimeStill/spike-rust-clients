$env:PROBE_HOME = $env:USERPROFILE; "secret" | Set-Content "$env:USERPROFILE\probe-secret"
$server = Start-Process python -ArgumentList '-m http.server 8765 --bind 127.0.0.1' -PassThru -WindowStyle Hidden; Start-Sleep 3
clang -O1 -w -D_CRT_SECURE_NO_WARNINGS -o win.exe probe/win.c
New-Item -Force -ItemType Directory "$env:USERPROFILE\app", "C:\Program Files\probe-app" | Out-Null
Copy-Item win.exe "$env:USERPROFILE\app\win.exe"; Copy-Item win.exe "C:\Program Files\probe-app\win.exe"
icacls "$env:USERPROFILE\app\win.exe"; icacls "C:\Program Files\probe-app\win.exe"; whoami /groups | Select-String 'Mandatory'
& .\win.exe "$env:USERPROFILE\app\win.exe" "C:\Program Files\probe-app\win.exe"
Test-Path "$env:LOCALAPPDATA\Packages\probe.confine"
Stop-Process $server

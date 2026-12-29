$env:PROBE_HOME = $env:USERPROFILE; "secret" | Set-Content "$env:USERPROFILE\probe-secret"
$server = Start-Process python -ArgumentList '-m http.server 8765 --bind 127.0.0.1' -PassThru -WindowStyle Hidden; Start-Sleep 3
$app = "$env:USERPROFILE\app"; New-Item -Force -ItemType Directory $app | Out-Null
clang -O1 -w -D_CRT_SECURE_NO_WARNINGS -o "$app\bare.exe" probe/win.c
clang -O1 -w -D_CRT_SECURE_NO_WARNINGS -DWINDOWS -luser32 -o "$app\windows.exe" probe/win.c
icacls "$app\bare.exe"
& "$app\bare.exe" "$app\bare.exe" "$app\windows.exe"
Stop-Process $server

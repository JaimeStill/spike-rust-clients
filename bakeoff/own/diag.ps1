# Temporary: finds out why the drawing tests die on Windows.
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force diag | Out-Null
function Build($name) {
  $out = cargo test --release --locked -p own-draw --test rendering --no-run 2>&1 | Out-String
  $exe = [regex]::Match($out, '\((target.*?\.exe)\)').Groups[1].Value
  if (-not $exe) { Write-Output $out }
  Copy-Item $exe "diag/$name.exe"
}
function Loop($label, $count, $exe, $arguments) {
  $codes = @()
  for ($i = 0; $i -lt $count; $i++) {
    & $exe @arguments *> diag/last.txt
    $codes += ('0x{0:x8}' -f $LASTEXITCODE)
  }
  $sum = ($codes | Group-Object | ForEach-Object { "$($_.Count) x $($_.Name)" }) -join ', '
  Write-Output "RESULT $label : $sum"
  Get-Content diag/last.txt -Tail 3
}
$wer = 'HKCU:\Software\Microsoft\Windows\Windows Error Reporting'
New-Item -Force $wer | Out-Null
Set-ItemProperty $wer Disabled 1; Set-ItemProperty $wer DontShowUI 1
Set-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\Windows Error Reporting' Disabled 1
$env:WGPU_BACKEND = $null
function App($label, $folder, $shot) {
  $env:LOOK_SCREEN = 'live'; $env:SAMPLE_MEASURE = '1'
  $app = Start-Process -PassThru "$folder/app.exe" -RedirectStandardOutput diag/app.txt -RedirectStandardError diag/err.txt
  $null = $app.Handle
  Start-Sleep 20
  if ($app.HasExited) { Write-Output ('RESULT app, {0}: exited 0x{1:x8}' -f $label, $app.ExitCode) }
  else {
    Write-Output "RESULT app, ${label}: running after 20 s"
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $b = [System.Windows.Forms.SystemInformation]::VirtualScreen
    $image = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    [System.Drawing.Graphics]::FromImage($image).CopyFromScreen(0, 0, 0, 0, $image.Size)
    $image.Save("$PWD/diag/$shot.png")
    Stop-Process -Id $app.Id
  }
  Get-Content diag/app.txt, diag/err.txt
}
function Touch { foreach ($f in 'Cargo.toml','crates/draw/Cargo.toml','crates/draw/src/backend.rs','crates/draw/src/gpu.rs') { (Get-Item $f).LastWriteTime = Get-Date } }
function BuildApp($folder) { cargo build --release --locked 2>&1 | Select-Object -Last 1; New-Item -ItemType Directory -Force $folder | Out-Null; Copy-Item target/release/bakeoff-own.exe "$folder/app.exe" }
Build after; BuildApp diag/after
Loop 'fixed, default threads' 5 'diag/after.exe' @('--no-capture')
App 'fixed' 'diag/after' 'fixed'
git checkout -q 579f24d -- crates/draw/src/gpu.rs; Touch
Build before; BuildApp diag/before
Loop 'before, one test alone' 3 'diag/before.exe' @('--test-threads=1', 'a_fill')
App 'before' 'diag/before' 'before'
$cdb = 'C:\Program Files (x86)\Windows Kits\10\Debuggers\x64\cdb.exe'
if (Test-Path $cdb) {
  for ($i = 0; $i -lt 2; $i++) {
    & $cdb -hd -c 'g; .lastevent; kn 24; q' diag/before.exe > diag/cdb.txt 2>&1
    if (Select-String -Quiet 'Access violation' diag/cdb.txt) { Get-Content diag/cdb.txt -Tail 45; break }
  }
} else { Write-Output 'no cdb' }
# The newest WARP, beside the program.
$index = Invoke-RestMethod https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.warp/index.json
$version = $index.versions | Where-Object { $_ -notmatch '-' } | Select-Object -Last 1
Invoke-WebRequest "https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.warp/$version/microsoft.direct3d.warp.$version.nupkg" -OutFile diag/warp.zip
Expand-Archive diag/warp.zip diag/warp
New-Item -ItemType Directory diag/new | Out-Null
Copy-Item diag/warp/build/native/bin/x64/d3d10warp.dll diag/new/
(Get-Item diag/new/d3d10warp.dll).VersionInfo.ProductVersion
Copy-Item diag/before.exe diag/new/; Copy-Item diag/before/app.exe diag/new/; Copy-Item diag/after.exe diag/new/
Write-Output "newest WARP: $version"
Loop 'before, newest WARP' 10 'diag/new/before.exe' @()
Loop 'fixed, newest WARP' 3 'diag/new/after.exe' @('--no-capture')
App 'before, newest WARP' 'diag/new' 'newest'
# The processor backend, on the system's WARP. Its italics fail, as 0x00000065: a crash would differ.
git checkout -q 1c7c092 -- Cargo.toml Cargo.lock crates/draw/Cargo.toml crates/draw/src/backend.rs; Touch
Build processor; BuildApp diag/processor
Loop 'processor backend' 5 'diag/processor.exe' @()
App 'processor backend' 'diag/processor' 'processor'
exit 0

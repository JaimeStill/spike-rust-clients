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
git checkout -q 579f24d -- crates/draw/src/lib.rs; Build before
git checkout -q HEAD -- crates/draw/src/lib.rs; (Get-Item crates/draw/src/lib.rs).LastWriteTime = Get-Date; Build after
cargo build --release --locked -p own-draw --example diag 2>&1 | Select-Object -Last 2
$diag = (Get-ChildItem -Recurse target -Filter 'diag*.exe' | Select-Object -First 1).FullName
Copy-Item $diag diag/diag.exe
Write-Output "cores: $env:NUMBER_OF_PROCESSORS"
(Get-Item C:\Windows\System32\d3d10warp.dll).VersionInfo.ProductVersion
& diag/diag.exe 1 1
Loop 'before, default threads' 20 'diag/before.exe' @()
Loop 'before, 2 threads' 20 'diag/before.exe' @('--test-threads=2')
Loop 'before, 1 thread' 20 'diag/before.exe' @('--test-threads=1')
Loop 'after (turns), default threads' 40 'diag/after.exe' @()
Loop 'diag, 1 device, 600 frames' 5 'diag/diag.exe' @('1', '600')
Loop 'diag, 6 devices, 20 frames' 10 'diag/diag.exe' @('6', '20')
$cdb = 'C:\Program Files (x86)\Windows Kits\10\Debuggers\x64\cdb.exe'
if (Test-Path $cdb) {
  for ($i = 0; $i -lt 6; $i++) {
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
Copy-Item diag/before.exe, diag/diag.exe diag/new/
Write-Output "newest WARP: $version"
& diag/new/diag.exe 1 1 | Select-String chosen
Loop 'before, newest WARP' 20 'diag/new/before.exe' @()
# The program itself, as a person would see it.
cargo build --release --locked 2>&1 | Select-Object -Last 1
$env:LOOK_SCREEN = 'live'; $env:SAMPLE_MEASURE = '1'
for ($i = 0; $i -lt 4; $i++) {
  $app = Start-Process -PassThru target/release/bakeoff-own.exe -RedirectStandardOutput "diag/app$i.txt" -RedirectStandardError "diag/err$i.txt"
  Start-Sleep 25
  $app.Refresh()
  if ($app.HasExited) { Write-Output ('RESULT app {0}: exited 0x{1:x8}' -f $i, $app.ExitCode) }
  else {
    Write-Output "RESULT app ${i}: running after 25 s"
    if ($i -eq 0) {
      Add-Type -AssemblyName System.Windows.Forms, System.Drawing
      $b = [System.Windows.Forms.SystemInformation]::VirtualScreen
      $image = New-Object System.Drawing.Bitmap $b.Width, $b.Height
      [System.Drawing.Graphics]::FromImage($image).CopyFromScreen(0, 0, 0, 0, $image.Size)
      $image.Save("$PWD/diag/app.png")
    }
    Stop-Process -Id $app.Id
  }
  Get-Content "diag/app$i.txt", "diag/err$i.txt"
}
# The processor backend. Its italics are known to fail, as 0x00000065: only a crash counts here.
git checkout -q 1c7c092 -- Cargo.toml Cargo.lock crates/draw/Cargo.toml crates/draw/src/backend.rs
git checkout -q 579f24d -- crates/draw/src/lib.rs
Remove-Item -Recurse crates/draw/examples
foreach ($f in 'Cargo.toml','crates/draw/Cargo.toml','crates/draw/src/backend.rs','crates/draw/src/lib.rs') { (Get-Item $f).LastWriteTime = Get-Date }
Build processor
Loop 'processor backend, default threads' 20 'diag/processor.exe' @()
exit 0

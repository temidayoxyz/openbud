$ErrorActionPreference = "Stop"
$version = (Get-Content web/package.json -Raw | ConvertFrom-Json).version
New-Item -ItemType Directory -Path verified | Out-Null
$prefix = Join-Path (Resolve-Path verified).Path "OpenBud_${version}_x64"
$msi = "$prefix.msi"
$exe = "$prefix-setup.exe"
Copy-Item "$env:BUNDLE/msi/*.msi" $msi
Copy-Item "$env:BUNDLE/nsis/*.exe" $exe
$dest = Join-Path $env:RUNNER_TEMP "openbud-msi"
$msi = (Get-Item -LiteralPath $msi).FullName
$process = Start-Process msiexec.exe -ArgumentList "/a `"$msi`" /qn TARGETDIR=`"$dest`"" -Wait -PassThru
if ($process.ExitCode -ne 0) { throw "MSI extraction failed with $($process.ExitCode)" }
$nsis = Join-Path $env:RUNNER_TEMP "openbud-nsis"
7z x -y "-o$nsis" $exe
if ($LASTEXITCODE -ne 0) { throw "NSIS extraction failed" }
foreach ($folder in @($dest, $nsis)) {
  $app = @(Get-ChildItem $folder -Recurse -Filter 'openbud-desktop.exe')
  if ($app.Count -ne 1) { throw "Expected one desktop executable in $folder" }
  $bytes = [IO.File]::ReadAllBytes($app[0].FullName)
  $pe = [BitConverter]::ToInt32($bytes, 60)
  if ([BitConverter]::ToUInt32($bytes, $pe) -ne 0x4550 -or [BitConverter]::ToUInt16($bytes, $pe + 4) -ne 0x8664) {
    throw "Invalid x64 executable in $folder"
  }
}

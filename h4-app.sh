#!/usr/bin/env bash
set -euo pipefail
root=$PWD; tmp="$(cygpath -u "$RUNNER_TEMP")/h4"; mkdir -p "$tmp/bin"
cat > "$tmp/bin/gh.cmd" <<'CMD'
@powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0gh.ps1" %*
CMD
cat > "$tmp/bin/gh.ps1" <<'PS'
$release=$args[2]; $asset=$args[6]; $dir=$args[8]
& "$env:SystemRoot\System32\curl.exe" -fsSL --retry 3 -o (Join-Path $dir $asset) "https://github.com/ardia-browser/ardia/releases/download/$release/$asset"
exit $LASTEXITCODE
PS
export CARGO_PROFILE_CI_PACKAGE_OPT_LEVEL=2 CARGO_PROFILE_CI_PACKAGE_STRIP=none
(cargo build --locked --profile ci-package -p app-host > "$tmp/build.log" 2>&1) & build=$!
W="$(cygpath -w "$tmp")"
PATH="$tmp/bin:$PATH" pwsh -NoProfile -Command "\$env:PATH='$W\\bin;'+\$env:PATH; Remove-Item Alias:gh -ErrorAction SilentlyContinue; scripts/build/windows/fetch-engine.ps1 -Cpu x64 -Out '$W\\engine'" 2>&1 | tail -5
wait $build || { tail -40 "$tmp/build.log"; exit 1; }
pwsh -NoProfile -Command "scripts/build/windows/assemble.ps1 -Engine '$W\\engine' -AppDll target/ci-package/ardia_app_host.dll -Out '$W\\app' -TestBuild -NoUboSeed -Version 0.2.54 -Build 1" 2>&1 | tail -8
cat > "$tmp/launch.ps1" <<'PS'
param($App,$Out,$Count,$Cold)
if($Cold){ . (Join-Path $PSScriptRoot 'h4-cold.ps1') }
$exe=Join-Path $App 'chrome.exe'
Write-Output "exe $exe"
if(-not (Test-Path -LiteralPath $exe)){ Get-ChildItem -LiteralPath $App -Filter *.exe | Select-Object -ExpandProperty Name; exit 3 }
$measured=0
$env:ARDIA_DATA_DIR="$Out\data"; $env:H4_OUT="$Out\marks.txt"
Get-Item (Join-Path $App 'ArdiaApp.dll') | ForEach-Object { Write-Output "ArdiaApp.dll $($_.Length)" }
$variants=[ordered]@{ 'old'='shaders image libs'; 'shaders'='image libs'; 'libs'='shaders image'; 'image'='shaders libs'; 'all'='none' }
for($i=1;$i -le $Count;$i++){
  foreach($name in $variants.Keys){
  $env:H4_OFF=$variants[$name]
  if($Cold){ [Cold]::Purge() | Out-Null; Start-Sleep -Milliseconds 500 }
  $p=Start-Process $exe -ArgumentList '--no-onboarding' -PassThru -RedirectStandardError "$Out\err.log" -RedirectStandardOutput "$Out\out.log"
  $end=(Get-Date).AddSeconds(40)
  while((Get-Date) -lt $end -and -not $p.HasExited){
    if((Test-Path $env:H4_OUT) -and (Select-String -Path $env:H4_OUT -Pattern '^END' -Quiet)){break}; Start-Sleep -Milliseconds 200 }
  Start-Sleep 2
  & taskkill /T /F /PID $p.Id 2>&1 | Out-Null
  Start-Sleep 1
  Write-Output "MODE $(if($Cold){'cold'}else{'warm'})_$name"
  if(Test-Path $env:H4_OUT){ Get-Content $env:H4_OUT; Remove-Item $env:H4_OUT; $measured++ } else { Write-Output "no marks" }
  }
}
Write-Output "measured $measured"
if($measured -eq 0){ exit 4 }
PS
cp h4-cold.ps1 "$tmp/"
pwsh -NoProfile -File "$tmp/launch.ps1" -App "$W\\app" -Out "$W" -Count 6
pwsh -NoProfile -File "$tmp/launch.ps1" -App "$W\\app" -Out "$W" -Count "${1:-12}" -Cold 1

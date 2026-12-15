# Clúster PostgreSQL local del proyecto (puerto 5433). Uso: dev.ps1 start | stop
param([ValidateSet('start', 'stop')][string]$Action = 'start')
$ErrorActionPreference = 'Stop'
$bin = 'C:\Program Files\PostgreSQL\17\bin'
$root = (Resolve-Path "$PSScriptRoot\..\..").Path
$data = "$PSScriptRoot\data"

if ($Action -eq 'stop') { & "$bin\pg_ctl.exe" -D $data stop; exit $LASTEXITCODE }

if (-not (Test-Path "$root\.env")) {
    $pw = [guid]::NewGuid().ToString('N')
    [IO.File]::WriteAllText("$root\.env", "POSTGRES_PASSWORD=$pw`nDATABASE_URL=postgres://furniture:$pw@127.0.0.1:5433/furniture`nAPI_PORT=3000`n")
}
$env:PGPASSWORD = ((Get-Content "$root\.env") -match '^POSTGRES_PASSWORD=')[0].Split('=', 2)[1]

if (-not (Test-Path "$data\PG_VERSION")) {
    $pwfile = New-TemporaryFile
    [IO.File]::WriteAllText($pwfile, $env:PGPASSWORD)
    & "$bin\initdb.exe" -D $data -U furniture --pwfile=$pwfile --auth=scram-sha-256 -E UTF8 --locale=C
    Remove-Item $pwfile
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

$start = Start-Process "$bin\pg_ctl.exe" -ArgumentList "-D `"$data`" -l `"$PSScriptRoot\postgres.log`" -o `"-p 5433 -c listen_addresses=127.0.0.1`" -w start" -WindowStyle Hidden -PassThru
$null = $start.Handle
$start.WaitForExit()
if ($start.ExitCode -ne 0) { throw "PostgreSQL no arranco: revisa infra\\postgres\\postgres.log" }

$exists = & "$bin\psql.exe" -h 127.0.0.1 -p 5433 -U furniture -d postgres -tAc "SELECT 1 FROM pg_database WHERE datname='furniture'"
if (-not $exists) { & "$bin\createdb.exe" -h 127.0.0.1 -p 5433 -U furniture furniture }
Write-Host 'PostgreSQL listo en 127.0.0.1:5433'

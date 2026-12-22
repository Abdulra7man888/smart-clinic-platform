param(
    [string]$ContainerName = "smartclinic-postgres",
    [string]$DbName = "smart_clinic",
    [string]$OwnerUser = "app_owner"
)

$ErrorActionPreference = "Stop"

$seedPath = (Resolve-Path (Join-Path $PSScriptRoot "..\seeds\dev_seed.sql")).Path
if (-not (Test-Path $seedPath)) {
    throw "Seed file not found: $seedPath"
}

Write-Host "Applying idempotent dev/demo seed to $ContainerName ($DbName) with preserved UTF-8 encoding..."
# Copy raw UTF-8 SQL into the container instead of piping through PowerShell 5.1 stdin
# so Arabic strings never get mangled by Windows ANSI console code pages.
docker cp $seedPath "${ContainerName}:/tmp/dev_seed.sql"
if ($LASTEXITCODE -ne 0) {
    throw "Failed to copy dev_seed.sql into container $ContainerName."
}

docker exec $ContainerName psql -v ON_ERROR_STOP=1 -U $OwnerUser -d $DbName -f /tmp/dev_seed.sql
if ($LASTEXITCODE -ne 0) {
    throw "Dev seed execution failed."
}

docker exec $ContainerName rm -f /tmp/dev_seed.sql | Out-Null
Write-Host "Dev/demo seed applied cleanly (password for all demo accounts: ClinicDemo!2026)." -ForegroundColor Green

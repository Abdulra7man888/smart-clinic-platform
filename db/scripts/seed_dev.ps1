param(
    [string]$ContainerName = "smartclinic-postgres",
    [string]$DbName = "smart_clinic",
    [string]$OwnerUser = "app_owner"
)

$ErrorActionPreference = "Stop"

$seedPath = Join-Path $PSScriptRoot "..\seeds\dev_seed.sql"
if (-not (Test-Path $seedPath)) {
    throw "Seed file not found: $seedPath"
}

Write-Host "Applying idempotent dev/demo seed to $ContainerName ($DbName)..."
Get-Content -Raw $seedPath | docker exec -i $ContainerName psql -v ON_ERROR_STOP=1 -U $OwnerUser -d $DbName
if ($LASTEXITCODE -ne 0) {
    throw "Dev seed execution failed."
}

Write-Host "Dev/demo seed applied cleanly (password for all demo accounts: ClinicDemo!2026)." -ForegroundColor Green

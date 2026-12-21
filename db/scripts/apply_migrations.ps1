param(
    [string]$ContainerName = "smartclinic-postgres",
    [string]$DbName = "smart_clinic",
    [string]$OwnerUser = "app_owner",
    [string]$ApiUser = "clinic_api_user",
    [string]$ApiPassword = "dev_api_password",
    [string]$WorkerUser = "clinic_worker_user",
    [string]$WorkerPassword = "dev_worker_password"
)

$ErrorActionPreference = "Stop"

Write-Host "Applying SQL migrations 0001..0012 to $ContainerName ($DbName)..."
$migrations = Get-ChildItem -Path "$PSScriptRoot\..\migrations\*.sql" | Sort-Object Name

foreach ($mig in $migrations) {
    Write-Host "  -> $($mig.Name)"
    docker exec -i $ContainerName psql -v ON_ERROR_STOP=1 -U $OwnerUser -d $DbName -f "/migrations/$($mig.Name)" | Out-Null
    if ($LASTEXITCODE -ne 0) {
        throw "Migration failed: $($mig.Name)"
    }
}

Write-Host "Provisioning local NOBYPASSRLS login users ($ApiUser -> app_runtime, $WorkerUser -> app_worker)..."
$roleSql = @"
DO `$`$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = '$ApiUser') THEN
        CREATE ROLE $ApiUser LOGIN PASSWORD '$ApiPassword' NOBYPASSRLS NOSUPERUSER NOCREATEDB NOCREATEROLE;
    END IF;
    GRANT app_runtime TO $ApiUser;

    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = '$WorkerUser') THEN
        CREATE ROLE $WorkerUser LOGIN PASSWORD '$WorkerPassword' NOBYPASSRLS NOSUPERUSER NOCREATEDB NOCREATEROLE;
    END IF;
    GRANT app_worker TO $WorkerUser;
END;
`$`$;
"@

$roleSql | docker exec -i $ContainerName psql -v ON_ERROR_STOP=1 -U $OwnerUser -d $DbName | Out-Null
if ($LASTEXITCODE -ne 0) {
    throw "Failed to provision local login roles"
}

Write-Host "All $($migrations.Count) migrations and login roles applied cleanly." -ForegroundColor Green

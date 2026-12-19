<#
.SYNOPSIS
  NBS PostgreSQL migration and idempotent seed runner (Windows PowerShell).
.DESCRIPTION
  Tracks applied SQL migrations in schema_migrations with SHA-256 checksums,
  runs each migration atomically inside a transaction, and executes idempotent
  seed SQL files. Never echoes DATABASE_URL or passwords.
.EXAMPLE
  $env:DATABASE_URL = "postgres://nbs_dev:***@127.0.0.1:5432/nbs_dev"
  .\scripts\db-migrate.ps1 -Mode all
#>
[CmdletBinding()]
param(
  [ValidateSet('all', 'migrate-only', 'seed-only', 'status')]
  [string]$Mode = 'all',
  [string]$MigrationsDir = '',
  [string]$SeedDir = '',
  [string]$DockerContainer = ''
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$RepoRoot = Split-Path -Parent $PSScriptRoot
if ([string]::IsNullOrWhiteSpace($MigrationsDir)) {
  $MigrationsDir = Join-Path $RepoRoot 'database\migrations'
}
if ([string]::IsNullOrWhiteSpace($SeedDir)) {
  $SeedDir = Join-Path $RepoRoot 'database\seed'
}

function Get-Sha256Hex {
  param([Parameter(Mandatory = $true)][string]$FilePath)
  return (Get-FileHash -Path $FilePath -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Escape-SqlLiteral {
  param([Parameter(Mandatory = $true)][string]$Value)
  return $Value.Replace("'", "''")
}

function Invoke-Psql {
  param(
    [Parameter(Mandatory = $true)][string]$SqlInput,
    [string[]]$ExtraArgs = @()
  )

  $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
  $prevEncoding = [Console]::OutputEncoding
  [Console]::OutputEncoding = $utf8NoBom

  try {
    if (-not [string]::IsNullOrWhiteSpace($DockerContainer)) {
      if ([string]::IsNullOrWhiteSpace($env:PGUSER) -or [string]::IsNullOrWhiteSpace($env:PGDATABASE)) {
        throw 'PGUSER and PGDATABASE environment variables are required when -DockerContainer is set.'
      }
      $dockerArgs = @('exec', '-i')
      if (-not [string]::IsNullOrWhiteSpace($env:PGPASSWORD)) {
        $dockerArgs += @('-e', 'PGPASSWORD')
      }
      $dockerArgs += @($DockerContainer, 'psql', '--no-psqlrc', '-v', 'ON_ERROR_STOP=1', '-U', $env:PGUSER, '-d', $env:PGDATABASE)
      $dockerArgs += $ExtraArgs
      $output = $SqlInput | & docker @dockerArgs
    }
    elseif (-not [string]::IsNullOrWhiteSpace($env:DATABASE_URL)) {
      $psqlArgs = @($env:DATABASE_URL, '--no-psqlrc', '-v', 'ON_ERROR_STOP=1') + $ExtraArgs
      $output = $SqlInput | & psql @psqlArgs
    }
    else {
      $psqlArgs = @('--no-psqlrc', '-v', 'ON_ERROR_STOP=1') + $ExtraArgs
      $output = $SqlInput | & psql @psqlArgs
    }

    if ($LASTEXITCODE -ne 0) {
      throw "psql exited with code $LASTEXITCODE"
    }
    return $output
  }
  finally {
    [Console]::OutputEncoding = $prevEncoding
  }
}

function Initialize-SchemaMigrations {
  $ddl = @'
CREATE TABLE IF NOT EXISTS schema_migrations (
  version VARCHAR(32) PRIMARY KEY,
  name VARCHAR(255) NOT NULL,
  checksum CHAR(64) NOT NULL,
  applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
COMMENT ON TABLE schema_migrations IS 'SQL migration tracking table (version, name, SHA-256 checksum, applied_at)';
'@
  Invoke-Psql -SqlInput $ddl -ExtraArgs @('-q') | Out-Null
}

function Show-Status {
  Initialize-SchemaMigrations
  $sql = 'SELECT version, name, checksum, applied_at FROM schema_migrations ORDER BY version ASC;'
  Invoke-Psql -SqlInput $sql | ForEach-Object { Write-Output $_ }
}

function Invoke-Migrations {
  if (-not (Test-Path -Path $MigrationsDir -PathType Container)) {
    throw "Migrations directory not found: $MigrationsDir"
  }

  Initialize-SchemaMigrations

  $files = Get-ChildItem -Path $MigrationsDir -Filter '*.sql' -File |
    Where-Object { $_.Name -match '^[0-9]+_.+\.sql$' } |
    Sort-Object -Property Name

  if ($files.Count -eq 0) {
    Write-Output "[migrate] No migration files found in $MigrationsDir"
    return
  }

  $applied = 0
  $skipped = 0

  foreach ($file in $files) {
    $name = $file.Name
    $version = ($name -split '_', 2)[0]
    $checksum = Get-Sha256Hex -FilePath $file.FullName
    $escVersion = Escape-SqlLiteral -Value $version
    $escName = Escape-SqlLiteral -Value $name

    $existing = (Invoke-Psql -SqlInput "SELECT checksum FROM schema_migrations WHERE version = '$escVersion';" -ExtraArgs @('-At')) -join ''
    $existing = $existing.Trim()

    if (-not [string]::IsNullOrEmpty($existing)) {
      if ($existing -ne $checksum) {
        throw "Checksum mismatch for migration $version ($name). recorded=$existing current=$checksum. Refusing to continue."
      }
      Write-Output "[migrate] skip  $name (already applied)"
      $skipped++
      continue
    }

    Write-Output "[migrate] apply $name ..."
    $content = [System.IO.File]::ReadAllText($file.FullName, [System.Text.Encoding]::UTF8)
    $txSql = "BEGIN;`n$content`nINSERT INTO schema_migrations (version, name, checksum) VALUES ('$escVersion', '$escName', '$checksum');`nCOMMIT;`n"
    Invoke-Psql -SqlInput $txSql -ExtraArgs @('-q') | Out-Null
    Write-Output "[migrate] done  $name"
    $applied++
  }

  Write-Output "[migrate] summary: applied=$applied, skipped=$skipped"
}

function Invoke-Seeds {
  if (-not (Test-Path -Path $SeedDir -PathType Container)) {
    throw "Seed directory not found: $SeedDir"
  }

  $files = Get-ChildItem -Path $SeedDir -Filter '*.sql' -File |
    Where-Object { $_.Name -match '^[0-9]+_.+\.sql$' } |
    Sort-Object -Property Name

  if ($files.Count -eq 0) {
    Write-Output "[seed] No seed files found in $SeedDir"
    return
  }

  $count = 0
  foreach ($file in $files) {
    $name = $file.Name
    Write-Output "[seed] apply $name ..."
    $content = [System.IO.File]::ReadAllText($file.FullName, [System.Text.Encoding]::UTF8)
    $txSql = "BEGIN;`n$content`nCOMMIT;`n"
    Invoke-Psql -SqlInput $txSql -ExtraArgs @('-q') | Out-Null
    Write-Output "[seed] done  $name"
    $count++
  }

  Write-Output "[seed] summary: executed=$count"
}

switch ($Mode) {
  'all' {
    Invoke-Migrations
    Invoke-Seeds
  }
  'migrate-only' {
    Invoke-Migrations
  }
  'seed-only' {
    Invoke-Seeds
  }
  'status' {
    Show-Status
  }
}

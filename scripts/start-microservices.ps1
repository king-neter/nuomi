# 启动 微服务集群（api-gateway + 4 个领域服务）
# 用法：powershell -ExecutionPolicy Bypass -File scripts/start-microservices.ps1

$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $repoRoot

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $env:RUSTUP_HOME = [Environment]::GetEnvironmentVariable('RUSTUP_HOME', 'User')
    $env:CARGO_HOME = [Environment]::GetEnvironmentVariable('CARGO_HOME', 'User')
    $env:Path = [Environment]::GetEnvironmentVariable('Path', 'User') + ';' + [Environment]::GetEnvironmentVariable('Path', 'Machine')
}

$bins = @(
    @{ Name = 'identity-service'; Port = 8081 },
    @{ Name = 'dict-service';     Port = 8082 },
    @{ Name = 'workflow-service'; Port = 8083 },
    @{ Name = 'business-service'; Port = 8084 },
    @{ Name = 'api-gateway';      Port = 8080 }
)

Write-Host '正在编译 api-gateway 与 4 个领域微服务...' -ForegroundColor Cyan
cargo build --manifest-path backend/Cargo.toml `
    --bin identity-service `
    --bin dict-service `
    --bin workflow-service `
    --bin business-service `
    --bin api-gateway
if ($LASTEXITCODE -ne 0) {
    throw '微服务编译失败'
}

$pidDir = Join-Path $repoRoot 'logs'
New-Item -ItemType Directory -Force -Path $pidDir | Out-Null
$pidFile = Join-Path $pidDir 'microservices.pids'
$started = @()

foreach ($svc in $bins) {
    $exe = Join-Path $repoRoot "backend\target\debug\$($svc.Name).exe"
    if (-not (Test-Path $exe)) {
        throw "未找到可执行文件: $exe"
    }
    $proc = Start-Process -FilePath $exe -WorkingDirectory $repoRoot -PassThru -WindowStyle Hidden
    $started += "$($svc.Name)=$($proc.Id)"
    Write-Host "已启动 $($svc.Name) (PID=$($proc.Id), Port=$($svc.Port))" -ForegroundColor Green
}

$started | Set-Content -Path $pidFile -Encoding UTF8
Write-Host "全部 5 个微服务已启动，PID 已写入 $pidFile" -ForegroundColor Cyan
Write-Host '停止命令: powershell -ExecutionPolicy Bypass -File scripts/stop-microservices.ps1' -ForegroundColor DarkGray

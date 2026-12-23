# 停止由 scripts/start-microservices.ps1 启动的全部 微服务进程

$repoRoot = Split-Path -Parent $PSScriptRoot
$pidFile = Join-Path $repoRoot 'logs\microservices.pids'

if (Test-Path $pidFile) {
    Get-Content $pidFile | ForEach-Object {
        if ($_ -match '^([^=]+)=(\d+)$') {
            $name = $Matches[1]
            $procId = [int]$Matches[2]
            $proc = Get-Process -Id $procId -ErrorAction SilentlyContinue
            if ($proc) {
                Stop-Process -Id $procId -Force
                Write-Host "已停止 $name (PID=$procId)" -ForegroundColor Yellow
            } else {
                Write-Host "$name (PID=$procId) 未运行" -ForegroundColor DarkGray
            }
        }
    }
    Remove-Item $pidFile -Force -ErrorAction SilentlyContinue
} else {
    foreach ($name in @('api-gateway', 'identity-service', 'dict-service', 'workflow-service', 'business-service')) {
        Get-Process -Name $name -ErrorAction SilentlyContinue | ForEach-Object {
            Stop-Process -Id $_.Id -Force
            Write-Host "已停止 $name (PID=$($_.Id))" -ForegroundColor Yellow
        }
    }
}

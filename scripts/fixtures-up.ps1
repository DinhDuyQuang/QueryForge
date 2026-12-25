$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$FixturesDir = Join-Path $RootDir "tests\fixtures"
$SshDir = Join-Path $FixturesDir "ssh"
$KeyPath = Join-Path $SshDir "id_ed25519"
$AuthKeysPath = Join-Path $SshDir "authorized_keys"
$ComposeFile = Join-Path $FixturesDir "docker-compose.yml"

New-Item -ItemType Directory -Force -Path $SshDir | Out-Null

if (-not (Test-Path $KeyPath)) {
    Write-Host "Generating test SSH ed25519 keypair..."
    cmd /c "ssh-keygen -t ed25519 -N `"`" -f `"$KeyPath`" -C qf-test@local" | Out-Null
    Copy-Item "$KeyPath.pub" $AuthKeysPath -Force
}

Write-Host "Starting Docker test fixtures..."
docker compose -f $ComposeFile up -d --build
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$Services = @("qf-mysql80", "qf-mysql84", "qf-mariadb11", "qf-sshd")
foreach ($svc in $Services) {
    Write-Host "Waiting for $svc to become healthy..."
    $healthy = $false
    for ($i = 0; $i -lt 40; $i++) {
        $status = docker inspect --format "{{.State.Health.Status}}" $svc 2>$null
        if ($status -eq "healthy") {
            $healthy = $true
            break
        }
        Start-Sleep -Seconds 3
    }
    if (-not $healthy) {
        Write-Error "Service $svc did not become healthy in time."
        exit 1
    }
    Write-Host "  $svc is healthy."
}

$SeedFiles = @(
    (Join-Path $FixturesDir "seed\01_qf_test.sql"),
    (Join-Path $FixturesDir "seed\02_users.sql")
)

$DbTargets = @(
    @{ Container = "qf-mysql80"; Client = "mysql" },
    @{ Container = "qf-mysql84"; Client = "mysql" },
    @{ Container = "qf-mariadb11"; Client = "mariadb" }
)

foreach ($target in $DbTargets) {
    foreach ($seed in $SeedFiles) {
        Write-Host "Applying $(Split-Path -Leaf $seed) to $($target.Container)..."
        Get-Content -Raw -Encoding UTF8 $seed | docker exec -i $target.Container $target.Client -uroot -pqf_root_pass --default-character-set=utf8mb4
        if ($LASTEXITCODE -ne 0) {
            Write-Error "Failed applying $seed to $($target.Container)"
            exit 1
        }
    }
}

Write-Host "All QueryForge Docker fixtures are up and seeded."

[CmdletBinding(PositionalBinding = $false)]
param(
    [switch] $IsolatedCargoHome,
    [switch] $ProjectTargetDir,
    [string] $SharedCargoHome,
    [string] $BuildTargetDir,
    [Parameter(Position = 0, ValueFromRemainingArguments = $true)]
    [string[]] $CargoArgs
)

$ErrorActionPreference = "Stop"

if ((Split-Path -Leaf $PSScriptRoot) -eq "tools") {
    $RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
}
else {
    $RepoRoot = (Get-Location).Path
}

$LockPath = Join-Path $RepoRoot ".cargo-command.lock"

if ($IsolatedCargoHome) {
    $CargoHome = Join-Path $RepoRoot ".cargo-home"
}
elseif ($SharedCargoHome) {
    $CargoHome = $SharedCargoHome
}
elseif ($env:CARGO_HOME) {
    $CargoHome = $env:CARGO_HOME
}
else {
    $CargoHome = Join-Path $env:USERPROFILE ".cargo"
}

if ($BuildTargetDir) {
    $TargetDir = $BuildTargetDir
}
elseif ($env:CARGO_TARGET_DIR) {
    $TargetDir = $env:CARGO_TARGET_DIR
}
elseif ($ProjectTargetDir) {
    $TargetDir = Join-Path $RepoRoot ".cargo-target"
}
else {
    $TargetDir = "F:\.cargo-target\shared"
}

New-Item -ItemType Directory -Force -Path $CargoHome | Out-Null
New-Item -ItemType Directory -Force -Path $TargetDir | Out-Null

$OldCargoHome = $env:CARGO_HOME
$OldTargetDir = $env:CARGO_TARGET_DIR
$OldRegistryProtocol = $env:CARGO_REGISTRIES_CRATES_IO_PROTOCOL
$OldSparse = $env:CARGO_UNSTABLE_SPARSE_REGISTRY

$LockStream = $null
while ($null -eq $LockStream) {
    try {
        $LockStream = [System.IO.File]::Open(
            $LockPath,
            [System.IO.FileMode]::OpenOrCreate,
            [System.IO.FileAccess]::ReadWrite,
            [System.IO.FileShare]::None
        )
    }
    catch [System.IO.IOException] {
        Write-Host "Waiting for repository Cargo lock: $LockPath"
        Start-Sleep -Seconds 2
    }
}

try {
    $env:CARGO_HOME = $CargoHome
    $env:CARGO_TARGET_DIR = $TargetDir
    $env:CARGO_REGISTRIES_CRATES_IO_PROTOCOL = "sparse"
    $env:CARGO_UNSTABLE_SPARSE_REGISTRY = "true"

    & cargo @CargoArgs
    exit $LASTEXITCODE
}
finally {
    $LockStream.Dispose()

    if ($null -ne $OldCargoHome) { $env:CARGO_HOME = $OldCargoHome } else { Remove-Item Env:CARGO_HOME -ErrorAction SilentlyContinue }
    if ($null -ne $OldTargetDir) { $env:CARGO_TARGET_DIR = $OldTargetDir } else { Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue }
    if ($null -ne $OldRegistryProtocol) { $env:CARGO_REGISTRIES_CRATES_IO_PROTOCOL = $OldRegistryProtocol } else { Remove-Item Env:CARGO_REGISTRIES_CRATES_IO_PROTOCOL -ErrorAction SilentlyContinue }
    if ($null -ne $OldSparse) { $env:CARGO_UNSTABLE_SPARSE_REGISTRY = $OldSparse } else { Remove-Item Env:CARGO_UNSTABLE_SPARSE_REGISTRY -ErrorAction SilentlyContinue }
}

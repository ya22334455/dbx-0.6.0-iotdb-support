param(
    [Parameter(Mandatory = $true)]
    [string]$AgentJarPath
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
$patchJar = Join-Path $repoRoot "crates\dbx-core\assets\iotdb-rpc-patch-2.0.8.jar"
if (-not (Test-Path $AgentJarPath)) {
    throw "Agent JAR not found: $AgentJarPath"
}
if (-not (Test-Path $patchJar)) {
    throw "Patch JAR not found: $patchJar"
}

Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

$patchBytes = @{}
$patchZip = [System.IO.Compression.ZipFile]::OpenRead($patchJar)
try {
    foreach ($entry in $patchZip.Entries) {
        if ($entry.FullName -like "org/apache/iotdb/rpc/IoTDBRpcDataSet*.class") {
            $ms = New-Object System.IO.MemoryStream
            $s = $entry.Open()
            try { $s.CopyTo($ms) } finally { $s.Dispose() }
            $patchBytes[$entry.FullName] = $ms.ToArray()
            $ms.Dispose()
        }
    }
} finally {
    $patchZip.Dispose()
}

if ($patchBytes.Count -eq 0) {
    throw "No IoTDBRpcDataSet class entries found in $patchJar"
}

$tmpPath = "$AgentJarPath.patched.tmp"
Copy-Item -Force $AgentJarPath $tmpPath

$zip = [System.IO.Compression.ZipFile]::Open($tmpPath, [System.IO.Compression.ZipArchiveMode]::Update)
try {
    $pom = $zip.GetEntry("META-INF/maven/org.apache.iotdb/iotdb-jdbc/pom.properties")
    if (-not $pom) {
        throw "Not an iotdb-jdbc agent JAR: missing pom.properties"
    }
    $reader = New-Object System.IO.StreamReader($pom.Open())
    try { $pomText = $reader.ReadToEnd() } finally { $reader.Dispose() }
    if ($pomText -notmatch "(?m)^version=2\.0\.8\s*$") {
        throw "Expected iotdb-jdbc version=2.0.8, got:`n$pomText"
    }

    $toDelete = @($zip.Entries | Where-Object { $_.FullName -like "org/apache/iotdb/rpc/IoTDBRpcDataSet*.class" })
    foreach ($entry in $toDelete) {
        $entry.Delete()
    }
    foreach ($kv in $patchBytes.GetEnumerator()) {
        $newEntry = $zip.CreateEntry($kv.Key, [System.IO.Compression.CompressionLevel]::Optimal)
        $out = $newEntry.Open()
        try {
            $out.Write($kv.Value, 0, $kv.Value.Length)
        } finally {
            $out.Dispose()
        }
    }
} finally {
    $zip.Dispose()
}

Move-Item -Force $tmpPath $AgentJarPath
Write-Host "Patched $($patchBytes.Count) IoTDBRpcDataSet class entries in $AgentJarPath"

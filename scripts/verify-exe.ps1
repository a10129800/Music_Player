# Thorough test script for music-studio-manager.exe
$exePath = "F:\IDE\Music Studio Manager\src-tauri\target\release\music-studio-manager.exe"
$appDataDir = "$env:APPDATA\com.musicstudio.manager"
$dbFile = Join-Path $appDataDir "music_studio.db"

Write-Host "=== Step 1: Checking EXE existence and details ==="
if (-not (Test-Path $exePath)) {
    Write-Error "EXE not found at $exePath"
    exit 1
}
$fileInfo = Get-Item $exePath
Write-Host "EXE Name: $($fileInfo.Name)"
Write-Host "EXE Size: $($fileInfo.Length) bytes ($([Math]::Round($fileInfo.Length / 1MB, 2)) MB)"
Write-Host "EXE Modified: $($fileInfo.LastWriteTime)"

Write-Host "`n=== Step 2: Launching Release EXE process ==="
$p = Start-Process -FilePath $exePath -PassThru
$procId = $p.Id
Write-Host "Launched process PID: $procId"

# Wait for initialization (allow WebView2 and SQLite setup to run)
Start-Sleep -Seconds 4

$proc = Get-Process -Id $procId -ErrorAction SilentlyContinue
$isAlive = ($proc -ne $null)
Write-Host "Process running after 4s: $isAlive"
if ($isAlive) {
    Write-Host "Process WorkingSet: $([Math]::Round($proc.WorkingSet64 / 1MB, 2)) MB"
    Write-Host "Process Responding: $($proc.Responding)"
}

# Check for WebView2 child processes
$children = Get-CimInstance Win32_Process | Where-Object { $_.ParentProcessId -eq $procId }
Write-Host "Child processes spawned by EXE: $($children.Count)"
foreach ($child in $children) {
    Write-Host "  -> Child PID: $($child.ProcessId), Name: $($child.Name)"
}

Write-Host "`n=== Step 3: Checking SQLite Database creation ==="
$dbExists = Test-Path $dbFile
$walExists = Test-Path "$dbFile-wal"
$shmExists = Test-Path "$dbFile-shm"
Write-Host "Database file exists: $dbExists ($dbFile)"
Write-Host "WAL file exists: $walExists"
Write-Host "SHM file exists: $shmExists"

if ($dbExists) {
    $dbInfo = Get-Item $dbFile
    Write-Host "Database Size: $($dbInfo.Length) bytes"
}

Write-Host "`n=== Step 4: Gracefully terminating process ==="
# Attempt normal CloseMainWindow first, then kill if needed
$closedGracefully = $proc.CloseMainWindow()
Start-Sleep -Seconds 1
$stillRunning = (Get-Process -Id $procId -ErrorAction SilentlyContinue) -ne $null
if ($stillRunning) {
    Stop-Process -Id $procId -Force
    Write-Host "Process stopped with Stop-Process"
} else {
    Write-Host "Process closed gracefully with CloseMainWindow"
}

# Also ensure any child processes are cleaned up
foreach ($child in $children) {
    Stop-Process -Id $child.ProcessId -Force -ErrorAction SilentlyContinue
}

# Verify clean exit
Start-Sleep -Seconds 1
$cleanExit = (Get-Process -Id $procId -ErrorAction SilentlyContinue) -eq $null
Write-Host "Process completely terminated: $cleanExit"

Write-Host "`n=== Summary ==="
Write-Host "EXE Started: $isAlive"
Write-Host "WebView2 Spawned: $($children.Count -gt 0)"
Write-Host "SQLite DB Initialized: $dbExists"
Write-Host "Clean Exit: $cleanExit"

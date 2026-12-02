param(
    [string]$Executable = (Join-Path $PSScriptRoot '../target/release/prompt-workbench.exe'),
    [ValidateRange(2, 20)][int]$LaunchCount = 8
)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'This smoke test requires Windows.' }
$exe = (Resolve-Path $Executable).Path
if (Get-Process -Name 'prompt-workbench' -ErrorAction SilentlyContinue) {
    throw 'Exit the running workbench first. Existing user sessions are never closed by this test.'
}
$fixture = Join-Path ([IO.Path]::GetTempPath()) ('prompt-workbench-burst-' + [guid]::NewGuid().ToString('N'))
$oldDataDir = $env:PROMPT_WORKBENCH_DATA_DIR
$owned = @()
try {
    $env:PROMPT_WORKBENCH_DATA_DIR = Join-Path $fixture 'data'
    for ($i = 0; $i -lt $LaunchCount; $i++) {
        $owned += Start-Process -FilePath $exe -ArgumentList '--silent' -PassThru
    }
    $deadline = (Get-Date).AddSeconds(25)
    do {
        $alive = @($owned | Where-Object { $_.Refresh(); -not $_.HasExited })
        if ($alive.Count -eq 1 -and $alive[0].MainWindowHandle -ne 0) { break }
        Start-Sleep -Milliseconds 100
    } while ((Get-Date) -lt $deadline)
    if ($alive.Count -ne 1) { throw "FAIL rapid launches left $($alive.Count) processes running (expected 1)" }
    if ($alive[0].MainWindowHandle -eq 0) { throw 'FAIL activation was lost during silent startup' }
    if (-not $alive[0].Responding) { throw 'FAIL primary window is not responding' }
    Write-Output "PASS $LaunchCount rapid silent launches leave one responding, visible primary window"
} finally {
    foreach ($process in $owned) {
        $process.Refresh()
        if (-not $process.HasExited -and $process.Path -eq $exe) {
            Stop-Process -Id $process.Id -Force
            $process.WaitForExit(10000) | Out-Null
        }
    }
    $env:PROMPT_WORKBENCH_DATA_DIR = $oldDataDir
    if (Test-Path $fixture) {
        try { Remove-Item -LiteralPath $fixture -Recurse -Force }
        catch { Write-Warning "Temporary fixture retained for inspection: $fixture" }
    }
}

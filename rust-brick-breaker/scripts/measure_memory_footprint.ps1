param(
    [ValidateRange(1, 10)]
    [int]$Rounds = 3,
    [string]$OutputPath = (Join-Path $PSScriptRoot '..\evidence\ogm100-memory-footprint-windows.json'),
    [int]$PollIntervalMilliseconds = 10
)

$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$executable = Join-Path $projectRoot 'target\release\examples\memory_footprint_probe.exe'

if (-not (Test-Path $executable)) {
    throw "Missing $executable. Build it first with: cargo build --release --example memory_footprint_probe --locked --offline"
}

function Get-ProcessSample([System.Diagnostics.Process]$Process) {
    $Process.Refresh()
    [pscustomobject]@{
        WorkingSetBytes = [int64]$Process.WorkingSet64
        PrivateBytes = [int64]$Process.PrivateMemorySize64
        PeakWorkingSetBytes = [int64]$Process.PeakWorkingSet64
        PeakPagedMemoryBytes = [int64]$Process.PeakPagedMemorySize64
    }
}

$results = [System.Collections.Generic.List[object]]::new()

foreach ($backend in @('quickjs', 'ogma')) {
    for ($round = 1; $round -le $Rounds; $round++) {
        Write-Host "Measuring $backend round $round/$Rounds ..."
        $startInfo = [System.Diagnostics.ProcessStartInfo]::new()
        $startInfo.FileName = $executable
        $startInfo.Arguments = $backend
        $startInfo.UseShellExecute = $false
        $startInfo.CreateNoWindow = $true
        $startInfo.RedirectStandardOutput = $true
        $startInfo.RedirectStandardError = $true

        $process = [System.Diagnostics.Process]::new()
        $process.StartInfo = $startInfo
        if (-not $process.Start()) {
            throw "Could not start the $backend memory probe."
        }

        try {
            $baselineMarker = $process.StandardOutput.ReadLine()
            if ($baselineMarker -notlike 'BASELINE*') {
                throw "Unexpected baseline marker from ${backend}: $baselineMarker"
            }
            $baseline = Get-ProcessSample $process

            # The probe compiles/initializes the selected game backend, executes
            # 10,000 fixed updates, then holds the live runtime for five seconds.
            # ReadLine waits only for the explicit READY marker (not for exit).
            $readyMarker = $process.StandardOutput.ReadLine()
            if ($readyMarker -notlike 'READY*') {
                $stderr = $process.StandardError.ReadToEnd()
                throw "$backend exited before READY. $stderr"
            }
            $ready = Get-ProcessSample $process

            $maximumSampledWorkingSet = $ready.WorkingSetBytes
            $maximumSampledPrivateBytes = $ready.PrivateBytes
            $peakWorkingSet = $ready.PeakWorkingSetBytes
            $peakPagedMemory = $ready.PeakPagedMemoryBytes

            while (-not $process.HasExited) {
                $sample = Get-ProcessSample $process
                $maximumSampledWorkingSet = [Math]::Max(
                    $maximumSampledWorkingSet,
                    $sample.WorkingSetBytes
                )
                $maximumSampledPrivateBytes = [Math]::Max(
                    $maximumSampledPrivateBytes,
                    $sample.PrivateBytes
                )
                $peakWorkingSet = [Math]::Max(
                    $peakWorkingSet,
                    $sample.PeakWorkingSetBytes
                )
                $peakPagedMemory = [Math]::Max(
                    $peakPagedMemory,
                    $sample.PeakPagedMemoryBytes
                )
                Start-Sleep -Milliseconds $PollIntervalMilliseconds
            }

            $process.WaitForExit()
            $finalSample = Get-ProcessSample $process
            $peakWorkingSet = [Math]::Max($peakWorkingSet, $finalSample.PeakWorkingSetBytes)
            $peakPagedMemory = [Math]::Max($peakPagedMemory, $finalSample.PeakPagedMemoryBytes)
            $stdoutTail = $process.StandardOutput.ReadToEnd()
            $stderrTail = $process.StandardError.ReadToEnd()

            if ($process.ExitCode -ne 0) {
                throw "$backend memory probe failed with exit code $($process.ExitCode): $stderrTail $stdoutTail"
            }

            $results.Add([pscustomobject]@{
                backend = $backend
                round = $round
                baseline_working_set_bytes = $baseline.WorkingSetBytes
                baseline_private_bytes = $baseline.PrivateBytes
                peak_working_set_bytes = $peakWorkingSet
                maximum_sampled_working_set_after_ready_bytes = $maximumSampledWorkingSet
                private_bytes_at_ready = $ready.PrivateBytes
                maximum_sampled_private_bytes_after_ready = $maximumSampledPrivateBytes
                peak_paged_memory_bytes = $peakPagedMemory
                ready_marker = $readyMarker
                exit_code = $process.ExitCode
            })
        }
        finally {
            $process.Dispose()
        }
    }
}

$outputDirectory = Split-Path -Parent $OutputPath
New-Item -ItemType Directory -Force -Path $outputDirectory | Out-Null
$results | ConvertTo-Json -Depth 4 | Set-Content -Encoding utf8 $OutputPath

Write-Host ""
Write-Host "Raw results: $OutputPath"
$results | Format-Table backend, round, peak_working_set_bytes, private_bytes_at_ready, peak_paged_memory_bytes -AutoSize

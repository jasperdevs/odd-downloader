# How much memory and processor a program takes while it waits, as Task Manager shows it: its own memory, not what it shares.
#
#   scripts/try/measure.ps1 -Program <app.exe> [-Wait 45]
param([Parameter(Mandatory)] [string] $Program, [int] $Wait = 45)
$ErrorActionPreference = 'Stop'
$null = Start-Process $Program -PassThru
Start-Sleep $Wait
$name = [IO.Path]::GetFileNameWithoutExtension($Program)
$all = @(Get-Process $name)
$before = ($all | ForEach-Object { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum
Start-Sleep 15
$all | ForEach-Object { $_.Refresh() }
$busy = (($all | ForEach-Object { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum - $before) / 15000 / [Environment]::ProcessorCount
$own = (Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $_.IDProcess -in $all.Id } | Measure-Object WorkingSetPrivate -Sum).Sum
$inUse = ($all | Measure-Object WorkingSet64 -Sum).Sum
'{0}: {1:0} MB its own, {2:0} MB with what it shares, {3:0.0} % of the processor, after {4} s' -f $name, ($own / 1MB), ($inUse / 1MB), ($busy * 100), $Wait
$all | Stop-Process -Force

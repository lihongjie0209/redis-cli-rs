param(
    [Parameter(Mandatory=$true)][string]$Candidate,
    [string]$Artifacts = (Join-Path $env:TEMP ('rcli-console-smoke-' + [guid]::NewGuid().ToString('N'))),
    [int]$DeadlineMillis = 6000,
    [switch]$StagedPing,
    [ValidateSet('delete', 'home-end', 'kill-line')][string]$KeyCase
)
$ErrorActionPreference = 'Stop'
# Independently declared literal bytes; do not derive from a source transcript.
$KeyInputs = @{
    'delete' = [byte[]]@(0x50,0x49,0x4e,0x58,0x7f,0x47,0x0d)
    'home-end' = [byte[]]@(0x49,0x4e,0x47,0x01,0x50,0x05,0x0d)
    'kill-line' = [byte[]]@(0x4a,0x55,0x4e,0x4b,0x15,0x50,0x49,0x4e,0x47,0x0d)
}
$HasKeyCase = -not [string]::IsNullOrEmpty($KeyCase)
$RequiresPongGate = $StagedPing -or $HasKeyCase
if ($DeadlineMillis -lt 1000 -or $DeadlineMillis -gt 15000) { throw 'bounded deadline must be 1000..15000 ms' }
if (Test-Path -LiteralPath $Artifacts) { throw 'fresh owned artifact directory required' }
New-Item -ItemType Directory -Path $Artifacts | Out-Null
$Artifacts = (Resolve-Path -LiteralPath $Artifacts).Path
[IO.File]::WriteAllText((Join-Path $Artifacts 'supervisor.pid'), [string]$PID, [Text.Encoding]::ASCII)
Write-Output ('ARTIFACTS ' + $Artifacts)
$ChildSupport = Join-Path $PSScriptRoot 'windows-console-child.cs'
Copy-Item -LiteralPath $ChildSupport -Destination (Join-Path $Artifacts 'child.snapshot.cs')
$ChildWrapper = Join-Path $Artifacts 'console-child.exe'
Add-Type -Path (Join-Path $Artifacts 'child.snapshot.cs') -OutputAssembly $ChildWrapper -OutputType ConsoleApplication
$Support = Join-Path $PSScriptRoot 'windows-console-support.cs'
Copy-Item -LiteralPath $Support -Destination (Join-Path $Artifacts 'support.snapshot.cs')
Copy-Item -LiteralPath $PSCommandPath -Destination (Join-Path $Artifacts 'tool.snapshot.ps1')
$Snapshot = Join-Path $Artifacts 'redis-cli.exe'
Copy-Item -LiteralPath $Candidate -Destination $Snapshot
Add-Type -Path (Join-Path $Artifacts 'support.snapshot.cs')
function Save-Run($Name, $Run) {
    $raw = New-Object byte[] ($Run.RawHex.Length / 2)
    for ($i = 0; $i -lt $raw.Length; $i++) { $raw[$i] = [Convert]::ToByte($Run.RawHex.Substring(2*$i,2),16) }
    [IO.File]::WriteAllBytes((Join-Path $Artifacts ($Name + '.raw')), $raw)
    $Run | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath (Join-Path $Artifacts ($Name + '.json')) -Encoding UTF8
}
function File-Sha256([string]$Path) {
    $Hasher = [Security.Cryptography.SHA256]::Create()
    $Stream = [IO.File]::OpenRead($Path)
    try { return [OwnedConsoleSmoke]::Hex($Hasher.ComputeHash($Stream)) }
    finally { $Stream.Dispose(); $Hasher.Dispose() }
}
$Manifest = [ordered]@{
    candidate_source = $Candidate
    candidate_sha256 = (File-Sha256 $Snapshot)
    tool_sha256 = (File-Sha256 $PSCommandPath)
    support_sha256 = (File-Sha256 $Support)
    child_support_sha256 = (File-Sha256 $ChildSupport)
    powershell_version = $PSVersionTable.PSVersion.ToString()
    os_version = [Environment]::OSVersion.VersionString
    size_columns = 80; size_rows = 24
    scenario = $(if ($HasKeyCase) { 'key-' + $KeyCase } elseif ($StagedPing) { 'staged-ping' } else { 'minimal' })
    key_case = $KeyCase
    key_input_hex = $(if ($HasKeyCase) { [OwnedConsoleSmoke]::Hex($KeyInputs[$KeyCase]) } else { $null })
    deadline_millis = $DeadlineMillis
    rendering_policy = 'Raw ConPTY bytes retained; no exact Linux PTY rendering claim'
    cleanup_policy = 'Only owned child handles/pipes/private console/loopback listener; artifacts retained'
}
$Token = 'RCLI_CONPTY_' + [guid]::NewGuid().ToString('N')
$KeyBytes = [Text.Encoding]::ASCII.GetBytes('@echo ' + $Token + "`r`n")
$Capability = [OwnedConsoleSmoke]::Run($env:ComSpec, '/D /Q', $KeyBytes, $DeadlineMillis, $true, (Join-Path $Artifacts 'capability-child.pid'), $Token, [Text.Encoding]::ASCII.GetBytes("@exit 23`r`n"), $ChildWrapper)
Save-Run 'capability' $Capability
$SentinelHex = [OwnedConsoleSmoke]::Hex([Text.Encoding]::ASCII.GetBytes($Token))
$CapabilityConsole = $null
if (-not [string]::IsNullOrEmpty($Capability.ChildConsoleReceipt)) { $CapabilityConsole = $Capability.ChildConsoleReceipt | ConvertFrom-Json }
$CapabilityValid = ($null -ne $CapabilityConsole -and $CapabilityConsole.before_valid -and $CapabilityConsole.after_valid -and $CapabilityConsole.restored -and $CapabilityConsole.same -and$Capability.Capability -and $Capability.ExitObserved -and $Capability.ExitCode -eq 23 -and
    $Capability.InputWritten -and $Capability.OutputGateObserved -and $Capability.RawHex.Contains($SentinelHex) -and -not $Capability.TimedOut -and
    $Capability.Error -eq '' -and $Capability.ReadError -eq '' -and $Capability.ReaderStopped -and
    $Capability.ConsoleClosed -and $Capability.OwnedJobAssigned -and $Capability.HandlesClosed -and $Capability.ParentModesUnchanged)
$Summary = [ordered]@{ manifest=$Manifest; capability_valid=$CapabilityValid; sentinel_hex=$SentinelHex;
    capability=$Capability; candidate_executed=$false }
if ($CapabilityValid) {
    $Peer = New-Object OwnedConsoleSmoke+Peer
    try {
        if ($RequiresPongGate) {
            $FirstInput = $(if ($HasKeyCase) { $KeyInputs[$KeyCase] } else { [Text.Encoding]::ASCII.GetBytes("PING`r") })
            if ($HasKeyCase) {
                $FollowingPrompt = '127.0.0.1:' + $Peer.Port + '>'
                $Run = [OwnedConsoleSmoke]::RunKeyCase($Snapshot, ('-h 127.0.0.1 -p ' + $Peer.Port),
                    [byte[]]$FirstInput, $DeadlineMillis, $true, (Join-Path $Artifacts 'candidate-child.pid'),
                    'PONG', [Text.Encoding]::ASCII.GetBytes("exit`r"), $ChildWrapper, $FollowingPrompt)
            } else {
                $Run = [OwnedConsoleSmoke]::Run($Snapshot, ('-h 127.0.0.1 -p ' + $Peer.Port),
                    [byte[]]$FirstInput, $DeadlineMillis, $true, (Join-Path $Artifacts 'candidate-child.pid'),
                    'PONG', [Text.Encoding]::ASCII.GetBytes("exit`r"), $ChildWrapper)
            }
        } else {
            $Run = [OwnedConsoleSmoke]::Run($Snapshot, ('-h 127.0.0.1 -p ' + $Peer.Port),
                [Text.Encoding]::ASCII.GetBytes("PING`rexit`r"), $DeadlineMillis, $true, (Join-Path $Artifacts 'candidate-child.pid'), $null, $null, $ChildWrapper)
        }
    } finally { $Peer.Dispose() }
    Save-Run 'candidate' $Run
    $Summary.candidate_executed = $true
    $Summary.candidate = $Run
    $Summary.candidate_console = $null
    if (-not [string]::IsNullOrEmpty($Run.ChildConsoleReceipt)) { $Summary.candidate_console = $Run.ChildConsoleReceipt | ConvertFrom-Json }
    $Summary.peer = [ordered]@{ port=$Peer.Port; commands_hex=$Peer.CommandsHex; raw_hex=$Peer.RawHex; responses_hex=$Peer.ResponsesHex;
        errors=$Peer.Errors; worker_stopped=$Peer.WorkerStopped }
    $Summary.candidate_console_verified = ($null -ne $Summary.candidate_console -and $Summary.candidate_console.before_valid -and $Summary.candidate_console.after_valid)
    $PingSeen = $false
    foreach ($Command in $Peer.CommandsHex) { if ($Command.Count -eq 1 -and $Command[0] -eq '50494e47') { $PingSeen = $true } }
    $Summary.candidate_editor_ready = ($Summary.candidate_console_verified -and $Run.PromptObserved -and $Run.InputWritten -and
        $PingSeen -and $Run.ExitObserved -and $Run.ExitCode -eq 0 -and -not $Run.TimedOut -and $Run.Error -eq '' -and
        $Run.ReaderStopped -and $Run.ConsoleClosed -and $Run.HandlesClosed -and $Peer.WorkerStopped -and $Peer.Errors.Count -eq 0)
    $Summary.reader_observed_pong = $Run.RawHex.Contains('504f4e47')
    $Summary.pong_gate_before_exit = ($Run.OutputGateObserved -and $Run.AfterInputWritten -and
        $Run.OutputGateObservedMillis -le $Run.AfterInputWrittenMillis)
    if ($RequiresPongGate) { $Summary.candidate_editor_ready = ($Summary.candidate_editor_ready -and $Summary.reader_observed_pong -and $Summary.pong_gate_before_exit) }
    if ($HasKeyCase) {
        $Summary.following_prompt_after_pong = ($Run.FollowingPromptObserved -and $Run.PongRawOffset -ge 0 -and
            $Run.FollowingPromptRawOffset -ge $Run.PongRawOffset + 4 -and $Run.AfterInputWritten -and
            $Run.FollowingPromptObservedMillis -le $Run.AfterInputWrittenMillis)
        $Summary.key_case_wire_exact = ($Peer.CommandsHex.Count -eq 2 -and
            $Peer.CommandsHex[0].Count -eq 2 -and $Peer.CommandsHex[0][0] -eq '434f4d4d414e44' -and $Peer.CommandsHex[0][1] -eq '444f4353' -and
            $Peer.CommandsHex[1].Count -eq 1 -and $Peer.CommandsHex[1][0] -eq '50494e47')
        $Summary.key_case_modes_restored = ($Summary.candidate_console.program_same -and $Summary.candidate_console.restored -and $Run.ParentModesUnchanged)
        $Summary.candidate_editor_ready = ($Summary.candidate_editor_ready -and $Summary.key_case_wire_exact -and $Summary.following_prompt_after_pong -and
            $Summary.key_case_modes_restored -and $Run.ReadError -eq '' -and $Run.OwnedJobAssigned)
    }
    $Summary.baseline_policy = 'Observed console status/error and actual wire only; unsupported raw-mode baseline is a functional gap, not healthy editor acceptance'
}
$Summary | ConvertTo-Json -Depth 18 | Set-Content -LiteralPath (Join-Path $Artifacts 'summary.json') -Encoding UTF8
Write-Output ('ARTIFACTS ' + $Artifacts)
Write-Output ('CAPABILITY_VALID ' + $CapabilityValid)
if (-not $CapabilityValid) { exit 1 }
if ($Summary.candidate_executed) {
    Write-Output ('CANDIDATE_STATUS ' + $Summary.candidate.ExitCode)
    Write-Output ('EDITOR_READY ' + $Summary.candidate_editor_ready)
    if (-not $Summary.candidate_editor_ready) { exit 2 }
}
exit 0

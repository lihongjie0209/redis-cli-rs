# Read-only candidate metadata, NOT a license grant or selected-linker receipt.
# Windows PowerShell 5.1; no install/fetch, file payload copies or global scans.
[CmdletBinding()]
param(
    [string]$OutputPath,
    [switch]$SelfTest
)
Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'

function New-InventoryState {
    return @{ Files = New-Object System.Collections.ArrayList; Skips = New-Object System.Collections.ArrayList }
}
function Add-Skip($State, [string]$Root, [string]$Relative, [string]$Reason) {
    [void]$State.Skips.Add([ordered]@{ root = $Root; relative_path = $Relative; reason = $Reason })
}
function Test-ReparseChain([string]$Path) {
    $Current = [IO.Path]::GetFullPath($Path)
    while ($Current) {
        if (Test-Path -LiteralPath $Current) {
            $Item = Get-Item -Force -LiteralPath $Current
            if (($Item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) { return $true }
        }
        $Parent = [IO.Path]::GetDirectoryName($Current)
        if ($Parent -eq $Current) { break }
        $Current = $Parent
    }
    return $false
}
function Get-RelativeLeaf([string]$RootPath, [string]$FullPath) {
    $Prefix = [IO.Path]::GetFullPath($RootPath).TrimEnd('\') + '\'
    $Full = [IO.Path]::GetFullPath($FullPath)
    if (-not $Full.StartsWith($Prefix, [StringComparison]::OrdinalIgnoreCase)) { throw 'OutsideLogicalRoot' }
    return $Full.Substring($Prefix.Length).Replace('\', '/')
}
function Get-Sha256File([string]$Path) {
    $Stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    $Algorithm = [Security.Cryptography.SHA256]::Create()
    try { return ([BitConverter]::ToString($Algorithm.ComputeHash($Stream))).Replace('-', '').ToLowerInvariant() }
    finally { $Algorithm.Dispose(); $Stream.Dispose() }
}
function Add-FileMetadata($State, [string]$Root, [string]$RootPath, [string]$Relative) {
    if ($Relative -match '(^|/)(\.|\.\.)(/|$)' -or $Relative -match '[:\\]' -or $Relative.StartsWith('/')) { throw 'UnsafeRelativePath' }
    $Path = Join-Path $RootPath $Relative.Replace('/', '\')
    if (-not (Test-Path -LiteralPath $Path)) { Add-Skip $State $Root $Relative 'missing-file'; return }
    try {
        if (Test-ReparseChain $Path) { Add-Skip $State $Root $Relative 'reparse-point'; return }
        $Item = Get-Item -Force -LiteralPath $Path
        if ($Item.PSIsContainer) { Add-Skip $State $Root $Relative 'not-regular-file'; return }
        $Length = $Item.Length
        $Hash = Get-Sha256File $Path
        $After = Get-Item -Force -LiteralPath $Path
        if ($After.Length -ne $Length -or $After.LastWriteTimeUtc -ne $Item.LastWriteTimeUtc) { Add-Skip $State $Root $Relative 'changed-during-read'; return }
        [void]$State.Files.Add([ordered]@{ root = $Root; relative_path = $Relative; size = $Length; sha256 = $Hash })
    } catch {
        if ($SelfTest) { [Console]::Error.WriteLine('Metadata failure id: ' + $_.FullyQualifiedErrorId) }
        Add-Skip $State $Root $Relative 'metadata-read-failed'
    }
}
function Get-BoundedNotices($State, [string]$Root, [string]$RootPath) {
    if (-not (Test-Path -LiteralPath $RootPath)) { Add-Skip $State $Root '' 'missing-root'; return }
    if (Test-ReparseChain $RootPath) { Add-Skip $State $Root '' 'reparse-point'; return }
    if (-not (Get-Item -Force -LiteralPath $RootPath).PSIsContainer) { Add-Skip $State $Root '' 'not-directory'; return }
    $Queue = New-Object System.Collections.Queue
    $Queue.Enqueue(@{ Path = $RootPath; Depth = 0 })
    while ($Queue.Count -gt 0) {
        $Current = $Queue.Dequeue()
        try { $Entries = @(Get-ChildItem -Force -LiteralPath $Current.Path | Sort-Object Name) }
        catch {
            $FailedRelative = ''
            if ($Current.Depth -gt 0) { $FailedRelative = Get-RelativeLeaf $RootPath $Current.Path }
            Add-Skip $State $Root $FailedRelative 'directory-read-failed'; continue
        }
        foreach ($Entry in $Entries) {
            $Relative = Get-RelativeLeaf $RootPath $Entry.FullName
            if (($Entry.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) { Add-Skip $State $Root $Relative 'reparse-point'; continue }
            if ($Entry.PSIsContainer) {
                # At most three relative leaf components: root file depth 1,
                # two directory levels + file depth 3. Never inspect depth 4.
                if ($Current.Depth -lt 2) { $Queue.Enqueue(@{ Path = $Entry.FullName; Depth = $Current.Depth + 1 }) }
                else { Add-Skip $State $Root $Relative 'depth-limit' }
            } elseif ($Entry.Name -match '(?i)(licen[cs]e|eula|redist|notice)') {
                Add-FileMetadata $State $Root $RootPath $Relative
            }
        }
    }
}
function Get-SelectedToolset($State, [string]$VsRoot) {
    $Relative = 'VC/Auxiliary/Build/Microsoft.VCToolsVersion.default.txt'
    Add-FileMetadata $State 'VS-Selection' $VsRoot $Relative
    $Path = Join-Path $VsRoot $Relative.Replace('/', '\')
    if (-not (Test-Path -LiteralPath $Path) -or (Test-ReparseChain $Path)) { return $null }
    try {
        if ((Get-Item -LiteralPath $Path).Length -gt 256) { Add-Skip $State 'VS-Selection' $Relative 'invalid-version-file'; return $null }
        $Version = [IO.File]::ReadAllText($Path).Trim()
        if ($Version -notmatch '^\d+\.\d+\.\d+(?:\.\d+)?$') { Add-Skip $State 'VS-Selection' $Relative 'invalid-version-file'; return $null }
        return $Version
    } catch { Add-Skip $State 'VS-Selection' $Relative 'version-read-failed'; return $null }
}
function Get-VsCandidateMetadata($State, [string]$VsRoot) {
    Get-BoundedNotices $State 'VS-Licenses' (Join-Path $VsRoot 'Licenses')
    $Version = Get-SelectedToolset $State $VsRoot
    if ($Version) {
        $Toolset = Join-Path $VsRoot ('VC\Tools\MSVC\' + $Version)
        Get-BoundedNotices $State 'VS-CRT-Source' (Join-Path $Toolset 'crt\src')
        foreach ($Name in @('libcmt.lib', 'libvcruntime.lib', 'libcpmt.lib')) {
            Add-FileMetadata $State 'VS-x64-Libraries' $Toolset ('lib/x64/' + $Name)
        }
    }
    return $Version
}
function Get-SdkCandidateMetadata($State, [string]$SdkRoot) {
    Get-BoundedNotices $State 'SDK-Licenses' (Join-Path $SdkRoot 'Licenses')
    $LibRoot = Join-Path $SdkRoot 'Lib'
    if (-not (Test-Path -LiteralPath $LibRoot)) { Add-Skip $State 'SDK-UCRT-Libraries' '' 'missing-root'; return }
    if (Test-ReparseChain $LibRoot) { Add-Skip $State 'SDK-UCRT-Libraries' '' 'reparse-point'; return }
    try { $Versions = @(Get-ChildItem -Force -LiteralPath $LibRoot | Where-Object { $_.Name -match '^\d+\.\d+\.\d+\.\d+$' } | Sort-Object Name) }
    catch { Add-Skip $State 'SDK-UCRT-Libraries' '' 'directory-read-failed'; return }
    if ($Versions.Count -eq 0) { Add-Skip $State 'SDK-UCRT-Libraries' '' 'no-version-directories' }
    foreach ($Version in $Versions) {
        if (($Version.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) { Add-Skip $State 'SDK-UCRT-Libraries' $Version.Name 'reparse-point'; continue }
        if ($Version.PSIsContainer) { Add-FileMetadata $State 'SDK-UCRT-Libraries' $LibRoot ($Version.Name + '/ucrt/x64/libucrt.lib') }
    }
}
function Get-InstalledVs($State, [string]$ProgramFilesX86) {
    $Locator = Join-Path $ProgramFilesX86 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (-not (Test-Path -LiteralPath $Locator)) { Add-Skip $State 'VS-Discovery' 'vswhere.exe' 'missing-file'; return $null }
    if (Test-ReparseChain $Locator) { Add-Skip $State 'VS-Discovery' 'vswhere.exe' 'reparse-point'; return $null }
    $Info = New-Object Diagnostics.ProcessStartInfo
    $Info.FileName = $Locator
    $Info.Arguments = '-latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -format json -utf8 -nologo'
    $Info.UseShellExecute = $false
    $Info.RedirectStandardOutput = $true
    $Info.RedirectStandardError = $true
    $Info.StandardOutputEncoding = New-Object Text.UTF8Encoding($false)
    $Process = New-Object Diagnostics.Process
    $Process.StartInfo = $Info
    try {
        [void]$Process.Start()
        $Out = $Process.StandardOutput.ReadToEndAsync()
        $Err = $Process.StandardError.ReadToEndAsync()
        if (-not $Process.WaitForExit(30000)) { $Process.Kill(); $Process.WaitForExit(); Add-Skip $State 'VS-Discovery' 'vswhere.exe' 'timeout'; return $null }
        if ($Process.ExitCode -ne 0) { Add-Skip $State 'VS-Discovery' 'vswhere.exe' 'query-failed'; return $null }
        $Instances = @($Out.Result | ConvertFrom-Json)
        if ($Instances.Count -ne 1 -or -not $Instances[0].installationPath -or -not $Instances[0].installationVersion) { Add-Skip $State 'VS-Discovery' '' 'no-matching-installation'; return $null }
        if ($Instances[0].installationVersion -notmatch '^\d+(?:\.\d+){1,3}$') { Add-Skip $State 'VS-Discovery' '' 'invalid-version'; return $null }
        $InstalledPath = [string]$Instances[0].installationPath
        if ($InstalledPath -notmatch '^[A-Za-z]:\\' -or $InstalledPath -match '(?i)(^[A-Za-z]:\\Users(?:\\|$)|\\AppData\\|\\Temp\\)') {
            Add-Skip $State 'VS-Discovery' '' 'disallowed-installation-root'; return $null
        }
        return @{ Path = $InstalledPath; Version = [string]$Instances[0].installationVersion }
    } catch { Add-Skip $State 'VS-Discovery' 'vswhere.exe' 'query-failed'; return $null }
    finally { $Process.Dispose() }
}
function Write-FreshJson([string]$Path, $Value) {
    $Full = [IO.Path]::GetFullPath($Path)
    if (Test-ReparseChain ([IO.Path]::GetDirectoryName($Full))) { throw 'ReparseOutputParent' }
    $Bytes = (New-Object Text.UTF8Encoding($false)).GetBytes(($Value | ConvertTo-Json -Depth 16) + "`n")
    $Created = $false
    $Stream = $null
    try {
        $Stream = [IO.File]::Open($Full, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
        $Created = $true
        $Stream.Write($Bytes, 0, $Bytes.Length)
        $Stream.Flush($true)
    } catch {
        if ($Stream) { $Stream.Dispose(); $Stream = $null }
        if ($Created) { [IO.File]::Delete($Full) }
        throw
    } finally { if ($Stream) { $Stream.Dispose() } }
}
function New-Result($State, $VsVersion, $Toolset) {
    return [ordered]@{
        schema_version = 1
        scope = 'Candidate file metadata only; not terms approval, selected-linker correspondence, native execution or release acceptance.'
        required_component = 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64'
        visual_studio_version = $VsVersion
        default_msvc_toolset_version = $Toolset
        maximum_notice_leaf_components = 3
        powershell_version = $PSVersionTable.PSVersion.ToString()
        files = @($State.Files | Sort-Object @{ Expression = { $_['root'] } }, @{ Expression = { $_['relative_path'] } })
        skips = @($State.Skips | Sort-Object @{ Expression = { $_['root'] } }, @{ Expression = { $_['relative_path'] } }, @{ Expression = { $_['reason'] } })
    }
}
function Assert-Inventory([bool]$Condition, [string]$Message) {
    if (-not $Condition) { throw ('SelfTest:' + $Message) }
}
function Invoke-SelfTest {
    $Owned = Join-Path ([IO.Path]::GetTempPath()) ('rcli-crt-inventory-' + [Guid]::NewGuid().ToString('N'))
    [void][IO.Directory]::CreateDirectory($Owned)
    $Link = $null
    try {
        $Tree = Join-Path $Owned 'tree'
        [void][IO.Directory]::CreateDirectory((Join-Path $Tree 'd1\d2\d3'))
        $Payload = [byte[]](0, 255, 13, 10, 65)
        [IO.File]::WriteAllBytes((Join-Path $Tree 'LICENSE.txt'), $Payload)
        [IO.File]::WriteAllText((Join-Path $Tree 'unknown.env'), 'not selected')
        [IO.File]::WriteAllText((Join-Path $Tree 'd1\d2\NOTICE.txt'), 'depth three')
        [IO.File]::WriteAllText((Join-Path $Tree 'd1\d2\d3\LICENSE.txt'), 'too deep')
        $Target = Join-Path $Owned 'target'
        [void][IO.Directory]::CreateDirectory($Target)
        [IO.File]::WriteAllText((Join-Path $Target 'EULA.txt'), 'junction payload must not be hashed')
        $Link = Join-Path $Tree 'junction'
        [void](New-Item -ItemType Junction -Path $Link -Value $Target)
        $State = New-InventoryState
        Get-BoundedNotices $State 'Synthetic' $Tree
        Get-BoundedNotices $State 'Missing' (Join-Path $Owned 'absent')
        Get-BoundedNotices $State 'ReparseRoot' $Link
        Assert-Inventory ($State.Files.Count -eq 2) 'selection/depth'
        $File = @($State.Files | Where-Object { $_.relative_path -eq 'LICENSE.txt' })
        $Algorithm = [Security.Cryptography.SHA256]::Create()
        try { $Expected = ([BitConverter]::ToString($Algorithm.ComputeHash($Payload))).Replace('-', '').ToLowerInvariant() } finally { $Algorithm.Dispose() }
        Assert-Inventory ($File.Count -eq 1 -and $File[0].size -eq 5 -and $File[0].sha256 -eq $Expected) 'binary hash'
        Assert-Inventory (@($State.Skips | Where-Object { $_.reason -eq 'depth-limit' }).Count -eq 1) 'depth skip'
        Assert-Inventory (@($State.Skips | Where-Object { $_.reason -eq 'reparse-point' }).Count -eq 2) 'junction skips'
        Assert-Inventory (@($State.Skips | Where-Object { $_.reason -eq 'missing-root' }).Count -eq 1) 'missing skip'
        $VsRoot = Join-Path $Owned 'vs'
        $SdkRoot = Join-Path $Owned 'sdk'
        $FixtureFiles = @(
            'vs/Licenses/EULA.rtf',
            'vs/VC/Auxiliary/Build/Microsoft.VCToolsVersion.default.txt',
            'vs/VC/Tools/MSVC/14.99.12345/crt/src/NOTICE.txt',
            'vs/VC/Tools/MSVC/14.99.12345/lib/x64/libcmt.lib',
            'vs/VC/Tools/MSVC/14.99.12345/lib/x64/libvcruntime.lib',
            'vs/VC/Tools/MSVC/14.99.12345/lib/x64/libcpmt.lib',
            'sdk/Licenses/sdk_license.rtf',
            'sdk/Lib/10.0.12345.0/ucrt/x64/libucrt.lib',
            'sdk/Lib/not-version/ucrt/x64/libucrt.lib'
        )
        foreach ($Name in $FixtureFiles) {
            $FixturePath = Join-Path $Owned $Name.Replace('/', '\')
            [void][IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($FixturePath))
            [IO.File]::WriteAllBytes($FixturePath, $Payload)
        }
        $VersionFile = Join-Path $VsRoot 'VC\Auxiliary\Build\Microsoft.VCToolsVersion.default.txt'
        [IO.File]::WriteAllText($VersionFile, "14.99.12345`r`n")
        $VsState = New-InventoryState
        $Version = Get-VsCandidateMetadata $VsState $VsRoot
        Assert-Inventory ($Version -eq '14.99.12345' -and $VsState.Files.Count -eq 6) 'selected toolset metadata'
        $SdkState = New-InventoryState
        Get-SdkCandidateMetadata $SdkState $SdkRoot
        Assert-Inventory ($SdkState.Files.Count -eq 2 -and @($SdkState.Files | Where-Object { $_.relative_path -match 'not-version' }).Count -eq 0) 'SDK version candidate selection'
        $MissingVsState = New-InventoryState
        $MissingVs = Get-InstalledVs $MissingVsState (Join-Path $Owned 'no-installed-vs')
        Assert-Inventory ($null -eq $MissingVs -and $MissingVsState.Skips.Count -eq 1) 'missing locator metadata'
        [IO.File]::WriteAllText($VersionFile, '..\..\escape')
        $InvalidVersion = Get-SelectedToolset $VsState $VsRoot
        Assert-Inventory ($null -eq $InvalidVersion) 'toolset traversal rejected'
        $Result = New-Result $State $null $null
        $Output = Join-Path $Owned 'result.json'
        Write-FreshJson $Output $Result
        $Before = [IO.File]::ReadAllBytes($Output)
        $Blocked = $false
        try { Write-FreshJson $Output @{ forbidden = 'overwrite' } } catch { $Blocked = $true }
        Assert-Inventory $Blocked 'overwrite blocked'
        Assert-Inventory ([Convert]::ToBase64String($Before) -eq [Convert]::ToBase64String([IO.File]::ReadAllBytes($Output))) 'existing output unchanged'
        $Text = [Text.Encoding]::UTF8.GetString($Before)
        Assert-Inventory (-not $Text.Contains($Owned) -and -not $Text.Contains('unknown.env') -and -not $Text.Contains('junction payload')) 'no paths or payload copies'
        return [ordered]@{ self_test = 'passed'; checks = 12; powershell_version = $PSVersionTable.PSVersion.ToString(); scope = 'Owned synthetic tree only; not hosted runner or native artifact acceptance.' }
    } finally {
        if ($Link -and (Test-Path -LiteralPath $Link)) { [IO.Directory]::Delete($Link) }
        if (Test-Path -LiteralPath $Owned) { Remove-Item -Force -Recurse -LiteralPath $Owned }
    }
}
try {
    if ($SelfTest) { Invoke-SelfTest | ConvertTo-Json -Depth 4; exit 0 }
    if (-not $OutputPath) { throw 'ExplicitOutputPathRequired' }
    if (Test-Path -LiteralPath $OutputPath) { throw 'ExistingOutput' }
    $State = New-InventoryState
    $ProgramFilesX86 = [Environment]::GetFolderPath([System.Environment+SpecialFolder]::ProgramFilesX86)
    if (-not $ProgramFilesX86) { throw 'MachineProgramFilesRootUnavailable' }
    $Vs = Get-InstalledVs $State $ProgramFilesX86
    $Toolset = $null
    $VsVersion = $null
    if ($Vs) { $VsVersion = $Vs.Version; $Toolset = Get-VsCandidateMetadata $State $Vs.Path }
    else {
        Add-Skip $State 'VS-Licenses' '' 'no-matching-installation'
        Add-Skip $State 'VS-CRT-Source' '' 'no-matching-installation'
        Add-Skip $State 'VS-x64-Libraries' '' 'no-matching-installation'
    }
    Get-SdkCandidateMetadata $State (Join-Path $ProgramFilesX86 'Windows Kits\10')
    $Result = New-Result $State $VsVersion $Toolset
    Write-FreshJson $OutputPath $Result
    [ordered]@{ written = $true; files = $State.Files.Count; skips = $State.Skips.Count; scope = 'Metadata candidates only; no terms/linker/platform acceptance.' } | ConvertTo-Json -Depth 4
} catch {
    [Console]::Error.WriteLine('CRT inventory failed: ' + $_.Exception.GetType().Name)
    if ($SelfTest) {
        [Console]::Error.WriteLine('SelfTest failure id: ' + $_.FullyQualifiedErrorId)
        if ($_.Exception.Message.StartsWith('SelfTest:')) { [Console]::Error.WriteLine($_.Exception.Message) }
    }
    exit 1
}

[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$VerifiedInstaller,
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Baseline,
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Target,
    [string]$Node = 'node.exe',
    [switch]$UseHostedRunnerWebView2Policy,
    [switch]$RequireArm64,
    [string]$Ssh2Module
)

$ErrorActionPreference = 'Stop'
if ([version]$Baseline -ge [version]$Target) { throw 'The target must be newer than the baseline.' }
if ($UseHostedRunnerWebView2Policy -and $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'The machine WebView2 policy is only for a disposable GitHub-hosted runner.'
}
if ($Ssh2Module -and $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'The credentials upgrade test requires a disposable GitHub-hosted runner.'
}

$uninstallRoots = @(
    'HKCU:/Software/Microsoft/Windows/CurrentVersion/Uninstall'
    'HKLM:/Software/Microsoft/Windows/CurrentVersion/Uninstall'
    'HKLM:/Software/WOW6432Node/Microsoft/Windows/CurrentVersion/Uninstall'
)
# 兼容：旧版本产物仍使用 fineshell.exe 与 FineShell 显示名
$processNames = @('ZhanDu', 'fineshell')
if ((Get-Process -Name $processNames -ErrorAction SilentlyContinue) -or
    (Get-ChildItem -Path $uninstallRoots -ErrorAction SilentlyContinue |
        Get-ItemProperty | Where-Object DisplayName -Match '^(FineShell|栈渡)(\s|$)')) {
    throw 'Use a Windows test user or VM with no existing ZhanDu installation or process.'
}

$installer = (Resolve-Path -LiteralPath $VerifiedInstaller).Path
$workspace = Join-Path ([IO.Path]::GetTempPath()) ('zhandu-ota-' + [guid]::NewGuid().ToString('N'))
$install = Join-Path $workspace 'App'
$binaryPaths = @($processNames | ForEach-Object { Join-Path $install "$_.exe" })
New-Item -ItemType Directory -Path $workspace | Out-Null

function Get-TestProcess {
    Get-Process -Name $processNames -ErrorAction SilentlyContinue | Where-Object { $_.Path -in $binaryPaths }
}
function Get-TestBinary {
    $binaryPaths | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
}
function Get-TestVersion {
    $binary = Get-TestBinary
    if ($binary) { (Get-Item -LiteralPath $binary).VersionInfo.ProductVersion }
}
function Confirm-TestArchitecture {
    if (!$RequireArm64) { return }
    $reader = [IO.BinaryReader]::new([IO.File]::OpenRead((Get-TestBinary)))
    try {
        $reader.BaseStream.Position = 0x3c
        $reader.BaseStream.Position = $reader.ReadUInt32()
        if ($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -ne 0xaa64) {
            throw "栈渡 $(Get-TestVersion) does not have an ARM64 PE header."
        }
        Write-Host "栈渡 $(Get-TestVersion): ARM64 PE header verified."
    } finally {
        $reader.Dispose()
    }
}
function Close-TestProcess {
    foreach ($app in @(Get-TestProcess)) {
        if (!$app.CloseMainWindow() -or !$app.WaitForExit(3500)) {
            Stop-Process -Id $app.Id -ErrorAction SilentlyContinue
        }
    }
}
function Start-TestApp {
    Start-Process -FilePath (Get-TestBinary) -WorkingDirectory $install -WindowStyle Hidden -PassThru -RedirectStandardError (Join-Path $workspace 'app-stderr.log')
}

$listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
$listener.Start()
$port = ([Net.IPEndPoint]$listener.LocalEndpoint).Port
$listener.Stop()
$oldProfile = $env:WEBVIEW2_USER_DATA_FOLDER
$oldFlags = $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $workspace 'WebView2'
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=$port --remote-debugging-address=127.0.0.1"
$marker = [guid]::NewGuid().ToString('N')
$runnerPolicyRoot = 'HKLM:/Software/Policies/Microsoft/Edge/WebView2'
$runnerPolicies = @{
    AdditionalBrowserArguments = $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS
    UserDataFolder = $env:WEBVIEW2_USER_DATA_FOLDER
}
$createdPolicies = @()

try {
    if ($UseHostedRunnerWebView2Policy) {
        foreach ($policy in $runnerPolicies.GetEnumerator()) {
            $policyPath = Join-Path $runnerPolicyRoot $policy.Key
            if (!(Test-Path -LiteralPath $policyPath)) { New-Item -Path $policyPath -Force | Out-Null }
            foreach ($processName in $processNames) {
                $policyName = "$processName.exe"
                if ((Get-Item -LiteralPath $policyPath).GetValueNames() -contains $policyName) {
                    throw "$policyName already has a machine WebView2 $($policy.Key) policy."
                }
                New-ItemProperty -LiteralPath $policyPath -Name $policyName -Value $policy.Value -PropertyType String | Out-Null
                $createdPolicies += @{ Path = $policyPath; Name = $policyName }
            }
        }
    }
    $setup = Start-Process -FilePath $installer -ArgumentList '/S', "/D=$install" -WindowStyle Hidden -Wait -PassThru
    if ($setup.ExitCode -ne 0 -or (Get-TestVersion) -ne $Baseline) { throw 'The baseline installation failed.' }
    Confirm-TestArchitecture
    $app = Start-TestApp
    Write-Host "栈渡 PID: $($app.Id), runner session: $((Get-Process -Id $PID).SessionId), interactive: $([Environment]::UserInteractive)"
    if ($Ssh2Module) {
        & $Node (Join-Path $PSScriptRoot 'ota-credentials.mjs') $port $Baseline $Target $marker $Ssh2Module
    } else {
        & $Node (Join-Path $PSScriptRoot 'ota.mjs') update $port $Baseline $Target $marker
    }
    if ($LASTEXITCODE) {
        $app.Refresh()
        if ($app.HasExited) {
            Write-Host ('栈渡 exited with 0x{0:X8}.' -f $app.ExitCode)
        } else {
            Write-Host '栈渡 is still running.'
        }
        Get-Content -LiteralPath (Join-Path $workspace 'app-stderr.log') -Tail 30 | Write-Host
        Write-Host "栈渡 window: $($app.MainWindowHandle), isolated WebView2 profile: $(Test-Path -LiteralPath $env:WEBVIEW2_USER_DATA_FOLDER)"
        Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" |
            Select-Object ProcessId,ParentProcessId,@{Name='UsesTestProfile';Expression={$_.CommandLine.Contains($workspace)}},@{Name='HasDebugPort';Expression={$_.CommandLine.Contains("--remote-debugging-port=$port")}} |
            Format-Table | Out-Host
        throw 'Could not activate the built-in updater.'
    }

    $deadline = [DateTime]::UtcNow.AddMinutes(4)
    do {
        $installed = Get-TestVersion
        if ($installed -eq $Target) { break }
        Start-Sleep -Milliseconds 500
    } while ([DateTime]::UtcNow -lt $deadline)
    if ($installed -ne $Target) { throw "The test binary still reports version $installed." }
    if (@($binaryPaths | Where-Object { Test-Path -LiteralPath $_ }).Count -ne 1) {
        throw 'The upgrade must leave exactly one main executable.'
    }
    Confirm-TestArchitecture

    $deadline = [DateTime]::UtcNow.AddSeconds(12)
    do {
        try { $endpoint = Invoke-RestMethod "http://127.0.0.1:$port/json/list" -TimeoutSec 1 } catch { }
        if ($endpoint) { break }
        Start-Sleep -Milliseconds 350
    } while ([DateTime]::UtcNow -lt $deadline)
    if (!$endpoint) {
        Close-TestProcess
        Start-TestApp | Out-Null
    }
    & $Node (Join-Path $PSScriptRoot 'ota.mjs') verify $port $Baseline $Target $marker
    if ($LASTEXITCODE) { throw 'The upgraded application failed runtime verification.' }
} finally {
    foreach ($policy in $createdPolicies) { Remove-ItemProperty -LiteralPath $policy.Path -Name $policy.Name }
    Close-TestProcess
    $uninstaller = Join-Path $install 'uninstall.exe'
    if (Test-Path -LiteralPath $uninstaller) {
        $clean = Start-Process -FilePath $uninstaller -ArgumentList '/S' -WindowStyle Hidden -Wait -PassThru
        if ($clean.ExitCode -ne 0) { Write-Warning "The test uninstaller returned $($clean.ExitCode)." }
    }
    $env:WEBVIEW2_USER_DATA_FOLDER = $oldProfile
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = $oldFlags
    Write-Output "Test workspace: $workspace"
}

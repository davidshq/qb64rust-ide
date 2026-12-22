# Runs inside Windows Sandbox at logon (installer\sandbox\run.py, design D6 of installer-trial). Windows
# PowerShell 5.1, which every Windows has.
#   -Probe            writes C:\out\probe.txt and shuts down (task 1.2)
#   -Install          installs C:\in\qb64rust-ide-setup.exe, builds and runs hello.bas twice, starts the IDE from
#                     the Start menu and takes a picture of the screen, uninstalls, and writes
#                     C:\out\results.json and C:\out\screen.png
# Each ends by writing C:\out\done and shutting the sandbox down.
param([switch]$Probe, [switch]$Install)

$ErrorActionPreference = 'Continue'
$in = 'C:\in'
$out = 'C:\out'
$appId = '{B5049F03-FC81-40A4-B3A2-EC7A24872B90}_is1'

function Stop-Sandbox {
    # Marks the run done and shuts the sandbox down, which ends its window's session on the host.
    New-Item -ItemType File -Force "$out\done" | Out-Null
    shutdown /s /t 0
    exit
}

if ($Probe) {
    Set-Content -Path "$out\probe.txt" -Value (Get-Date -Format o)
    Stop-Sandbox
}

Start-Transcript -Path "$out\transcript.txt" | Out-Null
$r = [ordered]@{ errors = @() }

function Add-Error([string]$what) {
    # Records a failure in the results and the transcript, and goes on.
    Write-Host "error: $what"
    $script:r.errors += $what
}

function Get-Bytes([string]$folder) {
    # The total size of the files under $folder, or 0 when it does not exist.
    if (-not (Test-Path $folder)) { return 0 }
    $sum = (Get-ChildItem -LiteralPath $folder -Recurse -Force -File -ErrorAction SilentlyContinue |
        Measure-Object -Property Length -Sum).Sum
    if ($sum) { return [int64]$sum } else { return 0 }
}

function Measure-Seconds([scriptblock]$block) {
    # The seconds $block takes to run.
    $watch = [Diagnostics.Stopwatch]::StartNew()
    & $block
    return [math]::Round($watch.Elapsed.TotalSeconds, 1)
}

# 1. The silent install, timed.
$setup = "$in\qb64rust-ide-setup.exe"
$r.installer_bytes = (Get-Item $setup).Length
$installLog = "$out\install.log"
$exit = $null
$r.install_seconds = Measure-Seconds {
    $p = Start-Process -FilePath $setup -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$installLog`"" -Wait -PassThru
    $script:exit = $p.ExitCode
}
$r.install_exit = $exit
if (Test-Path $installLog) {
    $r.install_mode = (Select-String -Path $installLog -Pattern 'Administrative install mode|Run process|Process exit code' |
        ForEach-Object { $_.Line.Trim() })
}
$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$appId"
$entry = Get-ItemProperty -Path $key -ErrorAction SilentlyContinue
if (-not $entry) {
    Add-Error "no uninstall entry under HKCU: the install failed or went elsewhere"
    $r | ConvertTo-Json -Depth 4 | Set-Content "$out\results.json"
    Stop-Transcript | Out-Null
    Stop-Sandbox
}
$app = $entry.InstallLocation.TrimEnd('\')
$r.install_folder = $app
$r.uninstall_entry = "HKCU"

# 2. The disk it uses.
$shared = Join-Path $env:LOCALAPPDATA 'qb64rust'
$r.app_bytes = Get-Bytes $app
$r.app_toolchain_bytes = Get-Bytes "$app\toolchain"
$r.shared_toolchain_bytes = Get-Bytes "$shared\toolchain"

# 3. Two builds of hello.bas with the installed compiler, as the IDE's Run does, and the program run.
$compiler = "$app\qb64rust\qb64rust.exe"
if (Test-Path "$app\toolchain") { $env:QB64RUST_TOOLCHAIN_ROOT = "$app\toolchain" }
$work = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'hello'
New-Item -ItemType Directory -Force $work | Out-Null
Copy-Item "$in\hello.bas" "$work\hello.bas"
$builds = @()
$buildLimit = 300
foreach ($n in 1, 2) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath $compiler -ArgumentList 'hello.bas', '-o', 'hello.exe' -WorkingDirectory $work `
        -RedirectStandardOutput "$out\build$n.txt" -RedirectStandardError "$out\build$n-err.txt" -NoNewWindow -PassThru
    # Reading the handle now keeps ExitCode readable after the process ends (a quirk of Start-Process -PassThru).
    $null = $p.Handle
    if ($p.WaitForExit($buildLimit * 1000)) {
        $code = $p.ExitCode
    } else {
        # A build past its limit: record what is still running and how much CPU each has used, then stop them.
        $code = 'timeout'
        $tree = Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -like "$app\*" } | ForEach-Object {
            $proc = Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue
            $tail = ($_.CommandLine -split ' ' | Select-Object -Last 2) -join ' '
            "{0} cpu={1:N1}s {2}" -f $_.Name, $proc.CPU, $tail
        }
        $r["build${n}_running_at_limit"] = @($tree)
        Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -like "$app\*" } |
            ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    }
    $builds += [ordered]@{ seconds = [math]::Round($watch.Elapsed.TotalSeconds, 1); exit = $code }
    if ($code -ne 0) { Add-Error "build $n ended with $code (build$n.txt)" }
}
$r.builds = $builds
Remove-Item Env:\QB64RUST_TOOLCHAIN_ROOT -ErrorAction SilentlyContinue
$r.libqb_build_written = Test-Path "$app\qb64rust\libqb\build"
if (Test-Path "$work\hello.exe") {
    # An empty input, so that "Press any key to continue" ends at once, and a limit in case it does not.
    New-Item -ItemType File -Force "$work\empty.txt" | Out-Null
    $hello = Start-Process -FilePath "$work\hello.exe" -WorkingDirectory $work -NoNewWindow -PassThru `
        -RedirectStandardInput "$work\empty.txt" -RedirectStandardOutput "$out\hello.txt"
    if ($hello.WaitForExit(30000)) {
        $r.hello_output = (Get-Content -Raw "$out\hello.txt").Trim()
    } else {
        Stop-Process -Id $hello.Id -Force -ErrorAction SilentlyContinue
        Add-Error "hello.exe did not end within 30 s"
    }
}

# 4. The IDE from its Start menu entry, and a picture of the screen.
$programs = [Environment]::GetFolderPath('Programs')
$shortcut = Join-Path $programs 'QB64Rust IDE.lnk'
$r.shortcut = Test-Path $shortcut
if ($r.shortcut) {
    $started = [Diagnostics.Stopwatch]::StartNew()
    Start-Process -FilePath $shortcut
    $ide = $null
    while ($started.Elapsed.TotalSeconds -lt 60) {
        $ide = Get-Process -Name 'qb64rust-ide' -ErrorAction SilentlyContinue |
            Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
        if ($ide) { break }
        Start-Sleep -Milliseconds 200
    }
    if ($ide) {
        $r.window_seconds = [math]::Round($started.Elapsed.TotalSeconds, 1)
        $r.window_title = $ide.MainWindowTitle
        Start-Sleep -Seconds 8
        $r.ide_still_running = -not $ide.HasExited
        $r.server_running = [bool](Get-Process -Name 'qb64rust' -ErrorAction SilentlyContinue)
    } else {
        Add-Error "the IDE showed no window within 60 s"
        $r.ide_still_running = [bool](Get-Process -Name 'qb64rust-ide' -ErrorAction SilentlyContinue)
    }
    try {
        Add-Type -AssemblyName System.Windows.Forms, System.Drawing
        $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
        $bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
        $bitmap.Save("$out\screen.png", [System.Drawing.Imaging.ImageFormat]::Png)
    } catch {
        Add-Error "no picture of the screen: $_"
    }
    Get-Process -Name 'qb64rust-ide', 'qb64rust' -ErrorAction SilentlyContinue | Stop-Process -Force
    Start-Sleep -Seconds 2
} else {
    Add-Error "no Start menu entry at $shortcut"
}

# 5. The silent uninstall, and what is left.
$uninstaller = $entry.UninstallString.Trim('"')
$r.uninstall_seconds = Measure-Seconds {
    Start-Process -FilePath $uninstaller -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART' -Wait
    # The uninstaller runs a copy of itself from the temporary folder; wait for the folder to go.
    $limit = [Diagnostics.Stopwatch]::StartNew()
    while ((Test-Path $app) -and $limit.Elapsed.TotalSeconds -lt 120) { Start-Sleep -Milliseconds 500 }
}
$left = [ordered]@{}
$left.app_folder = Test-Path $app
if ($left.app_folder) {
    $left.app_items = @(Get-ChildItem -LiteralPath $app -Recurse -Force | ForEach-Object { $_.FullName.Substring($app.Length) })
}
$left.shortcut = Test-Path $shortcut
$left.uninstall_entry = [bool](Get-ItemProperty -Path $key -ErrorAction SilentlyContinue)
$left.shared_folder_items = @(Get-ChildItem -LiteralPath $shared -Force -ErrorAction SilentlyContinue | ForEach-Object { $_.Name })
$left.shared_bytes = Get-Bytes $shared
$left.program_kept = Test-Path "$work\hello.bas"
$r.left_after_uninstall = $left

$r | ConvertTo-Json -Depth 4 | Set-Content "$out\results.json"
Stop-Transcript | Out-Null
Stop-Sandbox

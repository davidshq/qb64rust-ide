# Runs inside Windows Sandbox at logon, started by installer\sandbox\run.py (design D12 of windows-installer). Windows
# PowerShell 5.1, which every Windows has.
#   -Run probe     writes C:\out\probe.txt
#   -Run install   install, two builds, --check, the IDE with F5 and the tutorial, uninstall; then a user who is not an
#                  administrator
#   -Run upgrade   over the trial's installer, over itself with unsaved text, and again after an uninstall, each time with
#                  the IDE open
#   -Run folder    the folders that are refused, and one with a space
#   -Run files     .bas files: the box, double clicks, and the uninstall
# C:\in holds this file, window.ps1, hello.bas, setup.exe (the installer to try, of version -Version) and, for upgrade,
# earlier.exe. Each run but the probe writes C:\out\results.json: what it measured, each check by its name, and the
# errors. It is written after each check, so that a run that hangs has it too. All end by writing C:\out\done and
# shutting the sandbox down.
param([string]$Run, [string]$Version)

$ErrorActionPreference = 'Continue'
$in = 'C:\in'
$out = 'C:\out'
$setup = "$in\setup.exe"
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{B5049F03-FC81-40A4-B3A2-EC7A24872B90}_is1'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'QB64Rust IDE.lnk'
$data = Join-Path $env:LOCALAPPDATA 'qb64rust-ide'
$work = Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'hello'

function Stop-Sandbox {
    # Marks the run done and shuts the sandbox down, which ends its window's session on the host.
    New-Item -ItemType File -Force "$out\done" | Out-Null
    shutdown /s /t 0
    exit
}

if ($Run -eq 'probe') {
    Set-Content -Path "$out\probe.txt" -Value (Get-Date -Format o)
    Stop-Sandbox
}

Start-Transcript -Path "$out\transcript.txt" | Out-Null
$r = [ordered]@{ run = $Run; checks = [ordered]@{}; errors = @() }

function Save-Results {
    # Writes the results so far. Under another name first, so that a sandbox closed meanwhile leaves a whole file.
    $script:r | ConvertTo-Json -Depth 5 | Set-Content -Encoding UTF8 "$out\results.tmp"
    Move-Item -Force "$out\results.tmp" "$out\results.json"
}

function Add-Error([string]$what) {
    # Records a failure in the results and the transcript, and goes on.
    Write-Host "error: $what"
    $script:r.errors += $what
    Save-Results
}

function Test-That([string]$what, $holds) {
    # Records whether something that must hold does. One checked twice must hold each time.
    $script:r.checks[$what] = [bool]$holds -and ($script:r.checks[$what] -ne $false)
    if ($holds) { Write-Host "ok: $what"; Save-Results } else { Add-Error "not so: $what" }
}

function Get-Bytes([string]$folder) {
    # The total size of the files under $folder, or 0 when it does not exist.
    if (-not (Test-Path -LiteralPath $folder)) { return 0 }
    $sum = (Get-ChildItem -LiteralPath $folder -Recurse -Force -File -ErrorAction SilentlyContinue |
        Measure-Object -Property Length -Sum).Sum
    if ($sum) { return [int64]$sum } else { return 0 }
}

function Wait-Program($process, [int]$seconds) {
    # The exit code of a process started with -PassThru, or 'timeout' after stopping it.
    # Reading the handle now keeps ExitCode readable after the process ends (a quirk of Start-Process -PassThru).
    $null = $process.Handle
    if ($process.WaitForExit($seconds * 1000)) { return $process.ExitCode }
    Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
    return 'timeout'
}

# ---- Install, build, uninstall

function Install-Ide([string]$name, [string]$file, [string[]]$more = @()) {
    # Runs an installer silently, with its log in $name.log. Returns its exit code and seconds, also kept in the results.
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $arguments = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$out\$name.log`"") + $more
    $code = Wait-Program (Start-Process -FilePath $file -ArgumentList $arguments -PassThru) 600
    $result = [ordered]@{ exit = $code; seconds = [math]::Round($watch.Elapsed.TotalSeconds, 1) }
    $script:r[$name] = $result
    return $result
}

function Get-Entry {
    # The IDE's entry in the list of installed programs, or nothing.
    Get-ItemProperty -Path $key -ErrorAction SilentlyContinue
}

function Get-App {
    # The folder the IDE is installed in. Without one the run cannot go on.
    $entry = Get-Entry
    if (-not $entry) { throw 'no uninstall entry under HKCU: the install failed or went elsewhere' }
    return $entry.InstallLocation.TrimEnd('\')
}

function Build-Program([string]$name, [string]$app, [string]$folder = $work) {
    # Builds hello.bas in $folder with the installed compiler, as the IDE's Run does, and runs it. Its output is in
    # $name.txt.
    New-Item -ItemType Directory -Force $folder | Out-Null
    Copy-Item "$in\hello.bas" "$folder\hello.bas"
    Remove-Item "$folder\hello.exe" -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath "$app\toolchain") { $env:QB64RUST_TOOLCHAIN_ROOT = "$app\toolchain" }
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath "$app\qb64rust\qb64rust.exe" -ArgumentList 'hello.bas', '-o', 'hello.exe' `
        -WorkingDirectory $folder -RedirectStandardOutput "$out\$name.txt" -RedirectStandardError "$out\$name-err.txt" `
        -NoNewWindow -PassThru
    $null = $p.Handle
    if ($p.WaitForExit(300000)) {
        $code = $p.ExitCode
    } else {
        # A build past its limit: record what is still running and how much CPU each has used, then stop them.
        $code = 'timeout'
        $tree = @(Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -like "$app\*" })
        $script:r["${name}_running_at_limit"] = @($tree | ForEach-Object {
            $proc = Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue
            $tail = ($_.CommandLine -split ' ' | Select-Object -Last 2) -join ' '
            "{0} cpu={1:N1}s {2}" -f $_.Name, $proc.CPU, $tail
        })
        $tree | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    }
    Remove-Item Env:\QB64RUST_TOOLCHAIN_ROOT -ErrorAction SilentlyContinue
    $script:r[$name] = [ordered]@{ exit = $code; seconds = [math]::Round($watch.Elapsed.TotalSeconds, 1) }
    $said = ''
    if (Test-Path "$folder\hello.exe") {
        # An empty input, so that "Press any key to continue" ends at once, and a limit in case it does not.
        New-Item -ItemType File -Force "$folder\empty.txt" | Out-Null
        $hello = Start-Process -FilePath "$folder\hello.exe" -WorkingDirectory $folder -NoNewWindow -PassThru `
            -RedirectStandardInput "$folder\empty.txt" -RedirectStandardOutput "$folder\said.txt"
        $null = Wait-Program $hello 30
        $said = "$(Get-Content -Raw "$folder\said.txt")"
    }
    Test-That "$name builds hello.bas, and it prints Hello, world!" (($code -eq 0) -and ($said -match 'Hello, world!'))
}

function Test-Installation([string]$name, [string]$app) {
    # The IDE's own check of the installation, with its report in $name.txt.
    $p = Start-Process -FilePath "$app\qb64rust-ide.exe" -ArgumentList '--check', "$out\$name.txt" -PassThru
    Test-That "${name}: --check finds that all works" ((Wait-Program $p 400) -eq 0)
}

function Uninstall-Ide([string]$name) {
    # Uninstalls silently, and records the seconds and what is left.
    $entry = Get-Entry
    $app = Get-App
    $watch = [Diagnostics.Stopwatch]::StartNew()
    Start-Process -FilePath $entry.UninstallString.Trim('"') -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=`"$out\$name.log`""
    # The uninstaller runs a copy of itself from the temporary folder. It has ended when none has run for two seconds.
    $quiet = [Diagnostics.Stopwatch]::StartNew()
    $ended = Wait-Until 180 {
        if (Get-Process | Where-Object { $_.Name -match '^(_iu|_unins|unins)' }) { $quiet.Restart() }
        $quiet.Elapsed.TotalSeconds -ge 2
    }
    if (-not $ended) { Add-Error "${name}: the uninstaller still runs after 180 s" }
    $left = [ordered]@{ seconds = [math]::Round($watch.Elapsed.TotalSeconds - 2, 1) }
    $left.app_folder = Test-Path -LiteralPath $app
    if ($left.app_folder) {
        $left.app_items = @(Get-ChildItem -LiteralPath $app -Recurse -Force |
            Select-Object -First 100 | ForEach-Object { $_.FullName.Substring($app.Length) })
    }
    $left.shortcut = Test-Path $shortcut
    $left.uninstall_entry = [bool](Get-Entry)
    $script:r[$name] = $left
    return $left
}

# ---- The IDE's window

function Get-Ide {
    # The running IDEs that show a window.
    @(Get-Process -Name 'qb64rust-ide' -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 })
}

function Wait-Ide([string]$program, [int]$seconds = 60) {
    # The IDE that has $program in front, by its window's title, or an error that ends the run.
    if (-not (Wait-Until $seconds { Get-Ide | Where-Object { $_.MainWindowTitle -eq "$program - QB64Rust IDE" } })) {
        Save-Picture "no-$program"
        throw "no IDE showed $program within $seconds s; the titles are: $((Get-Ide | ForEach-Object { $_.MainWindowTitle }) -join ', ')"
    }
    return Get-Ide | Where-Object { $_.MainWindowTitle -eq "$program - QB64Rust IDE" } | Select-Object -First 1
}

function Close-Ide {
    # Closes each IDE as its close button does.
    Get-Ide | ForEach-Object { $null = $_.CloseMainWindow() }
    Test-That 'the IDE and its language server end when its window closes' (Wait-Until 20 {
        -not (Get-Process -Name 'qb64rust-ide', 'qb64rust' -ErrorAction SilentlyContinue)
    })
    Get-Process -Name 'qb64rust-ide', 'qb64rust' -ErrorAction SilentlyContinue | Stop-Process -Force
}

function New-Program([string]$name, [string]$text) {
    # Writes a program into the work folder and returns its path.
    New-Item -ItemType Directory -Force $work | Out-Null
    [IO.File]::WriteAllText("$work\$name", $text)
    return "$work\$name"
}

function Get-OpenFiles {
    # The names of the files open in all sessions, each as often as it is open.
    @(Get-ChildItem "$data\sessions\*\session.json" -ErrorAction SilentlyContinue | ForEach-Object {
        try { (Get-Content -Raw -Encoding UTF8 $_.FullName | ConvertFrom-Json).tabs } catch { }
    } | Where-Object { $_.named } | ForEach-Object { Split-Path -Leaf $_.path })
}

# ---- The runs

function Invoke-Install {
    # What the trial measured, then the installed IDE itself, then a user who is not an administrator.
    $r.installer_bytes = (Get-Item $setup).Length
    $null = Install-Ide 'install' $setup
    Test-That 'the install ends with 0' ($r.install.exit -eq 0)
    $r.install_mode = @(Select-String -Path "$out\install.log" -Pattern 'Administrative install mode' | ForEach-Object { $_.Line.Trim() })
    $app = Get-App
    $r.install_folder = $app
    Test-That "the list of installed programs shows $Version" ((Get-Entry).DisplayVersion -eq $Version)
    Test-That 'the licenses are installed' ((Test-Path "$app\LICENSE.txt") -and (Test-Path "$app\THIRD-PARTY-NOTICES.txt"))
    $r.app_bytes = Get-Bytes $app
    $r.app_toolchain_bytes = Get-Bytes "$app\toolchain"
    Build-Program 'build1' $app
    Build-Program 'build2' $app
    Test-Installation 'check' $app

    $watch = [Diagnostics.Stopwatch]::StartNew()
    Start-Process -FilePath $shortcut
    $null = Wait-Ide 'Untitled'
    $r.window_seconds = [math]::Round($watch.Elapsed.TotalSeconds, 1)
    Start-Sleep -Seconds 8
    Test-That 'the language server runs' (Get-Process -Name 'qb64rust' -ErrorAction SilentlyContinue)
    Save-Picture 'started'

    # F5: the program writes a file, which shows that it was built and run.
    $program = New-Program 'mark.bas' "`$CONSOLE:ONLY`r`nOPEN `"$work\ran.txt`" FOR OUTPUT AS #1`r`nPRINT #1, `"ran`"`r`nCLOSE #1`r`nPRINT `"Run by F5`"`r`nSYSTEM`r`n"
    Start-Process -FilePath "$app\qb64rust-ide.exe" -ArgumentList "`"$program`""
    $window = (Wait-Ide 'mark.bas').MainWindowHandle
    Start-Sleep -Seconds 2
    Send-Keys $window 'F5'
    Test-That 'F5 builds and runs the program in front' (Wait-Until 120 { Test-Path "$work\ran.txt" })
    Start-Sleep -Seconds 3
    Save-Picture 'f5'

    # Help, Tutorial: a click on File, Left to the last menu, and Down to its fifth command (src\menus.rs).
    if (-not [Desktop]::ToFront($window)) { throw 'the IDE did not come to the front' }
    $null = [Desktop]::ClickIn($window, 20, 14)
    Start-Sleep -Milliseconds 500
    Send-Keys $window 'Left'
    Start-Sleep -Milliseconds 500
    Send-Keys $window 'Down', 'Down', 'Down', 'Down', 'Down'
    Save-Picture 'help-menu'
    Send-Keys $window 'Enter'
    Start-Sleep -Seconds 3
    Save-Picture 'tutorial'
    Close-Ide

    $left = Uninstall-Ide 'uninstall'
    Test-That 'the uninstall leaves nothing of the IDE' (-not ($left.app_folder -or $left.shortcut -or $left.uninstall_entry))
    Test-That 'the uninstall leaves the program' (Test-Path "$work\hello.bas")
    Test-PlainUser
}

function Test-PlainUser {
    # Installs and checks as a new user who is not an administrator. No prompt can be answered here, so one is a timeout.
    $password = ConvertTo-SecureString "Aa1!$([guid]::NewGuid())" -AsPlainText -Force
    $null = New-LocalUser -Name 'plain' -Password $password
    Add-LocalGroupMember -SID 'S-1-5-32-545' -Member 'plain'
    $credential = New-Object System.Management.Automation.PSCredential "$env:COMPUTERNAME\plain", $password
    # A folder both can use: C:\out is this user's.
    $shared = 'C:\Users\Public\plain'
    New-Item -ItemType Directory -Force $shared | Out-Null
    $null = icacls $shared /grant 'plain:(OI)(CI)F'
    Copy-Item $setup "$shared\setup.exe"
    $as = @{ Credential = $credential; WorkingDirectory = $shared; LoadUserProfile = $true; PassThru = $true }
    $p = Start-Process @as -FilePath "$shared\setup.exe" -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/LOG=$shared\plain-install.log"
    $code = Wait-Program $p 600
    Test-That 'a user who is not an administrator can install' ($code -eq 0)
    $app = 'C:\Users\plain\AppData\Local\Programs\QB64RustIDE'
    Test-That 'it goes into the folder of that user' (Test-Path "$app\qb64rust-ide.exe")
    if (Test-Path "$app\qb64rust-ide.exe") {
        $p = Start-Process @as -FilePath "$app\qb64rust-ide.exe" -ArgumentList '--check', "$shared\plain-check.txt"
        Test-That 'all works for that user' ((Wait-Program $p 400) -eq 0)
    }
    Copy-Item "$shared\plain-*" $out
}

function Invoke-Upgrade {
    # Three installs over a running IDE: over the trial's, over itself with unsaved text, and after an uninstall.
    $null = Install-Ide 'earlier' "$in\earlier.exe"
    $app = Get-App
    Build-Program 'earlier-build' $app
    Set-Content "$app\toolchain\old.txt" 'a file that a newer toolchain does not have'
    Start-Process -FilePath $shortcut
    if (-not (Wait-Until 60 { Get-Ide })) { Add-Error 'the earlier IDE showed no window' }
    Start-Sleep -Seconds 5
    $null = Install-Ide 'over-earlier' $setup
    Test-That 'the install over the earlier version ends with 0' ($r.'over-earlier'.exit -eq 0)
    Test-That 'the running IDE was closed' (-not (Get-Process -Name 'qb64rust-ide', 'qb64rust' -ErrorAction SilentlyContinue))
    Test-That 'it stays in the same folder' ((Get-App) -eq $app)
    Test-That "the list of installed programs shows $Version" ((Get-Entry).DisplayVersion -eq $Version)
    Test-That 'the toolchain was replaced whole' (-not (Test-Path "$app\toolchain\old.txt"))
    Build-Program 'upgraded-build' $app
    Test-Installation 'upgraded-check' $app

    # The trial's IDE kept no unsaved text, so this is seen with the new installer over itself.
    $program = New-Program 'kept.bas' "REM the text`r`n"
    Start-Process -FilePath "$app\qb64rust-ide.exe" -ArgumentList "`"$program`""
    $window = (Wait-Ide 'kept.bas').MainWindowHandle
    Start-Sleep -Seconds 5
    Send-Keys $window 'k', 'e', 'p', 't'
    $isKept = { Select-String -Path "$data\sessions\*\unsaved\*.bas" -Pattern 'keptREM' -Quiet -ErrorAction SilentlyContinue }
    Test-That 'the typed text is kept as unsaved' (Wait-Until 15 $isKept)
    Save-Picture 'unsaved'
    $null = Install-Ide 'over-itself' $setup
    Test-That 'the install over itself ends with 0' ($r.'over-itself'.exit -eq 0)
    Test-That 'the IDE with unsaved text was closed' (-not (Get-Process -Name 'qb64rust-ide', 'qb64rust' -ErrorAction SilentlyContinue))
    Test-That 'the file on the disk was not changed' ((Get-Content -Raw $program) -eq "REM the text`r`n")
    Start-Process -FilePath $shortcut
    $window = (Wait-Ide 'kept.bas').MainWindowHandle
    Start-Sleep -Seconds 5
    Save-Picture 'unsaved-again'
    # Saving shows that the text is in the window, not only in the IDE's data.
    Send-Keys $window 'Ctrl+s'
    Test-That 'the unsaved text is back in the window' (Wait-Until 10 { (Get-Content -Raw $program) -match 'keptREM' })

    # The IDE stays open. What the uninstall leaves is recorded and is no error; that it installs again is the check.
    $null = Uninstall-Ide 'uninstall-open'
    $r.running_after_uninstall = @(Get-Process -Name 'qb64rust-ide', 'qb64rust' -ErrorAction SilentlyContinue | ForEach-Object { $_.Name })
    Save-Picture 'uninstalled-open'
    $null = Install-Ide 'again' $setup
    Test-That 'it installs again after an uninstall with the IDE open' ($r.again.exit -eq 0)
    Test-That 'it installs into the same folder again' ((Get-App) -eq $app)
    Build-Program 'again-build' $app
}

function Invoke-Folder {
    # First the refusals, with nothing installed, then a folder with a space.
    $mine = 'C:\Projects\guide\mine.txt'
    New-Item -ItemType Directory -Force (Split-Path $mine) | Out-Null
    Set-Content $mine 'mine'
    $null = Install-Ide 'ampersand' $setup '/DIR="C:\Tom & Ann\IDE"'
    Test-That 'a folder with & is refused' (($r.ampersand.exit -ne 0) -and ($r.ampersand.exit -ne 'timeout'))
    Test-That 'nothing is made there' (-not (Test-Path 'C:\Tom & Ann'))
    $null = Install-Ide 'projects' $setup '/DIR="C:\Projects"'
    Test-That 'a folder with other files is refused' (($r.projects.exit -ne 0) -and ($r.projects.exit -ne 'timeout'))
    $files = @(Get-ChildItem 'C:\Projects' -Recurse -File | ForEach-Object { $_.FullName })
    Test-That 'the files there are as they were' (("$files" -eq $mine) -and ((Get-Content $mine) -eq 'mine'))
    Test-That 'neither counts as installed' (-not (Get-Entry))

    # The same on the page for the folder. Its message is for a person to read, in the pictures.
    $wizard = Start-Process -FilePath $setup -ArgumentList '/SP-', '/DIR="C:\Projects"' -PassThru
    $page = { Get-Process -Name 'setup*' | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1 }
    if (Wait-Until 60 $page) {
        Start-Sleep -Seconds 2
        Save-Picture 'folder-page'
        Send-Keys (& $page).MainWindowHandle 'Enter'
        Start-Sleep -Seconds 2
        Save-Picture 'folder-refused'
    } else {
        Add-Error 'the installer showed no window'
    }
    Get-Process -Name 'setup*' -ErrorAction SilentlyContinue | Stop-Process -Force
    $null = Wait-Program $wizard 10

    $spaced = 'C:\Tools\QB64Rust IDE'
    $null = Install-Ide 'space' $setup "/DIR=`"$spaced`""
    Test-That 'a folder with a space is taken' (($r.space.exit -eq 0) -and ((Get-App) -eq $spaced))
    Build-Program 'space-build' $spaced
    Test-Installation 'space-check' $spaced
    $null = Install-Ide 'space-again' $setup
    Test-That 'a later install goes over it with no folder named' (($r.'space-again'.exit -eq 0) -and ((Get-App) -eq $spaced))
    $left = Uninstall-Ide 'space-uninstall'
    Test-That 'the uninstall leaves nothing there' (-not $left.app_folder)
}

function Get-Opener {
    # What .bas files of this user name as their type, or nothing.
    (Get-ItemProperty 'HKCU:\Software\Classes\.bas' -ErrorAction SilentlyContinue).'(default)'
}

function Test-Listed {
    # Whether the IDE is offered under "Open with".
    $with = Get-Item 'HKCU:\Software\Classes\.bas\OpenWithProgids' -ErrorAction SilentlyContinue
    return [bool]($with -and ($with.GetValueNames() -contains 'QB64RustIDE.bas'))
}

function Open-Files([int[]]$numbers) {
    # Selects these programs in an Explorer window of the work folder and presses Enter, as a user does. Started from
    # here instead, the IDE might not get the right to come to the front.
    $shell = New-Object -ComObject Shell.Application
    $find = { $shell.Windows() | Where-Object { $_.Document.Folder.Self.Path -eq $work } | Select-Object -First 1 }
    if (-not (& $find)) { Start-Process explorer.exe "`"$work`"" }
    if (-not (Wait-Until 30 $find)) { throw "Explorer showed no window of $work" }
    Start-Sleep -Seconds 1
    $explorer = & $find
    # 1 selects, 4 takes the selection off the others, 8 scrolls to it and 16 gives it the focus (SelectItem).
    $how = 1 + 4 + 8 + 16
    foreach ($n in $numbers) {
        $explorer.Document.SelectItem($explorer.Document.Folder.ParseName("p$n.bas"), $how)
        $how = 1
    }
    Send-Keys ([IntPtr]$explorer.HWND) 'Enter'
}

function Invoke-Files {
    # Another program opens .bas files first.
    $classes = 'HKCU:\Software\Classes'
    New-Item -Force "$classes\OtherBasic\shell\open\command" -Value 'notepad.exe "%1"' | Out-Null
    New-Item -Force "$classes\.bas" -Value 'OtherBasic' | Out-Null
    $null = Install-Ide 'unticked' $setup
    Test-That 'without the box the other program still opens .bas files' ((Get-Opener) -eq 'OtherBasic')
    Test-That 'the IDE is under "Open with"' (Test-Listed)
    $null = Install-Ide 'ticked' $setup '/TASKS="openbas"'
    Test-That 'with the box the IDE opens .bas files' ((Get-Opener) -eq 'QB64RustIDE.bas')

    foreach ($n in 1..8) { $null = New-Program "p$n.bas" "PRINT $n`r`n" }
    function Test-Opened([string]$what, [int[]]$numbers) {
        # Whether each program is open once and one IDE runs. The session is written some seconds after a change.
        $holds = Wait-Until 20 {
            $open = Get-OpenFiles
            -not ($numbers | Where-Object { $n = $_; @($open | Where-Object { $_ -eq "p$n.bas" }).Count -ne 1 })
        }
        $script:r["$what, open"] = Get-OpenFiles
        Test-That "${what}: each has one tab" $holds
        Test-That "${what}: one IDE runs" (@(Get-Process -Name 'qb64rust-ide').Count -eq 1)
    }
    Open-Files 1
    Start-Sleep -Seconds 5
    # Windows may ask here which program to use (design D5, "Not checked").
    Save-Picture 'first-double-click'
    $null = Wait-Ide 'p1.bas'
    Test-Opened 'a double click with the IDE closed' 1

    # Explorer is in front now, so the IDE has to come forward.
    Open-Files 2
    $ide = Wait-Ide 'p2.bas' 15
    Test-That 'its window comes to the front' (Wait-Until 5 { [Desktop]::GetForegroundWindow() -eq $ide.MainWindowHandle })
    Save-Picture 'second-double-click'
    Test-Opened 'a double click with the IDE open' 1, 2

    Open-Files 3, 4, 5
    Start-Sleep -Seconds 5
    Test-Opened 'three at once with the IDE open' 1, 2, 3, 4, 5
    Save-Picture 'three-at-once'
    Close-Ide
    Open-Files 6, 7, 8
    Start-Sleep -Seconds 8
    Test-Opened 'three at once with the IDE closed' 6, 7, 8

    Start-Process -FilePath $shortcut
    Test-That 'the Start menu opens a second window' (Wait-Until 30 { (Get-Ide).Count -eq 2 })
    Close-Ide

    $null = Uninstall-Ide 'uninstall'
    Test-That 'after the uninstall the other program opens .bas files again' ((Get-Opener) -eq 'OtherBasic')
    Test-That 'the IDE is no longer under "Open with"' (-not (Test-Listed))
    Test-That "the IDE's type is gone" (-not (Test-Path "$classes\QB64RustIDE.bas"))
}

try {
    . "$in\window.ps1"
    switch ($Run) {
        'install' { Invoke-Install }
        'upgrade' { Invoke-Upgrade }
        'folder' { Invoke-Folder }
        'files' { Invoke-Files }
        default { throw "unknown run $Run" }
    }
} catch {
    Add-Error "the run ended early: $_ ($($_.InvocationInfo.PositionMessage))"
    if (Get-Command Save-Picture -ErrorAction SilentlyContinue) { Save-Picture 'ended-early' }
}
Save-Results
Stop-Transcript | Out-Null
Stop-Sandbox

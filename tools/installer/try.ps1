# Installs, starts and removes Gyre for real, once with the setup and once with the MSI. For GitHub's machines:
# the MSI wants admin rights. -NoMsi leaves that part out.
param([string]$Folder, [string]$Cpu = "x64", [string]$Version, [switch]$NoMsi)
$ErrorActionPreference = "Stop"
$env:GYRE_WARP = "1" # there is no graphics card
$Folder = (Resolve-Path $Folder).Path

function Test-That([string]$what, [bool]$ok) {
    if (-not $ok) {
        # what Gyre itself wrote down about it
        Get-ChildItem "$env:APPDATA\Gyre*" -Recurse -Filter problems.txt -ErrorAction SilentlyContinue | Get-Content -Tail 20 | Write-Host
        throw "NOT: $what"
    }
    Write-Host "ok  $what"
}
function Invoke-Program([string]$exe, [string[]]$with, [int]$seconds = 60) {
    $p = Start-Process $exe -ArgumentList $with -PassThru
    $null = $p.Handle # without this the exit code gets lost
    if (-not $p.WaitForExit($seconds * 1000)) { $p.Kill(); throw "$exe $with does not end" }
    $p.ExitCode
}
function Get-Running([string]$exe) { @(Get-Process gyre -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe }) }
function Test-Version([string]$exe) {
    $how = New-Object Diagnostics.ProcessStartInfo $exe, "--version"
    $how.UseShellExecute = $false
    $how.RedirectStandardOutput = $true
    $p = [Diagnostics.Process]::Start($how)
    $said = $p.StandardOutput.ReadToEnd().Trim()
    $p.WaitForExit()
    Test-That "it says Gyre $Version" ($said -eq "Gyre $Version")
}

$list = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Gyre"
$run = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
$menu = "Registry::HKEY_CURRENT_USER\Software\Classes\*\shell\Gyre"
$start = Join-Path ([Environment]::GetFolderPath("Programs")) "Gyre.lnk"
$desktop = Join-Path ([Environment]::GetFolderPath("Desktop")) "Gyre.lnk"

Write-Host "--- the setup"
$work = Join-Path ([IO.Path]::GetTempPath()) "gyre-try-$PID"
$to = "$work\Gyre"
$exe = "$to\gyre.exe"
$null = New-Item -ItemType Directory $work
$setup = "$work\Gyre-Setup-$Cpu.exe"
Copy-Item "$Folder\$Cpu\gyre.exe" $setup
Test-That "a wish it does not know stops it" ((Invoke-Program $setup "/S", "/FORMAT") -eq 1)
Test-That "nothing was installed by that" (-not (Test-Path $exe))
Test-That "it installs" ((Invoke-Program $setup "/S", "/DIR=$to", "/DESKTOP") -eq 0)
Test-Version $exe
Test-That "Windows lists it" ((Get-ItemProperty $list).DisplayVersion -eq $Version)
Test-That "it starts with Windows" ((Get-ItemProperty $run).Gyre -like "*$exe*")
Test-That "it is in the right click menu" (Test-Path -LiteralPath $menu)
Test-That "it is in the Start menu and on the desktop" ((Test-Path $start) -and (Test-Path $desktop))
Start-Sleep 6
Test-That "it runs" ((Get-Running $exe).Count -eq 1)
Test-That "it installs over itself while it runs" ((Invoke-Program $setup "/S", "/DIR=$to", "/NOSTART") -eq 0)
Test-That "and no longer starts with Windows" (-not (Get-ItemProperty $run).Gyre)
Test-That "but keeps its place on the desktop" (Test-Path $desktop)
Start-Sleep 6
Test-That "it runs again" ((Get-Running $exe).Count -eq 1)
$held = [IO.File]::Open($exe, "Open", "Read", "Read") # as a virus scanner does
$p = Start-Process $setup -ArgumentList "/S", "/DIR=$to", "/NOSTART" -PassThru
$null = $p.Handle
Start-Sleep 1
$held.Close()
Test-That "it waits for a virus scanner" ($p.WaitForExit(60000) -and $p.ExitCode -eq 0)
Test-Version $exe
Start-Sleep 6
Test-That "it still runs" ((Get-Running $exe).Count -eq 1)
$code = Invoke-Program $exe "--uninstall", "/S"
Test-That "it removes itself" ($code -eq 0)
Test-That "nothing is left" (-not ((Test-Path $to) -or (Test-Path $list) -or (Test-Path -LiteralPath $menu) -or (Test-Path $start) -or (Test-Path $desktop)))
Test-That "and nothing runs" ((Get-Process gyre -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$to*" }).Count -eq 0)
Remove-Item -Recurse -Force $work

if ($NoMsi) { return }
Write-Host "--- the MSI"
$msi = "$Folder\Gyre-$Cpu.msi"
$log = "$env:TEMP\gyre-msi.log"
$exe = "$env:ProgramFiles\Gyre\gyre.exe"
$code = Invoke-Program "msiexec.exe" @("/i", "`"$msi`"", "/qn", "/l*v", "`"$log`"") 180
if ($code -ne 0) { Get-Content $log -Tail 60 }
Test-That "it installs" ($code -eq 0)
Test-Version $exe
Test-That "it wrote down where it is" ((Get-ItemProperty "HKLM:\Software\Gyre").Folder.TrimEnd('\') -eq "$env:ProgramFiles\Gyre")
Test-That "it is in the Start menu" (Test-Path "$env:ProgramData\Microsoft\Windows\Start Menu\Programs\Gyre.lnk")
$null = Start-Process $exe "--quiet"
Start-Sleep 6
Test-That "it runs" ((Get-Running $exe).Count -eq 1)
$code = Invoke-Program "msiexec.exe" @("/x", "`"$msi`"", "/qn", "/l*v", "`"$log`"") 180
if ($code -ne 0) { Get-Content $log -Tail 60 }
Test-That "it goes, even while it runs" ($code -eq 0)
Test-That "nothing is left" (-not ((Test-Path "$env:ProgramFiles\Gyre") -or (Test-Path "HKLM:\Software\Gyre")))

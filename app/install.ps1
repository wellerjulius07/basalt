# Installs the release build for this user: program folder, desktop, start menu, taskbar pin, start with Windows.
# Run "cargo build --release" first. Notes and settings are never touched.
# To stop Basalt from starting with Windows, switch it off in Task Manager > Startup apps.
$ErrorActionPreference = 'Stop'
$src = Join-Path $PSScriptRoot 'target\release\basalt.exe'
$dir = Join-Path $env:LOCALAPPDATA 'Programs\Basalt'
$exe = Join-Path $dir 'basalt.exe'
$mine = @(Get-CimInstance Win32_Process -Filter "Name = 'basalt.exe'" | Where-Object { $_.ExecutablePath -eq $exe })
$open = $mine | Where-Object { $_.CommandLine -notmatch '--(mcp|helfer)\b' }
# the helper has no window and nothing unsaved; it is started again below
$mine | Where-Object { $_.CommandLine -match '--helfer\b' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }

New-Item -ItemType Directory -Force $dir | Out-Null
# an open window or Claude session keeps using the old file until it ends, so move it aside instead of overwriting it
Get-ChildItem $dir -Filter 'basalt.old-*.exe' | ForEach-Object { try { Remove-Item $_.FullName -Force } catch {} }
if (Test-Path $exe) { Rename-Item $exe ("basalt.old-{0:yyyyMMddHHmmss}.exe" -f (Get-Date)) }
Copy-Item $src $exe

$shell = New-Object -ComObject WScript.Shell
function Set-Link($path, $arguments, $text) {
    $l = $shell.CreateShortcut($path)
    $l.TargetPath = $exe
    $l.Arguments = $arguments
    $l.WorkingDirectory = $dir
    $l.IconLocation = "$exe,0"
    $l.Description = $text
    # Ctrl+Alt+N belongs to the helper now: through a shortcut Windows needs seconds
    $l.Hotkey = ''
    $l.Save()
    "ok  $path"
}
$menu = [Environment]::GetFolderPath('Programs')
Set-Link (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Basalt.lnk') '' 'Notizen'
Set-Link (Join-Path $menu 'Basalt.lnk') '' 'Notizen'
Set-Link (Join-Path $menu 'Basalt Schnellnotiz.lnk') '--quick' 'Etwas ins Tageslog schreiben'
Set-Link (Join-Path ([Environment]::GetFolderPath('Startup')) 'Basalt.lnk') '--login' 'Heute-Seite und Strg+Alt+N beim Anmelden'

# Windows offers no way to add a pin from a script; an existing Basalt pin is pointed at the installed program
$pin = Join-Path $env:APPDATA 'Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar\basalt.lnk'
if (Test-Path $pin) { Set-Link $pin '' 'Notizen' } else { 'no taskbar pin found: right-click Basalt in the start menu and pin it' }

Add-Type -Namespace B -Name Shell -MemberDefinition '[DllImport("shell32.dll")] public static extern void SHChangeNotify(int e, uint f, IntPtr a, IntPtr b);'
[B.Shell]::SHChangeNotify(0x08000000, 0, [IntPtr]::Zero, [IntPtr]::Zero)
Start-Process $exe -ArgumentList '--helfer'
if ($open) { 'done. Close and reopen Basalt to use the new version.' } else { 'done' }

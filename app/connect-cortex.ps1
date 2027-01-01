# Points Basalt at the notes behind the Cortex and at its token, market and content data.
# Changes only Basalt's own settings.json (a copy is kept next to it). Notes are not touched.
param([string]$Settings = (Join-Path $env:APPDATA 'Basalt\settings.json'))
$ErrorActionPreference = 'Stop'
$open = Get-CimInstance Win32_Process -Filter "Name = 'basalt.exe'" | Where-Object { $_.CommandLine -notmatch '--(mcp|helfer)\b' }
if ($open -and -not $PSBoundParameters.ContainsKey('Settings')) { throw 'Close Basalt first, then run this again.' }
$docs = [Environment]::GetFolderPath('MyDocuments')
$notes = Join-Path $docs 'Obsidian\Memories'
$cortex = [ordered]@{
    ordner  = $notes
    token   = Join-Path $docs 'Claude\reports\token-nutzung\usage.json'
    preise  = Join-Path $docs 'Claude\reports\token-nutzung\prices.json'
    markt   = Join-Path $docs 'Claude\cortex\markt.json'
    content = Join-Path $docs 'Claude\cortex\content-plan.json'
    termine = Join-Path $docs 'Claude\cortex\termine.json'
}
# calendar entries for the today page; Claude fills the file, so it may still be missing
foreach ($k in $cortex.Keys | Where-Object { $_ -ne 'termine' }) { if (-not (Test-Path $cortex[$k])) { throw "missing: $($cortex[$k])" } }
if (-not (Test-Path "$Settings.before-cortex")) { Copy-Item $Settings "$Settings.before-cortex" }
$s = [IO.File]::ReadAllText($Settings) | ConvertFrom-Json
# keep the token limits set in Basalt
foreach ($k in 'limit_woche', 'limit_monat') { if ($s.cortex -and $null -ne $s.cortex.$k) { $cortex[$k] = $s.cortex.$k } }
$s | Add-Member -Force cortex ([pscustomobject]$cortex)
$s.last = $notes
$s.app.layout = 8
# without a byte order mark, Basalt reads plain UTF-8
[IO.File]::WriteAllText($Settings, ($s | ConvertTo-Json -Depth 20), (New-Object Text.UTF8Encoding $false))
"ok  Basalt now opens $notes"

# Example: configures optional external JSON dashboard feeds (token usage, market data, content plan, calendar)
# in Basalt's settings.json without modifying any Markdown notes.
param(
    [Parameter(Mandatory = $true)]
    [string]$NotesDir,
    [string]$TokenUsageJson,
    [string]$PricesJson,
    [string]$MarketJson,
    [string]$ContentPlanJson,
    [string]$CalendarJson,
    [string]$Settings = (Join-Path $env:APPDATA 'Basalt\settings.json')
)
$ErrorActionPreference = 'Stop'

$open = Get-CimInstance Win32_Process -Filter "Name = 'basalt.exe'" | Where-Object { $_.CommandLine -notmatch '--(mcp|helfer)\b' }
if ($open -and -not $PSBoundParameters.ContainsKey('Settings')) {
    throw 'Close Basalt first, then run this script again.'
}
if (-not (Test-Path $NotesDir)) { throw "Notes directory not found: $NotesDir" }

$feeds = [ordered]@{ ordner = (Resolve-Path $NotesDir).Path }
$optional = @{
    token   = $TokenUsageJson
    preise  = $PricesJson
    markt   = $MarketJson
    content = $ContentPlanJson
    termine = $CalendarJson
}
foreach ($k in $optional.Keys) {
    if ($optional[$k]) {
        if ($k -ne 'termine' -and -not (Test-Path $optional[$k])) { throw "File not found for -$k`: $($optional[$k])" }
        $feeds[$k] = $optional[$k]
    }
}

$settingsDir = Split-Path -Parent $Settings
if (-not (Test-Path $settingsDir)) { New-Item -ItemType Directory -Force $settingsDir | Out-Null }
$s = if (Test-Path $Settings) {
    if (-not (Test-Path "$Settings.bak")) { Copy-Item $Settings "$Settings.bak" }
    [IO.File]::ReadAllText($Settings) | ConvertFrom-Json
} else {
    [pscustomobject]@{ app = [pscustomobject]@{} }
}

foreach ($k in 'limit_woche', 'limit_monat') {
    if ($s.cortex -and $null -ne $s.cortex.$k) { $feeds[$k] = $s.cortex.$k }
}
$s | Add-Member -Force cortex ([pscustomobject]$feeds)
$s | Add-Member -Force last $feeds.ordner
if (-not $s.app) { $s | Add-Member -Force app ([pscustomobject]@{}) }
$s.app | Add-Member -Force layout 8

[IO.File]::WriteAllText($Settings, ($s | ConvertTo-Json -Depth 20), (New-Object Text.UTF8Encoding $false))
"ok  Basalt configured for $($feeds.ordner)"

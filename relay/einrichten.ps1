# Stellt die Zwischenstation in dein Cloudflare-Konto und merkt sich in Basalt die Adresse.
# Noch einmal starten: bringt eine neue Fassung der Station und der App online, das Handy bleibt verbunden.
# Mit -Neu: neuer Schlüssel, etwa wenn das Handy weg ist. Danach musst du das Handy neu verbinden.
param([switch]$Neu)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$exe = Join-Path $env:LOCALAPPDATA 'Programs\Basalt\basalt.exe'
# Cloudflare fragt im Browser nach deiner Erlaubnis; ein Konto legst du dort an, falls du noch keines hast
& npx cf auth login
if ($LASTEXITCODE) { throw 'Die Anmeldung hat nicht geklappt.' }

if ($Neu) { & $exe '--handy-neu' | Out-Null }
$env:WRANGLER_OUTPUT_FILE_PATH = Join-Path $env:TEMP "basalt-sync-$PID.txt"
# nur in einem neuen Konto: "Nein" ist dort vorausgewählt und bricht alles ab
"Fragt Cloudflare nach einer workers.dev-Adresse, wähle mit der Pfeiltaste Yes, gib einen freien Namen ein und bestätige."
& (Join-Path $PSScriptRoot 'hochladen.ps1')

$such = 'https://basalt-sync\.[a-z0-9-]+\.workers\.dev'
$url = if (Test-Path $env:WRANGLER_OUTPUT_FILE_PATH) { [regex]::Match((Get-Content $env:WRANGLER_OUTPUT_FILE_PATH -Raw), $such).Value }
if (-not $url) { $url = [regex]::Match((Read-Host 'Füge die Adresse ein, die oben mit https://basalt-sync. beginnt'), $such).Value }
if (-not $url) { throw 'Ohne Adresse geht es nicht weiter. Starte das Skript noch einmal.' }
& $exe --handy-adresse $url | Out-String
"Fertig. In Basalt: Einstellungen > Handy > Handy verbinden. Den Code mit der Handykamera ansehen."

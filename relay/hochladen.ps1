# Bringt Station und App online. Braucht eine bestehende Anmeldung, siehe einrichten.ps1.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$aus = Join-Path $PSScriptRoot '..\handy\build\outputs\apk\release'
if (Test-Path "$aus\handy-release.apk") {
    Copy-Item "$aus\handy-release.apk" 'public\basalt.apk' -Force
    # die App am Handy vergleicht die Nummer und prüft damit die geladene Datei
    $nummer = (Get-Content "$aus\output-metadata.json" -Raw | ConvertFrom-Json).elements[0].versionCode
    $summe = (Get-FileHash 'public\basalt.apk' -Algorithm SHA256).Hash.ToLower()
    [IO.File]::WriteAllText((Join-Path $PSScriptRoot 'public\basalt.json'), ('{"nummer":' + $nummer + ',"sha256":"' + $summe + '"}'))
}
# nur der Prüfwert verlässt den PC, nie der Schlüssel
$exe = Join-Path $env:LOCALAPPDATA 'Programs\Basalt\basalt.exe'
$wert = (& $exe '--handy-pruefwert' | Out-String).Trim()
if ($wert -notmatch '^[0-9a-f]{64}$') { throw "Basalt liefert keinen Prüfwert: $wert" }
$env:BASALT_TOKEN_HASH = $wert
& npx cf deploy
if ($LASTEXITCODE) { throw 'Die Station ging nicht online. Die Meldung darüber sagt, warum.' }

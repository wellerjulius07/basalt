# Registers Basalt as an MCP server for Claude Code on this computer (terminal and desktop app, all folders).
# Undo: claude mcp remove --scope user basalt
$ErrorActionPreference = 'Stop'
$exe = Join-Path $env:LOCALAPPDATA 'Programs\Basalt\basalt.exe'
if (-not (Test-Path $exe)) { throw 'Run install.ps1 first.' }

$claudeCmd = Get-Command claude -ErrorAction SilentlyContinue
$claude = if ($claudeCmd) { $claudeCmd.Source } else { Join-Path $env:USERPROFILE '.local\bin\claude.exe' }
if (-not (Test-Path $claude)) { throw "Claude Code CLI not found on PATH or at $claude" }

$claudeCfg = Join-Path $env:USERPROFILE '.claude.json'
if (Test-Path $claudeCfg) {
    Copy-Item $claudeCfg "$claudeCfg.bak-basalt" -Force
}

# remove reports an error on the first run, when there is nothing to remove yet
$ErrorActionPreference = 'Continue'
& $claude mcp remove --scope user basalt 2>$null | Out-Null
& $claude mcp add --scope user basalt -- $exe --mcp
& $claude mcp get basalt

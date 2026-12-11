$ErrorActionPreference = 'Stop'

###############################################################################
# dev.ps1
# Starts the Rust backend and the Nuxt frontend in development mode through the
# bces-dev launcher (launcher/). Arguments are passed on, e.g.:
#   .\dev.ps1            # start
#   .\dev.ps1 status
#   .\dev.ps1 stop
###############################################################################

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    Write-Host '[dev] Cargo is not installed. Install Rust with rustup: https://rustup.rs' -ForegroundColor Red
    exit 1
}

$manifest = Join-Path $PSScriptRoot 'launcher\Cargo.toml'
& cargo run --quiet --release --manifest-path $manifest -- --root $PSScriptRoot @args
exit $LASTEXITCODE

# Use the same Lanczos resampling and transparent-edge handling as the native UI.
$manifest = Join-Path $PSScriptRoot '../windows/Cargo.toml'
cargo run --manifest-path $manifest --example generate_icons
if ($LASTEXITCODE -ne 0) { throw 'Windows icon generation failed.' }

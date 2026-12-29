$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    cargo build --locked --release --bins
    if ($LASTEXITCODE -ne 0) { throw 'No se pudo compilar el lector' }
    $distribution = New-Item -ItemType Directory -Force -Path 'out/rust'
    $files = @('LectorInteractivo.exe', 'pack.exe')
    foreach ($name in $files) {
        Copy-Item -LiteralPath "target/release/$name" -Destination $distribution.FullName
    }
    $binaries = $files | ForEach-Object { Join-Path $distribution.FullName $_ }
    Compress-Archive -LiteralPath $binaries -DestinationPath 'out/LectorInteractivo-rust-win.zip' -Force
} finally {
    Pop-Location
}

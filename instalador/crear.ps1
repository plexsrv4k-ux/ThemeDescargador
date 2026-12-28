# Compila el programa y crea el instalador en dist\. Uso: .\instalador\crear.ps1 [-MakeNsis ruta]
param([string]$MakeNsis = "${env:ProgramFiles(x86)}\NSIS\makensis.exe")
$ErrorActionPreference = 'Stop'
$raiz = Split-Path $PSScriptRoot
if (-not (Test-Path $MakeNsis)) { throw "No se encuentra NSIS en $MakeNsis. Usa -MakeNsis para indicar la ruta." }
$version = [regex]::Match((Get-Content "$raiz\Cargo.toml" -Raw), '(?m)^version = "(.+?)"').Groups[1].Value
# Quita del .exe las rutas de este PC. Esta variable sustituye a .cargo\config.toml, por eso repite crt-static.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
$env:CARGO_ENCODED_RUSTFLAGS = @('-C', 'target-feature=+crt-static', "--remap-path-prefix=$cargoHome=cargo", "--remap-path-prefix=$raiz=src") -join [char]0x1f
cargo build --release --bin theme-descargador --manifest-path "$raiz\Cargo.toml"
if ($LASTEXITCODE) { throw 'Falló la compilación' }
New-Item -ItemType Directory -Force "$raiz\dist" | Out-Null
& $MakeNsis /V2 /INPUTCHARSET UTF8 "/DVERSION=$version" "$PSScriptRoot\instalador.nsi"
if ($LASTEXITCODE) { throw 'Falló el instalador' }
Get-ChildItem "$raiz\dist\*.exe" | ForEach-Object { "$($_.Name)  $([math]::Round($_.Length/1MB,1)) MB  SHA256 $((Get-FileHash $_).Hash)" }

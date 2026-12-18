# Builds the plugin into dist\<id>\ (the package folder, with its test cases) and dist\<id>.zip
# (the same without tests: the file you install and attach to a release). <id> is plugin.json's
# "id" and the component is plugin.json's "runtime.module".
# Needs: rustup (it reads rust-toolchain.toml) and wasm-tools (cargo install wasm-tools).
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')

$manifest = Get-Content plugin.json -Raw | ConvertFrom-Json
$id = $manifest.id
$module = $manifest.runtime.module
if (-not $id -or -not $module) { throw 'plugin.json has no "id" or "runtime.module"' }

cargo build --release --target wasm32-unknown-unknown
if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
$package = Join-Path dist $id
Remove-Item -Recurse -Force $package, "$package.zip" -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force (Join-Path $package tests) | Out-Null
wasm-tools component new target/wasm32-unknown-unknown/release/laser_slicer.wasm -o (Join-Path $package $module)
if ($LASTEXITCODE -ne 0) { throw 'wasm-tools failed' }
Copy-Item plugin.json $package
Copy-Item plugin-tests\*.json (Join-Path $package tests)

# Written here rather than with Compress-Archive, so the zip's paths use `/` as SolidCraft needs.
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
$zip = [System.IO.Compression.ZipFile]::Open((Join-Path (Resolve-Path dist).Path "$id.zip"), 'Create')
try {
    foreach ($name in @('plugin.json', $module)) {
        [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, (Join-Path (Resolve-Path $package).Path $name), $name, 'Optimal')
    }
} finally {
    $zip.Dispose()
}

$cli = Get-Command solidcraft-cli -ErrorAction SilentlyContinue
if (-not $cli -and (Test-Path 'C:\Program Files\SolidCraft\solidcraft-cli.exe')) { $cli = 'C:\Program Files\SolidCraft\solidcraft-cli.exe' }
if ($cli) {
    & $cli plugin check $package
    if ($LASTEXITCODE -ne 0) { throw 'plugin check failed' }
    & $cli plugin test $package --require-cases
    if ($LASTEXITCODE -ne 0) { throw 'plugin test failed' }
}
Write-Output "Built $package\ and $package.zip"

# Copies the MSVC C++ runtime DLLs next to a Qt deployment made by `windeployqt`.
#
#     tools/ci/windows_runtime.ps1 <deploy dir>
#
# **The Qt DLLs link the Visual C++ runtime dynamically** (`MSVCP140.dll`, `MSVCP140_1.dll`,
# `MSVCP140_2.dll`, `VCRUNTIME140.dll` and `VCRUNTIME140_1.dll`), and Windows 10 does not ship
# them: a clean machine only has them after installing the Visual C++ 2015-2022 Redistributable.
# On GitHub's Windows runner `VCINSTALLDIR` is not set in the bash step, so `windeployqt` warns
# that it cannot find Visual Studio and deploys no runtime; `--compiler-runtime` only drops
# `vc_redist.x64.exe` in the folder, which NSIS installs as an unused file instead of running it.
# Copying the app-local CRT DLLs makes the installed app open without a separate redistributable,
# which is what every installer has to do.
param(
    [Parameter(Mandatory = $true)]
    [string]$Target
)

$ErrorActionPreference = 'Stop'

$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (-not (Test-Path -LiteralPath $vswhere)) {
    throw "vswhere.exe not found at $vswhere"
}
$vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vs) {
    throw 'Visual Studio with the MSVC x64 toolchain was not found'
}

$redist = Join-Path $vs 'VC\Redist\MSVC'
# The CRT folder carries the toolset's name: `VC143` on Visual Studio 2022, `VC145` on 2026, which
# is what `windows-latest` has. The newest wins: a runtime older than the compiler is unsupported.
$crt = Get-ChildItem -LiteralPath $redist -Directory |
    Where-Object { $_.Name -match '^\d+(\.\d+)+$' } |
    Sort-Object { [version]$_.Name } -Descending |
    ForEach-Object { Join-Path $_.FullName 'x64' } |
    Where-Object { Test-Path -LiteralPath $_ } |
    ForEach-Object { Get-ChildItem -LiteralPath $_ -Directory -Filter 'Microsoft.VC14*.CRT' } |
    Select-Object -First 1 -ExpandProperty FullName
if (-not $crt) {
    throw "Microsoft.VC14*.CRT (x64) not found under $redist"
}

$dlls = Get-ChildItem -LiteralPath $crt -Filter '*.dll'
foreach ($required in @('vcruntime140.dll', 'vcruntime140_1.dll', 'msvcp140.dll', 'msvcp140_1.dll', 'msvcp140_2.dll')) {
    if (-not ($dlls.Name -contains $required)) {
        throw "$required is missing from $crt"
    }
}

New-Item -ItemType Directory -Force -Path $Target | Out-Null
Copy-Item -Path $dlls.FullName -Destination $Target -Force
Write-Host "MSVC runtime ($crt) -> $Target`: $($dlls.Name -join ', ')"

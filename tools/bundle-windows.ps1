#
#  Zoba
#  bundle-windows.ps1
#
#  Created by Ngonidzashe Mangudya on 25/12/2026.
#  Copyright (c) 2026 Codecraft Solutions.
#
# Makes what people download for Windows, for the kind of processor it runs on:
# in dist, a zip with the programs, an installer that needs no administrator, and
# SHA256SUMS.
#
#   tools/bundle-windows.ps1                 named after the version in Cargo.toml
#   tools/bundle-windows.ps1 -Name <name>    named otherwise, such as 0.2.0-dev.1a2b3c4
#   tools/bundle-windows.ps1 -Debug          with programs that are built faster
#   tools/bundle-windows.ps1 -NoInstaller    only the zip
#
# Inno Setup makes the installer. The one below is downloaded the first time, and
# only used when it is the one that is meant. It goes into target, not on the
# computer.
#
# Nothing is signed, so Windows asks people whether they trust it.
param(
    [string]$Name,
    [switch]$Debug,
    [switch]$NoInstaller
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
Set-StrictMode -Version Latest
Set-Location (Join-Path $PSScriptRoot '..')
$root = (Get-Location).Path

$inno = @{
    Url  = 'https://github.com/jrsoftware/issrc/releases/download/is-6_7_3/innosetup-6.7.3.exe'
    Hash = '9c73c3bae7ed48d44112a0f48e66742c00090bdb5bef71d9d3c056c66e97b732'
}

# Runs a program, and stops when it fails.
function Invoke-Program([string]$Program, [string[]]$Given) {
    & $Program @Given | Out-Host
    if ($LASTEXITCODE -ne 0) { throw "bundle: $Program ended with $LASTEXITCODE" }
}

# Where Inno Setup's compiler is. It is fetched when it isn't there.
function Get-Inno {
    $folder = Join-Path $root 'target\inno-6.7.3'
    $compiler = Join-Path $folder 'ISCC.exe'
    if (Test-Path $compiler) { return $compiler }
    $setup = Join-Path $root 'target\inno-setup.exe'
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    Invoke-WebRequest $inno.Url -OutFile $setup -UseBasicParsing
    $hash = (Get-FileHash $setup -Algorithm SHA256).Hash
    if ($hash -ne $inno.Hash) {
        Remove-Item $setup
        throw "bundle: Inno Setup isn't the one that is meant, but $hash"
    }
    $how = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER', '/NOICONS', "/DIR=`"$folder`""
    $ran = Start-Process $setup -ArgumentList $how -Wait -PassThru
    Remove-Item $setup
    if ($ran.ExitCode -ne 0 -or -not (Test-Path $compiler)) {
        throw "bundle: Inno Setup can't be installed: $($ran.ExitCode)"
    }
    return $compiler
}

# The parts of Visual C++ that the programs in a folder need, and that not every
# Windows has. Microsoft lets everybody bring them along.
function Copy-Runtime([string]$To) {
    $where = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    $studio = & $where -latest -products * -property installationPath
    $folders = Get-ChildItem (Join-Path $studio "VC\Redist\MSVC\*\$processor\Microsoft.VC*.CRT") -Directory
    $newest = $folders | Sort-Object { [version]$_.Parent.Parent.Name } | Select-Object -Last 1
    if (-not $newest) { throw "bundle: Visual Studio has no runtime to bring along" }
    # Rust's own, which rust-toolchain.toml asks for.
    $reader = Join-Path (& rustc --print sysroot) "lib\rustlib\$system\bin\llvm-objdump.exe"
    $new = @(Get-ChildItem $To -Filter *.exe)
    while ($new) {
        $said = $new | ForEach-Object { & $reader -p $_.FullName }
        $names = $said | Select-String 'DLL Name: (\S+)' | ForEach-Object { $_.Matches[0].Groups[1].Value }
        # These need others in turn.
        $new = @($names | Sort-Object -Unique | ForEach-Object {
            $part = Join-Path $newest.FullName $_
            if ((Test-Path $part) -and -not (Test-Path (Join-Path $To $_))) { Copy-Item $part $To -PassThru }
        })
    }
    if (-not (Test-Path (Join-Path $To 'vcruntime140.dll'))) { throw "bundle: the runtime wasn't found" }
}

$found = Select-String -Path Cargo.toml -Pattern '^version = "(.*)"' | Select-Object -First 1
$version = $found.Matches[0].Groups[1].Value
if (-not $Name) { $Name = $version }

# What Rust builds for here.
$system = (& rustc -vV | Select-String '^host: (\S+)').Matches[0].Groups[1].Value
$processor = switch -Wildcard ($system) {
    'x86_64-*' { 'x64' }
    'aarch64-*' { 'arm64' }
    default { throw "bundle: Zoba isn't made for $system" }
}

$build = @('build', '--locked', '-p', 'zoba-app', '-p', 'zoba-cli')
$profileFolder = 'debug'
if (-not $Debug) {
    $build += '--release'
    $profileFolder = 'release'
}
Invoke-Program cargo $build

# The command has to start, and be the version it is given away as.
$said = & "target\$profileFolder\zoba.exe" --version
if ($said -ne "zoba $version") { throw "bundle: the command says `"$said`", and Cargo.toml $version" }

if (Test-Path dist) { Remove-Item dist -Recurse -Force }
$folder = Join-Path $root 'dist\Zoba'
New-Item $folder -ItemType Directory -Force | Out-Null
# On Windows `Zoba.exe` and `zoba.exe` are the same name, so the app has another
# one. People see what it says about itself, which is Zoba.
Copy-Item "target\$profileFolder\zoba-app.exe", "target\$profileFolder\zoba.exe", LICENSE* $folder
Copy-Runtime $folder

$zip = "dist\Zoba-$Name-windows-$processor.zip"
Compress-Archive -Path $folder -DestinationPath $zip -CompressionLevel Optimal
if (-not $NoInstaller) {
    Invoke-Program (Get-Inno) @(
        '/Qp',
        "/DAppVersion=$Name",
        "/DProcessor=$processor",
        "/DSource=$folder",
        "/DOutput=$(Join-Path $root 'dist')",
        "/DOutputName=Zoba-$Name-windows-$processor-setup",
        'packaging\windows\zoba.iss'
    )
}
Remove-Item $folder -Recurse -Force

$sums = Get-ChildItem dist -File | Sort-Object Name | ForEach-Object {
    "$((Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower())  $($_.Name)"
}
# Without the mark Windows likes to put first, which other systems trip over.
[IO.File]::WriteAllText((Join-Path $root 'dist\SHA256SUMS'), ($sums -join "`n") + "`n")
$sums

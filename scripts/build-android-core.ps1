param(
    [string]$NdkRoot = $(
        if ($env:ANDROID_NDK_HOME) { $env:ANDROID_NDK_HOME }
        elseif ($env:ANDROID_NDK_ROOT) { $env:ANDROID_NDK_ROOT }
        elseif ($env:ANDROID_HOME) { Join-Path $env:ANDROID_HOME "ndk\27.2.12479018" }
        elseif ($env:LOCALAPPDATA) { Join-Path $env:LOCALAPPDATA "Android\Sdk\ndk\27.2.12479018" }
        else { "" }
    ),
    [string[]]$Abis = @("arm64-v8a", "armeabi-v7a", "x86_64")
)

$ErrorActionPreference = "Stop"
if ([string]::IsNullOrWhiteSpace($NdkRoot)) {
    throw "Android NDK not found. Set ANDROID_NDK_HOME or pass -NdkRoot."
}
$ndkBin = Join-Path $NdkRoot "toolchains\llvm\prebuilt\windows-x86_64\bin"
if (-not (Test-Path $ndkBin)) {
    throw "Android NDK toolchain bin not found at $ndkBin"
}

$ar = Join-Path $ndkBin "llvm-ar.exe"
$targets = @{
    "arm64-v8a"   = @{ Triple = "aarch64-linux-android";     Cc = "aarch64-linux-android26-clang.cmd";     EnvTriple = "AARCH64_LINUX_ANDROID" }
    "armeabi-v7a" = @{ Triple = "armv7-linux-androideabi";   Cc = "armv7a-linux-androideabi26-clang.cmd";  EnvTriple = "ARMV7_LINUX_ANDROIDEABI" }
    "x86_64"      = @{ Triple = "x86_64-linux-android";      Cc = "x86_64-linux-android26-clang.cmd";      EnvTriple = "X86_64_LINUX_ANDROID" }
}

foreach ($abi in $Abis) {
    $spec = $targets[$abi]
    if (-not $spec) {
        throw "Unsupported ABI '$abi'. Expected one of: arm64-v8a, armeabi-v7a, x86_64"
    }
    $triple = $spec.Triple
    $envKey = $triple -replace '-', '_'
    $cc = Join-Path $ndkBin $spec.Cc
    $linkerEnv = "CARGO_TARGET_$($spec.EnvTriple)_LINKER"

    Write-Host "Building sonora-core ($abi -> $triple)..."
    Set-Item "env:CC_$envKey" $cc
    Set-Item "env:AR_$envKey" $ar
    Set-Item "env:$linkerEnv" $cc
    $env:RUSTFLAGS = "-C link-arg=-Wl,-z,max-page-size=16384"

    cargo build -p sonora-core --release --target $triple --offline --locked
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build failed for $triple"
    }

    $outDir = Join-Path "core\src\main\jniLibs" $abi
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    Copy-Item "target\$triple\release\libsonora_core.so" (Join-Path $outDir "libsonora_core.so") -Force
}

$env:RUSTFLAGS = ""
Get-ChildItem "core\src\main\jniLibs" -Recurse -Filter "*.so" | Select-Object FullName, Length

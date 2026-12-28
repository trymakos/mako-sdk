param(
    [int]$MaxLines = 500
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$pureCrates = @("mako-core", "mako-theme", "mako-glass", "mako-ui", "mako-render-cpu", "mako-test")
$failed = $false

$rsFiles = Get-ChildItem -Path $root -Recurse -Filter "*.rs" -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -notmatch "[\\/]target[\\/]" }

foreach ($file in $rsFiles) {
    $lineCount = (Get-Content -Path $file.FullName | Measure-Object -Line).Lines
    if ($lineCount -gt $MaxLines) {
        Write-Host "[FAIL] Max line limit ($MaxLines): $($file.FullName) has $lineCount lines" -ForegroundColor Red
        $failed = $true
    }
}

foreach ($crate in $pureCrates) {
    $libRs = Join-Path $root "crates\$crate\src\lib.rs"
    if (Test-Path $libRs) {
        $content = Get-Content -Path $libRs -Raw
        if ($content -notmatch '#!\[forbid\(unsafe_code\)\]') {
            Write-Host "[FAIL] Missing #![forbid(unsafe_code)] in $libRs" -ForegroundColor Red
            $failed = $true
        }
    }
}

if ($failed) {
    exit 1
}

Write-Host "[OK] Structural rules passed ($($rsFiles.Count) Rust files checked)." -ForegroundColor Green

# SnapFlow 构建脚本
# ---------------------------------------------------------------
# 如果项目路径包含中文（例如 G:\products\截图工具），MinGW 的
# ld.exe / windres 无法处理非 ASCII 路径，必须把构建目录放到
# 纯 ASCII 目录。本脚本会自动选择一个可用的 ASCII 路径。
#
# 用法：
#   .\scripts\build.ps1                # 等价于 cargo build --release
#   .\scripts\build.ps1 tauri build    # 生成 NSIS 安装包（需先安装 tauri-cli）
#   .\scripts\build.ps1 test           # 运行测试

$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent

function Test-AsciiPath([string]$p) {
  if (-not $p) { return $false }
  if ($p -notmatch '^[A-Za-z]:\\') { return $false }
  return ($p -match '^[\x20-\x7E]+$')
}

if (-not $env:CARGO_TARGET_DIR -or -not (Test-AsciiPath $env:CARGO_TARGET_DIR)) {
  $candidates = @(
    $env:SNAPFLOW_TARGET_DIR,
    (Join-Path $env:LOCALAPPDATA "snapflow-target"),
    "C:\snapflow-target"
  )
  foreach ($c in $candidates) {
    if (Test-AsciiPath $c) { $env:CARGO_TARGET_DIR = $c; break }
  }
}

Write-Host "CARGO_TARGET_DIR = $env:CARGO_TARGET_DIR" -ForegroundColor DarkGray

Push-Location (Join-Path $root "src-tauri")
try {
  if ($args.Count -gt 0) {
    & cargo @args
    exit $LASTEXITCODE
  } else {
    & cargo build --release
    exit $LASTEXITCODE
  }
} finally {
  Pop-Location
}

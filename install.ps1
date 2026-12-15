# One-line installer m0x (Windows / PowerShell)
#   irm https://raw.githubusercontent.com/n0z0/m0x/main/install.ps1 | iex
#
# Mengunduh binary terbaru dari GitHub Release, memasang ke
# %LOCALAPPDATA%\Programs\m0x, dan menambahkannya ke PATH user,
# sehingga `m0x` bisa langsung dipanggil dari Win+R / PowerShell.
$ErrorActionPreference = 'Stop'

$repo  = 'n0z0/m0x'
$rel   = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest"
$asset = $rel.assets | Where-Object { $_.name -match 'windows' } | Select-Object -First 1
if (-not $asset) { throw 'Asset Windows tidak ditemukan di release terbaru.' }

$dir = Join-Path $env:LOCALAPPDATA 'Programs\m0x'
New-Item -ItemType Directory -Force $dir | Out-Null

$zip = Join-Path $env:TEMP 'm0x.zip'
Invoke-WebRequest $asset.browser_download_url -OutFile $zip

$ext = Join-Path $env:TEMP "m0x-extract-$($rel.tag_name)"
if (Test-Path $ext) { Remove-Item -Recurse -Force $ext }
Expand-Archive $zip $ext -Force

$exe = Get-ChildItem $ext -Recurse -Filter 'm0x.exe' | Select-Object -First 1
Copy-Item $exe.FullName (Join-Path $dir 'm0x.exe') -Force
Remove-Item -Recurse -Force $ext, $zip -ErrorAction SilentlyContinue

# Tambahkan ke PATH user (sekali saja).
$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
if (($userPath -split ';') -notcontains $dir) {
    [Environment]::SetEnvironmentVariable('Path', "$userPath;$dir", 'User')
    Write-Host "PATH user diperbarui: $dir"
}

Write-Host "m0x $($rel.tag_name) terpasang di $dir\m0x.exe"
Write-Host "Jalankan: m0x   (Win+R -> m0x). Keluar lewat ikon tray."
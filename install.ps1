# One-line installer m0x (Windows / PowerShell)
#   irm https://raw.githubusercontent.com/n0z0/m0x/main/install.ps1 | iex
#
# Mengunduh binary terbaru dari GitHub Release, memasang ke
# %LOCALAPPDATA%\Programs\m0x, dan menambahkannya ke PATH user,
# sehingga `m0x` bisa langsung dipanggil dari Win+R / PowerShell.
#
# Tidak memakai api.github.com (menghindari rate limit): tag terbaru
# diambil dari redirect https://github.com/<repo>/releases/latest.
$ErrorActionPreference = 'Stop'

$repo = 'n0z0/m0x'

# Ikuti redirect releases/latest untuk mendapat tag (vX.Y.Z).
function Get-LatestTag([string]$repo) {
    $url = "https://github.com/$repo/releases/latest"
    try {
        # curl.exe sudah ada di Windows 10 1803+.
        $loc = & curl.exe -sI $url |
            Select-String -Pattern '^location:' |
            ForEach-Object { ($_ -split ' ', 2)[1].Trim() } |
            Select-Object -First 1
        if ($loc) { return ($loc -split '/')[-1] }
    } catch { }

    # Fallback: API GitHub (bisa kena rate limit).
    $rel = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest"
    return $rel.tag_name
}

$tag = Get-LatestTag $repo
if (-not $tag) { throw 'Gagal menentukan tag release terbaru.' }
$ver = $tag.TrimStart('v')

$assetName = "m0x-$ver-windows-x86_64.zip"
$url = "https://github.com/$repo/releases/download/$tag/$assetName"

$dir = Join-Path $env:LOCALAPPDATA 'Programs\m0x'
New-Item -ItemType Directory -Force $dir | Out-Null

# Hentikan m0x lama kalau sedang jalan (binary terkunci di Windows)
# lalu hapus file lama supaya benar-benar bersih.
Get-Process m0x -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 500
if (Test-Path (Join-Path $dir 'm0x.exe')) {
    Remove-Item (Join-Path $dir 'm0x.exe') -Force
}

$zip = Join-Path $env:TEMP 'm0x.zip'
Invoke-WebRequest $url -OutFile $zip -UseBasicParsing

$ext = Join-Path $env:TEMP "m0x-extract-$tag"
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

Write-Host "m0x $tag terpasang di $dir\m0x.exe"
Write-Host "Menjalankan m0x... (keluar lewat ikon tray di taskbar)"

# PATH user baru terbaca di shell baru; jalankan dari path lengkap sekarang.
Start-Process (Join-Path $dir 'm0x.exe')
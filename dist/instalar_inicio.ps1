param(
    [switch]$Uninstall
)

$ErrorActionPreference = 'Stop'
$appName = 'hotkeysCustomer'
$startupFolder = [Environment]::GetFolderPath('Startup')
$shortcutPath = Join-Path $startupFolder "$appName.lnk"

if ($Uninstall) {
    if (Test-Path -LiteralPath $shortcutPath) {
        Remove-Item -LiteralPath $shortcutPath
        Write-Host 'Se quito el inicio automatico.'
    } else {
        Write-Host 'El inicio automatico ya estaba desactivado.' 
    }
    exit 0
}

$executablePath = Join-Path $PSScriptRoot "$appName.exe"
$dataPath = Join-Path $PSScriptRoot 'data.json'
if (-not (Test-Path -LiteralPath $executablePath -PathType Leaf)) {
    throw "No se encontro el ejecutable: $executablePath ScriptRoot: $PSScriptRoot"
}
if (-not (Test-Path -LiteralPath $dataPath -PathType Leaf)) {
    throw "No se encontro data.json junto al ejecutable: $dataPath"
}

try {
    $null = Get-Content -LiteralPath $dataPath -Raw -Encoding UTF8 | ConvertFrom-Json
} catch {
    throw "data.json no contiene JSON valido: $($_.Exception.Message)"
}

$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($shortcutPath)
$shortcut.TargetPath = $executablePath
$shortcut.WorkingDirectory = $PSScriptRoot
$shortcut.Description = 'Atajos de teclado personalizados'
$shortcut.Save()

if (-not (Test-Path -LiteralPath $shortcutPath)) {
    throw "No se pudo crear el acceso directo: $shortcutPath"
}

Start-Process -FilePath $executablePath -WorkingDirectory $PSScriptRoot
Write-Host 'Listo. El programa se iniciara al iniciar sesion en esta cuenta de Windows.'
Write-Host "Acceso directo: $shortcutPath"

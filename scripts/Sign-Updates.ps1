param([Parameter(Mandatory)][string]$Directory)
$ErrorActionPreference='Stop'
$project=Split-Path -Parent $PSScriptRoot
$version=(Get-Content "$project/package.json" -Raw | ConvertFrom-Json).version
$keyDir=Join-Path $HOME '.tauri/radar-bateria'
$config=Get-Content "$project/src-tauri/tauri.conf.json" -Raw|ConvertFrom-Json
if($config.version -ne $version -or (Get-Content "$keyDir/updates.key.pub" -Raw).Trim() -cne $config.plugins.updater.pubkey){throw 'Revisa la versión y la clave pública.'}
$files=@{
  'windows-x64-setup'='Windows-x64-Setup.exe'
  'windows-x64-portable-exe'='Windows-x64-Portable.exe'
  'linux-x86_64-appimage'='Linux-x86_64.AppImage'
  'linux-x86_64-deb'='Linux-x86_64.deb'
  'linux-x86_64-rpm'='Linux-x86_64.rpm'
}
$platforms=[ordered]@{}
$dir=(Resolve-Path -LiteralPath $Directory).Path
$manifest=Join-Path $dir 'radar-updater.json'
if(Test-Path -LiteralPath $manifest){throw 'Ya existe un manifiesto de actualización.'}
try {
  $password=Get-Content "$keyDir/password.dpapi" -Raw | ForEach-Object {ConvertTo-SecureString $_.Trim()}
  $env:TAURI_SIGNING_PRIVATE_KEY_PATH=Join-Path $keyDir 'updates.key'
  $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD=[Net.NetworkCredential]::new('',$password).Password
  foreach($platform in ($files.Keys|Sort-Object)){
    $name="Radar-de-Bateria-$version-$($files[$platform])"
    $file=Join-Path $dir $name
    if(!(Test-Path -LiteralPath $file -PathType Leaf) -or (Test-Path -LiteralPath "$file.sig")){throw "Revisa $name"}
    node "$project/node_modules/@tauri-apps/cli/tauri.js" signer sign --app-version $version $file *> $null
    if($LASTEXITCODE){throw "No se pudo firmar $name"}
    $signature=(Get-Content "$file.sig" -Raw).Trim()
    $platforms[$platform]=@{signature=$signature;url="https://github.com/Krauser-alv/radar-bateria/releases/download/v$version/$name"}
    Remove-Item -LiteralPath "$file.sig"
  }
  $json=@{version=$version;platforms=$platforms}|ConvertTo-Json -Depth 4
  [IO.File]::WriteAllText($manifest,$json,[Text.UTF8Encoding]::new($false))
} finally {
  $env:TAURI_SIGNING_PRIVATE_KEY_PATH=$null
  $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD=$null
}

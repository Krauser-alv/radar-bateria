param(
    [Parameter(Mandatory)][string]$BinaryDirectory,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [Parameter(Mandatory)][string]$StagingDirectory,
    [string]$LauncherArchive
)
$ErrorActionPreference='Stop'
$project=Split-Path -Parent $PSScriptRoot
$binary=(Resolve-Path -LiteralPath $BinaryDirectory).Path
$output=(New-Item -ItemType Directory -Path $OutputDirectory -Force).FullName
$stage=(New-Item -ItemType Directory -Path $StagingDirectory -Force).FullName
if(Get-ChildItem -LiteralPath $stage -Force){throw 'La carpeta temporal debe estar vacía.'}
if($stage -eq $output){throw 'Usa carpetas distintas para la preparación y la salida.'}
$config=Get-Content -Raw -LiteralPath (Join-Path $project 'src-tauri/tauri.conf.json') | ConvertFrom-Json
$release="Radar-de-Bateria-$($config.version)-Windows-x64"
$zipName="$release-Portable.zip"
$exeName="$release-Portable.exe"
foreach($file in $zipName,$exeName){
    if(Test-Path -LiteralPath (Join-Path $output $file)){throw "Ya existe $file. Usa otra carpeta de salida."}
}

# La aplicación cambia en cada versión. El lanzador se actualiza y valida por separado.
$launcherHash='509af5aedb30d3a972276fe52406ba8abd7bda53b83aa647b99399f943d1a685'
if(!$LauncherArchive){
    $reference='Radar-de-Bateria-1.0.0-Windows-x64-Portable.zip'
    $LauncherArchive=Join-Path (Split-Path -Parent $project) "releases/$reference"
    if(!(Test-Path -LiteralPath $LauncherArchive -PathType Leaf)){
        $LauncherArchive=Join-Path $stage $reference
        Invoke-WebRequest -Uri "https://github.com/Krauser-alv/radar-bateria/releases/download/v1.0.0/$reference" -OutFile $LauncherArchive -UseBasicParsing
    }
}
$launcherName='Radar de Batería.exe'
$portable=Join-Path $stage $config.productName
$app=(New-Item -ItemType Directory -Path (Join-Path $portable 'app') -Force).FullName
$launcher=Join-Path $portable $launcherName
$archive=[IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $LauncherArchive).Path)
try{
    $entry=$archive.GetEntry("Radar de Batería/$launcherName")
    if(!$entry -or $entry.Length -ne 893440){throw 'El ZIP no contiene el lanzador de referencia esperado.'}
    $stream=$entry.Open()
    try{
        if((Get-FileHash -InputStream $stream -Algorithm SHA256).Hash -ne $launcherHash){
            throw 'El SHA-256 del lanzador no coincide con el de la versión validada.'
        }
    }finally{
        $stream.Dispose()
    }
    [IO.Compression.ZipFileExtensions]::ExtractToFile($entry,$launcher)
}finally{
    $archive.Dispose()
}
Copy-Item -LiteralPath (Join-Path $binary 'volt.exe'),(Join-Path $binary 'WebView2Loader.dll') -Destination $app
foreach($notice in 'LICENSE','LICENSE-BATTERY-HUB','docs/LICENCIAS-TERCEROS.md'){
    Copy-Item -LiteralPath (Join-Path $project $notice) -Destination $portable
}
$icon=(Resolve-Path -LiteralPath (Join-Path $project 'src-tauri/icons/icon.ico')).Path
$zip=Join-Path $stage $zipName
$exe=Join-Path $stage $exeName
[IO.Compression.ZipFile]::CreateFromDirectory($portable,$zip,[IO.Compression.CompressionLevel]::Optimal,$true)
& makensis '/INPUTCHARSET' 'UTF8' "/DRADAR_VERSION=$($config.version)" "/DRADAR_ICON=$icon" "/DRADAR_STAGE=$portable" "/DRADAR_OUTPUT=$exe" (Join-Path $PSScriptRoot 'portable/extraer.nsi')
if($LASTEXITCODE){throw 'No se compiló el portátil autoextraíble.'}
if((Get-FileHash -LiteralPath $launcher -Algorithm SHA256).Hash -ne $launcherHash){
    throw 'El lanzador cambió durante el empaquetado.'
}
Move-Item -LiteralPath $zip,$exe -Destination $output

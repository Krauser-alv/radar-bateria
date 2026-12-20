param(
    [Parameter(Mandatory)][string]$BinaryDirectory,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [Parameter(Mandatory)][string]$StagingDirectory
)
$ErrorActionPreference='Stop'
$project=Split-Path -Parent $PSScriptRoot
$binary=(Resolve-Path -LiteralPath $BinaryDirectory).Path
$output=(New-Item -ItemType Directory -Path $OutputDirectory -Force).FullName
$stage=(New-Item -ItemType Directory -Path $StagingDirectory -Force).FullName
if(Get-ChildItem -LiteralPath $stage -Force){throw 'La carpeta temporal debe estar vacía.'}
$config=Get-Content -Raw -LiteralPath (Join-Path $project 'src-tauri/tauri.conf.json') | ConvertFrom-Json
$release="Radar-de-Bateria-$($config.version)-Windows-x64"
$portable=Join-Path $stage $config.productName
$app=(New-Item -ItemType Directory -Path (Join-Path $portable 'app') -Force).FullName
Copy-Item -LiteralPath (Join-Path $binary 'volt.exe'),(Join-Path $binary 'WebView2Loader.dll') -Destination $app
foreach($notice in 'LICENSE','LICENSE-BATTERY-HUB','docs/LICENCIAS-TERCEROS.md'){
    Copy-Item -LiteralPath (Join-Path $project $notice) -Destination $portable
}
$icon=(Resolve-Path -LiteralPath (Join-Path $project 'src-tauri/icons/icon.ico')).Path
$rc=Join-Path $stage 'launcher.rc'
$object=Join-Path $stage 'launcher.res.o'
Set-Content -LiteralPath $rc -Encoding ascii -Value ('1 ICON "'+$icon.Replace('\','/')+'"')
& windres $rc -O coff -o $object
if($LASTEXITCODE){throw 'No se compiló el icono del lanzador.'}
$linker=$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER
if(!$linker){throw 'Configura el enlazador x64 GNU de Rust para compilar el lanzador.'}
& rustc --edition=2021 --crate-name radar_portable -C opt-level=s -C panic=abort -C strip=symbols -C "linker=$linker" -C link-arg=-fuse-ld=lld -C "link-arg=$object" --out-dir $stage (Join-Path $PSScriptRoot 'portable/launcher.rs')
if($LASTEXITCODE){throw 'No se compiló el lanzador portátil.'}
Move-Item -LiteralPath (Join-Path $stage 'radar_portable.exe') -Destination (Join-Path $portable 'Radar de Batería.exe')

$archive=Join-Path $output "$release-Portable.zip"
[IO.Compression.ZipFile]::CreateFromDirectory($portable,$archive,[IO.Compression.CompressionLevel]::Optimal,$true)
& makensis "/DRADAR_VERSION=$($config.version)" "/DRADAR_ICON=$icon" "/DRADAR_STAGE=$portable" "/DRADAR_OUTPUT=$output\$release-Portable.exe" (Join-Path $PSScriptRoot 'portable/extraer.nsi')
if($LASTEXITCODE){throw 'No se compiló el portátil autoextraíble.'}

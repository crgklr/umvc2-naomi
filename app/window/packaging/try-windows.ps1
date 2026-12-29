# Starts the app on a Windows nobody uses, and takes a picture: packaging\try-windows.ps1 umvc2-naomi.exe <folder for the picture>
param($exe, $pictures)
$ErrorActionPreference = 'Stop'
mkdir $pictures -Force | Out-Null
$app = Start-Process $exe -PassThru
Start-Sleep 20
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$size = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$picture = [Drawing.Bitmap]::new($size.Width, $size.Height)
[Drawing.Graphics]::FromImage($picture).CopyFromScreen($size.Location, [Drawing.Point]::Empty, $size.Size)
$picture.Save("$((Resolve-Path $pictures).Path)\window.png")
$bitmap = "$env:TEMP\window.bmp"
$picture.Save($bitmap, [Drawing.Imaging.ImageFormat]::Bmp)
if ($app.HasExited) { throw "It ended by itself: $($app.ExitCode)" }
"$([int]($app.WorkingSet64 / 1MB)) MB"
python "$PSScriptRoot\drawn.py" $bitmap
if ($LASTEXITCODE) { throw 'Its first screen is not there' }
Stop-Process $app

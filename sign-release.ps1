param([string]$Exe,[string]$Version,[switch]$Initialise)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Security
$keyFile=Join-Path $PSScriptRoot 'work\publisher.dpapi'
$public=Join-Path $PSScriptRoot 'src\publisher.bin'
$rsa=[Security.Cryptography.RSACng]::new(3072)
try {
 if($Initialise){
    if((Test-Path $keyFile) -or (Test-Path $public)){ throw 'Publisher already exists' }
    [void][IO.Directory]::CreateDirectory((Split-Path $keyFile))
    $private=$rsa.Key.Export([Security.Cryptography.CngKeyBlobFormat]::GenericPrivateBlob)
    [IO.File]::WriteAllBytes($keyFile,[Security.Cryptography.ProtectedData]::Protect($private,$null,'CurrentUser'))
    [IO.File]::WriteAllBytes($public,$rsa.Key.Export([Security.Cryptography.CngKeyBlobFormat]::GenericPublicBlob))
    return
 }
 $blob=[Security.Cryptography.ProtectedData]::Unprotect([IO.File]::ReadAllBytes($keyFile),$null,'CurrentUser')
 $rsa.Dispose()
 $rsa=[Security.Cryptography.RSACng]::new([Security.Cryptography.CngKey]::Import($blob,[Security.Cryptography.CngKeyBlobFormat]::GenericPrivateBlob))
 if($Version -notmatch '^\d+\.\d+\.\d+$'){ throw 'Expected a three-part version' }
 $path=(Resolve-Path -LiteralPath $Exe).Path
 if((Get-Item -LiteralPath $path).VersionInfo.FileVersion -ne $Version){throw 'Version mismatch'}
 $payload=[byte[]]([Text.Encoding]::ASCII.GetBytes("Luma/$Version/")+[IO.File]::ReadAllBytes($path))
 [IO.File]::WriteAllBytes("$path.sig",$rsa.SignData($payload,[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1))
} finally {$rsa.Dispose()}

$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$dir=(New-Item -ItemType Directory -Force -Path "target\msi").FullName
$out=(New-Item -ItemType Directory -Force -Path "outputs").FullName
$exe=(Get-Item target\release\Luma.exe)
if($exe.VersionInfo.FileVersion -ne '2.0.3'){throw "Build Luma 2.0 first"}
Copy-Item $exe.FullName "$dir\Luma.exe" -Force
$msi="$dir\Luma-2.0.3-Setup.msi"
if(Test-Path $msi){Remove-Item -LiteralPath $msi}
Push-Location $dir
makecab /D CompressionType=MSZIP Luma.exe Luma.cab | Out-Null
if($LASTEXITCODE){throw 'CAB failed'}
$wi=New-Object -ComObject WindowsInstaller.Installer
function Invoke-MsiMethod($obj,$name,[object[]]$params=@()){ $obj.GetType().InvokeMember($name,'InvokeMethod',$null,$obj,$params) }
$db=Invoke-MsiMethod $wi OpenDatabase @($msi,[int]3)
$summary=$db.GetType().InvokeMember('SummaryInformation','GetProperty',$null,$db,@([int]15))
foreach($entry in @{2='Installation Database';3='Luma 2.0';4='Luma';7='x64;1033';9=([guid]::NewGuid().ToString('B').ToUpper());14=500;15=10;18='Luma Setup';19=2}.GetEnumerator()){
 $summary.GetType().InvokeMember('Property','SetProperty',$null,$summary,@([int]$entry.Key,$entry.Value))
}
Invoke-MsiMethod $summary Persist
function Import-LumaTable($name,$columns,$types,$keys,[string[]]$data){
 $lines=@($columns,$types,"$name|$keys")+$data
 $n=$columns.Split('|').Count
 foreach($row in $data){if($row.Split('|').Count -ne $n){throw "Column mismatch $name $row"}}
 $raw=(($lines -join "`r`n")+"`r`n").Replace('|',"`t")
 [IO.File]::WriteAllText("$dir\$name.idt",$raw,[Text.Encoding]::ASCII)
 try{Invoke-MsiMethod $db Import @($dir,"$name.idt")} catch{Write-Host "Failed $name";throw}
}
$upgrade='{F0C313DC-76BC-49DD-8F7B-414545EB8029}'
Import-LumaTable Property 'Property|Value' 's72|l0' Property @('DefaultUIFont|Body','ProductCode|{05AC3971-907B-4A9F-9B6D-D50BA8E82E63}',"UpgradeCode|$upgrade",'ProductLanguage|1033','ProductName|Luma','ProductVersion|2.0.3','Manufacturer|Luma','ARPCOMMENTS|Independent desktop client for Jellyfin','SecureCustomProperties|OLDERLUMA;NEWERLUMA')
Import-LumaTable Directory 'Directory|Directory_Parent|DefaultDir' 's72|S72|l255' Directory @('TARGETDIR||SourceDir','LocalAppDataFolder|TARGETDIR|.','Programs|LocalAppDataFolder|Programs','INSTALLDIR|Programs|Luma','ProgramMenuFolder|TARGETDIR|.')
Import-LumaTable Component 'Component|ComponentId|Directory_|Attributes|Condition|KeyPath' 's72|S38|s72|i2|S255|S72' Component @('Client|{EB3F1521-8674-4978-BDB7-F73B19BA0794}|INSTALLDIR|260||Installed')
Import-LumaTable Registry 'Registry|Root|Key|Name|Value|Component_' 's72|i2|l255|L255|L0|s72' Registry @('Installed|1|Software\Luma\Setup|Version|[ProductVersion]|Client')
Import-LumaTable Feature 'Feature|Feature_Parent|Title|Description|Display|Level|Directory_|Attributes' 's38|S38|L64|L255|I2|i2|S72|i2' Feature @('Luma||Luma|Luma for Jellyfin|1|1|INSTALLDIR|0')
Import-LumaTable FeatureComponents 'Feature_|Component_' 's38|s72' 'Feature_|Component_' @('Luma|Client')
Import-LumaTable File 'File|Component_|FileName|FileSize|Version|Language|Attributes|Sequence' 's72|s72|l255|i4|S72|S20|I2|i4' File @("Luma.exe|Client|Luma.exe|$($exe.Length)|2.0.3.0|2057|16896|1")
Import-LumaTable Media 'DiskId|LastSequence|DiskPrompt|Cabinet|VolumeLabel|Source' 'i2|i4|L64|S255|S32|S72' DiskId @('1|1||#Luma.cab||')
Import-LumaTable Shortcut 'Shortcut|Directory_|Name|Component_|Target|Arguments|Description|Hotkey|Icon_|IconIndex|ShowCmd|WkDir|DisplayResourceDLL|DisplayResourceId|DescriptionResourceDLL|DescriptionResourceId' 's72|s72|l128|s72|s72|S255|L255|I2|S72|I2|I2|S72|S255|I2|S255|I2' Shortcut @('StartLuma|ProgramMenuFolder|Luma|Client|[#Luma.exe]||Luma for Jellyfin||||1|INSTALLDIR||||')
Import-LumaTable Upgrade 'UpgradeCode|VersionMin|VersionMax|Language|Attributes|Remove|ActionProperty' 's38|S20|S20|S255|i4|S255|s72' 'UpgradeCode|VersionMin|VersionMax|Language|Attributes' @("$upgrade||2.0.3||1||OLDERLUMA","$upgrade|2.0.3|||2||NEWERLUMA")
Import-LumaTable LaunchCondition 'Condition|Description' 's255|l255' Condition @('Installed OR (VersionNT64 AND VersionNT >= 603)|Luma requires 64-bit Windows.','Installed OR NOT NEWERLUMA|A newer version of Luma is already installed.')
$seq=@('FindRelatedProducts||25','LaunchConditions||100','CostInitialize||800','FileCost||900','CostFinalize||1000','InstallValidate||1400','InstallInitialize||1500','RemoveExistingProducts|OLDERLUMA|1510','ProcessComponents||1600','UnpublishFeatures||1800','RemoveRegistryValues||2600','RemoveShortcuts||3200','RemoveFiles||3500','InstallFiles||4000','CreateShortcuts||4500','WriteRegistryValues||5000','RegisterUser||6000','RegisterProduct||6100','PublishFeatures||6300','PublishProduct||6400','InstallFinalize||6600')
Import-LumaTable InstallExecuteSequence 'Action|Condition|Sequence' 's72|S255|I2' Action $seq
Import-LumaTable AdminExecuteSequence 'Action|Condition|Sequence' 's72|S255|I2' Action @('CostInitialize||800','FileCost||900','CostFinalize||1000','InstallValidate||1400','InstallInitialize||1500','InstallAdminPackage||3900','InstallFiles||4000','InstallFinalize||6600')
Import-LumaTable TextStyle 'TextStyle|FaceName|Size|Color|StyleBits' 's72|l32|i2|I4|I2' TextStyle @('Body|Segoe UI|9|2631720|0','Heading|Segoe UI|17|5393441|1','Accent|Segoe UI|10|7885824|1')
Import-LumaTable Dialog 'Dialog|HCentering|VCentering|Width|Height|Attributes|Title|Control_First|Control_Default|Control_Cancel' 's72|i2|i2|i2|i2|i4|L128|s50|S50|S50' Dialog @('Welcome|50|50|340|198|3|Luma Setup|Install|Install|Cancel','Complete|50|50|340|155|3|Luma Setup|Finish|Finish|Finish')
Import-LumaTable Control 'Dialog_|Control|Type|X|Y|Width|Height|Attributes|Property|Text|Control_Next|Help' 's72|s50|s20|i2|i2|i2|i2|i4|S50|L0|S50|L50' 'Dialog_|Control' @(
'Welcome|Brand|Text|20|14|290|15|3||{\Accent}L U M A      /      2.0.3||',
'Welcome|Title|Text|20|34|300|30|3||{\Heading}Install Luma for Windows||',
'Welcome|Body|Text|20|70|298|60|3||Luma will be installed for your account and added to your Start menu. Your existing settings will be kept. Leave Jellyfin Media Player installed for video playback.||',
'Welcome|Path|Text|20|132|307|24|3||[INSTALLDIR]||',
'Welcome|Rule|Line|0|157|340|1|1||||',
'Welcome|Install|PushButton|172|167|72|20|3||&Install|Cancel|',
'Welcome|Cancel|PushButton|250|167|72|20|3||Cancel|Install|',
'Complete|Done|Text|20|22|305|30|3||{\Heading}Luma is ready||',
'Complete|Body|Text|20|62|300|40|3||Open Luma from the Start menu to connect to Jellyfin.||',
'Complete|Finish|PushButton|250|122|72|20|3||&Finish|Finish|')
Import-LumaTable ControlEvent 'Dialog_|Control_|Event|Argument|Condition|Ordering' 's72|s50|s50|l255|S255|I2' 'Dialog_|Control_|Event|Argument|Condition' @('Welcome|Install|EndDialog|Return|1|1','Welcome|Cancel|EndDialog|Exit|1|1','Complete|Finish|EndDialog|Return|1|1')
Import-LumaTable InstallUISequence 'Action|Condition|Sequence' 's72|S255|I2' Action @('FindRelatedProducts||25','LaunchConditions||100','CostInitialize||800','FileCost||900','CostFinalize||1000','Welcome|NOT Installed AND NOT REMOVE|1200','ExecuteAction||1300','Complete|NOT Installed AND NOT REMOVE|-1')
$view=Invoke-MsiMethod $db OpenView @('INSERT INTO `_Streams` (`Name`, `Data`) VALUES (?, ?)')
$record=Invoke-MsiMethod $wi CreateRecord @([int]2)
$record.GetType().InvokeMember('StringData','SetProperty',$null,$record,@([int]1,'Luma.cab'))
Invoke-MsiMethod $record SetStream @([int]2,"$dir\Luma.cab")
Invoke-MsiMethod $view Execute @($record)
Invoke-MsiMethod $view Close
Invoke-MsiMethod $db Commit
foreach($o in $view,$record,$summary,$db,$wi){[void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($o)}
Pop-Location
Copy-Item $msi $out -Force

#define MyAppName "Dynamic Island RU"
#define MyAppVersion "0.1.0 Beta Fixed 11"
#define MyAppPublisher "Dynamic Island RU"
#define MyAppExeName "DynamicIslandRU.exe"

[Setup]
AppId={{B1A65F2E-3D67-4C8A-8E9B-4D9A5A1C7111}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={localappdata}\Programs\DynamicIslandRU
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
MinVersion=10.0
OutputDir=..\dist-installer
OutputBaseFilename=DynamicIslandRU-0.1.0-Beta-Fixed-11-Setup
SetupIconFile=..\assets\Dynamic_Island_RU.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
Uninstallable=yes
VersionInfoVersion=0.1.0.11
VersionInfoCompany={#MyAppPublisher}
VersionInfoDescription=Установщик Dynamic Island RU
VersionInfoProductName={#MyAppName}
VersionInfoProductVersion={#MyAppVersion}

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[Tasks]
Name: "desktopicon"; Description: "Создать ярлык на рабочем столе"; GroupDescription: "Дополнительные ярлыки:"; Flags: unchecked

[Files]
Source: "..\dist\DynamicIslandRU\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\README.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; IconFilename: "{app}\assets\Dynamic_Island_RU.ico"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; IconFilename: "{app}\assets\Dynamic_Island_RU.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Запустить Dynamic Island RU"; WorkingDir: "{app}"; Flags: postinstall nowait skipifsilent

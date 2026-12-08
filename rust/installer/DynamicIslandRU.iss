#define AppName "Dynamic Island RU"
#ifndef AppVersion
  #define AppVersion "0.1.0-alpha.3"
#endif
#define AppPublisher "Dem1seRem1se"
#define AppExeName "DynamicIslandRU.exe"

[Setup]
AppId={{8E4C61A8-7D17-4E1A-A9F8-2BDA4E58D911}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
DefaultDirName={localappdata}\Programs\DynamicIslandRU-Rust
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
MinVersion=10.0
OutputDir=output
OutputBaseFilename=DynamicIslandRU-Setup-win-x64
SetupIconFile=..\..\assets\Dynamic_Island_RU.ico
UninstallDisplayIcon={app}\{#AppExeName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=force
RestartApplications=no
Uninstallable=yes

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[Tasks]
Name: "desktopicon"; Description: "Создать ярлык на рабочем столе"; GroupDescription: "Дополнительные ярлыки:"; Flags: unchecked

[Files]
Source: "..\target\release\dynamic-island-ru.exe"; DestDir: "{app}"; DestName: "{#AppExeName}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExeName}"; WorkingDir: "{app}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExeName}"; Description: "Запустить Dynamic Island RU"; WorkingDir: "{app}"; Flags: postinstall nowait skipifsilent

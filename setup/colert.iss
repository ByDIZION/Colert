; Установщик Colert для Inno Setup 6. Собирает его GitHub, вручную: iscc /DAppVersion=0.5.0 setup\colert.iss
#ifndef AppVersion
  #error Укажите версию: /DAppVersion=0.5.0
#endif
#ifndef Exe
  #define Exe "..\target\release\colert.exe"
#endif

[Setup]
; Этот номер знает и сам Colert (src/app/setup.rs). Менять его нельзя: пропадёт связь с установленными копиями.
AppId={{7C0E1E27-5C1D-4B52-9C0B-C01E27D1210A}
AppName=Colert
AppVersion={#AppVersion}
AppVerName=Colert
AppPublisher=ByDIZION
AppPublisherURL=https://github.com/ByDIZION/Colert
AppSupportURL=https://discord.gg/6fXSvrYB5m
VersionInfoVersion={#AppVersion}
VersionInfoDescription=Colert Setup
; Права администратора не нужны: всё лежит у пользователя.
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\Colert
DisableProgramGroupPage=yes
DisableReadyPage=yes
DisableDirPage=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\target\setup
OutputBaseFilename=Colert-Setup
SetupIconFile=..\src\assets\colert.ico
UninstallDisplayIcon={app}\colert.exe
UninstallDisplayName=Colert
WizardStyle=modern
WizardSizePercent=100
Compression=lzma2/max
SolidCompression=yes
; Colert закрываем сами, см. ниже: ему надо остановить плагины.
CloseApplications=no

[Languages]
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
ru.Autostart=Запускать вместе с Windows
en.Autostart=Start with Windows
ru.StillRunning=Colert не закрылся. Закройте его правым щелчком по значку у часов и повторите установку.
en.StillRunning=Colert did not close. Close it by right-clicking its icon by the clock and run Setup again.
ru.Closing=Colert останавливает плагины
en.Closing=Colert is stopping its plugins

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "autostart"; Description: "{cm:Autostart}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "colert.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Colert"; Filename: "{app}\colert.exe"
Name: "{userdesktop}\Colert"; Filename: "{app}\colert.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\colert.exe"; Description: "{cm:LaunchProgram,Colert}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Останавливает плагины, возвращает Windows прежний вид и стирает данные.
Filename: "{app}\colert.exe"; Parameters: "--uninstall --quiet"; Flags: waituntilterminated; RunOnceId: "Clean"

[UninstallDelete]
; После обновления рядом мог остаться прежний файл.
Type: files; Name: "{app}\colert.old"
Type: dirifempty; Name: "{app}"

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Tray: HWND;
  Left: Integer;
begin
  Result := '';
  Tray := FindWindowByClassName('ColertTray');
  if Tray = 0 then
    exit;
  WizardForm.PreparingLabel.Caption := CustomMessage('Closing');
  WizardForm.PreparingLabel.Visible := True;
  { То же, что «Выход» в меню значка. Так понимают все версии. }
  PostMessage(Tray, $0111, 2, 0);
  Left := 300;
  while (FindWindowByClassName('ColertTray') <> 0) and (Left > 0) do
  begin
    Sleep(100);
    Left := Left - 1;
  end;
  if Left = 0 then
    Result := CustomMessage('StillRunning')
  else
    Sleep(500);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    { Если автозапуск уже включён, он должен вести к новой копии. }
    if WizardIsTaskSelected('autostart') or RegValueExists(HKCU, RunKey, 'Colert') then
      RegWriteStringValue(HKCU, RunKey, 'Colert', '"' + ExpandConstant('{app}\colert.exe') + '" --background');
    { Запись от пробной сборки 0.4.0, которая ставила себя сама. }
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\Colert');
  end;
end;

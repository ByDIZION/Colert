; Установщик Colert для Inno Setup 6.7 или новее. Собирает его GitHub, вручную: iscc /DAppVersion=0.5.0 setup\colert.iss
; Окно своё: обычные страницы мастера спрятаны, всё нарисовано поверх (раздел Code). Картинки делает art\draw.py.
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
DisableWelcomePage=yes
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\target\setup
OutputBaseFilename=Colert-Setup
SetupIconFile=..\src\assets\colert.ico
UninstallDisplayIcon={app}\colert.exe
UninstallDisplayName=Colert
WizardStyle=modern dark windows11 hidebevels
WizardBackColor=$1C1815
WizardBackImageFile=art\back.png
WizardBackImageOpacity=255
WizardImageFile=
WizardSmallImageFile=
Compression=lzma2/max
SolidCompression=yes
; Colert закрываем сами, см. ниже: ему надо остановить плагины.
CloseApplications=no

[Languages]
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
ru.Tagline=Плагины и утилиты для Windows
en.Tagline=Plugins and utilities for Windows
ru.Keeps=Плагины и настройки останутся на месте
en.Keeps=Your plugins and settings stay in place
ru.Shortcut=Ярлык на рабочем столе
en.Shortcut=Desktop shortcut
ru.Autostart=Запускать вместе с Windows
en.Autostart=Start with Windows
ru.Folder=Изменить папку
en.Folder=Change folder
ru.Install=Установить
en.Install=Install
ru.Update=Обновить
en.Update=Update
ru.Working=Устанавливаю
en.Working=Installing
ru.Done=Готово
en.Done=All set
ru.DoneHint=Colert установлен. Его значок появится у часов.
en.DoneHint=Colert is installed. Its icon will appear by the clock.
ru.Launch=Запустить Colert
en.Launch=Launch Colert
ru.Close=Закрыть
en.Close=Close
ru.StillRunning=Colert не закрылся. Закройте его правым щелчком по значку у часов и повторите.
en.StillRunning=Colert did not close. Right-click its icon by the clock, quit it and try again.

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "colert.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "art\button.png"; Flags: dontcopy
Source: "art\plain.png"; Flags: dontcopy
Source: "art\on.png"; Flags: dontcopy
Source: "art\off.png"; Flags: dontcopy
Source: "art\track.png"; Flags: dontcopy
Source: "art\fill.png"; Flags: dontcopy
Source: "..\src\assets\colert.png"; Flags: dontcopy

[Icons]
Name: "{userprograms}\Colert"; Filename: "{app}\colert.exe"
Name: "{userdesktop}\Colert"; Filename: "{app}\colert.exe"; Check: WantsShortcut

[UninstallRun]
; Останавливает плагины, возвращает Windows прежний вид и стирает данные.
Filename: "{app}\colert.exe"; Parameters: "--uninstall --quiet"; Flags: waituntilterminated; RunOnceId: "Clean"

[UninstallDelete]
; Прежний файл после обновления и копия установщика для кнопки «Переустановить».
Type: files; Name: "{app}\colert.old"
Type: files; Name: "{app}\Colert-Setup.exe"
Type: dirifempty; Name: "{app}"

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  AppKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{7C0E1E27-5C1D-4B52-9C0B-C01E27D1210A}_is1';
  PageWidth = 580;
  PageHeight = 400;
  White = $EAEEED;
  Gray = $ACA59D;
  Ink = $05141D;
  Amber = $3CA6F4;
  Raised = $37302A;

var
  MainPage: TWizardPage;
  Logo, Track, Fill: TBitmapImage;
  Title, Hint, IconText, AutoText, PathText, FolderLink, MainText, OtherText: TNewStaticText;
  IconBox, AutoBox, MainButton, OtherButton: TBitmapButton;
  Shortcut, Autostart, Launch, Before: Boolean;

function WantsShortcut: Boolean;
begin
  Result := Shortcut;
end;

function HasParam(const Name: String): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
    if CompareText(ParamStr(I), Name) = 0 then
      Result := True;
end;

{ Работающий Colert закрывается так же, как по «Выход» в меню значка. Так понимают все версии. }
function CloseColert: Boolean;
var
  Tray: HWND;
  Left: Integer;
begin
  Tray := FindWindowByClassName('ColertTray');
  Left := 300;
  if Tray <> 0 then
  begin
    PostMessage(Tray, $0111, 2, 0);
    while (FindWindowByClassName('ColertTray') <> 0) and (Left > 0) do
    begin
      Sleep(100);
      Left := Left - 1;
    end;
    Sleep(500);
  end;
  Result := Left > 0;
end;

procedure Picture(Image: TBitmapImage; const Name: String; X, Y, W, H: Integer);
begin
  Image.Parent := WizardForm;
  Image.PngImage.LoadFromFile(ExpandConstant('{tmp}\') + Name);
  Image.Stretch := True;
  Image.BackColor := clNone;
  Image.SetBounds(ScaleX(X), ScaleY(Y), ScaleX(W), ScaleY(H));
end;

procedure Button(Box: TBitmapButton; const Name, Caption: String; X, Y, W, H: Integer; Click: TNotifyEvent);
begin
  Box.Parent := WizardForm;
  Box.PngImage.LoadFromFile(ExpandConstant('{tmp}\') + Name);
  Box.Stretch := True;
  Box.Caption := Caption;
  Box.Hint := Caption;
  Box.Cursor := crHand;
  Box.SetBounds(ScaleX(X), ScaleY(Y), ScaleX(W), ScaleY(H));
  Box.OnClick := Click;
end;

procedure Words(Text: TNewStaticText; const Caption: String; X, Y, Size, Color: Integer; Bold: Boolean);
begin
  Text.Parent := WizardForm;
  { Цвет букв свой, а фон прозрачный, как у стиля. }
  Text.StyleElements := [seClient, seBorder];
  Text.Font.Name := 'Segoe UI';
  Text.Font.Size := Size;
  if Bold then
    Text.Font.Style := [fsBold];
  Text.Font.Color := Color;
  Text.Caption := Caption;
  Text.Left := ScaleX(X);
  Text.Top := ScaleY(Y);
end;

{ Надпись посередине кнопки. }
procedure Center(Text: TNewStaticText; Box: TBitmapButton; const Caption: String);
begin
  Text.Caption := Caption;
  Text.Left := Box.Left + (Box.Width - Text.Width) div 2;
  Text.Top := Box.Top + (Box.Height - Text.Height) div 2;
  Box.Caption := Caption;
  Text.BringToFront;
end;

{ Фон у надписи того же цвета, что и кнопка: прозрачной стиль сделал бы её под цвет окна. }
procedure OnButton(Text: TNewStaticText; Color: Integer);
begin
  Text.StyleElements := [];
  Text.ParentColor := False;
  Text.Color := Color;
end;

procedure ShowChoice(Box: TBitmapButton; Checked: Boolean);
begin
  if Checked then
    Box.PngImage.LoadFromFile(ExpandConstant('{tmp}\on.png'))
  else
    Box.PngImage.LoadFromFile(ExpandConstant('{tmp}\off.png'));
end;

procedure IconClick(Sender: TObject);
begin
  Shortcut := not Shortcut;
  ShowChoice(IconBox, Shortcut);
end;

procedure AutoClick(Sender: TObject);
begin
  Autostart := not Autostart;
  ShowChoice(AutoBox, Autostart);
end;

procedure FolderClick(Sender: TObject);
var
  Dir: String;
begin
  Dir := WizardForm.DirEdit.Text;
  if BrowseForFolder(CustomMessage('Folder'), Dir, True) then
  begin
    if CompareText(ExtractFileName(RemoveBackslashUnlessRoot(Dir)), 'Colert') <> 0 then
      Dir := AddBackslash(Dir) + 'Colert';
    WizardForm.DirEdit.Text := Dir;
    PathText.Caption := MinimizePathName(Dir, PathText.Font, ScaleX(520));
  end;
end;

procedure MainClick(Sender: TObject);
begin
  Launch := WizardForm.CurPageID = wpFinished;
  WizardForm.NextButton.OnClick(WizardForm.NextButton);
end;

procedure OtherClick(Sender: TObject);
begin
  Launch := False;
  WizardForm.NextButton.OnClick(WizardForm.NextButton);
end;

procedure InitializeWizard;
var
  Files: TArrayOfString;
  I: Integer;
  Go: String;
begin
  Files := ['button.png', 'plain.png', 'on.png', 'off.png', 'track.png', 'fill.png', 'colert.png'];
  for I := 0 to GetArrayLength(Files) - 1 do
    ExtractTemporaryFile(Files[I]);
  MainPage := CreateCustomPage(wpWelcome, '', '');

  { Обычные страницы остаются, но за краем окна: на них опирается сам Inno Setup. }
  WizardForm.ClientWidth := ScaleX(PageWidth);
  WizardForm.ClientHeight := ScaleY(PageHeight);
  WizardForm.Position := poScreenCenter;
  WizardForm.OuterNotebook.Left := -ScaleX(4000);
  WizardForm.CancelButton.Left := -ScaleX(4000);
  WizardForm.BackButton.Left := -ScaleX(4000);
  WizardForm.NextButton.Left := -ScaleX(4000);

  Before := RegKeyExists(HKCU, AppKey);
  Shortcut := (not Before) or FileExists(ExpandConstant('{userdesktop}\Colert.lnk'));
  Autostart := (not Before) or RegValueExists(HKCU, RunKey, 'Colert');

  Logo := TBitmapImage.Create(WizardForm);
  Picture(Logo, 'colert.png', 36, 40, 76, 76);
  Title := TNewStaticText.Create(WizardForm);
  Words(Title, 'Colert', 132, 44, 24, White, True);
  Hint := TNewStaticText.Create(WizardForm);
  Words(Hint, CustomMessage('Tagline'), 134, 90, 10, Gray, False);
  if Before then
    Hint.Caption := CustomMessage('Keeps');

  IconBox := TBitmapButton.Create(WizardForm);
  Button(IconBox, 'on.png', CustomMessage('Shortcut'), 38, 160, 22, 22, @IconClick);
  ShowChoice(IconBox, Shortcut);
  IconText := TNewStaticText.Create(WizardForm);
  Words(IconText, CustomMessage('Shortcut'), 72, 161, 10, White, False);
  IconText.OnClick := @IconClick;
  AutoBox := TBitmapButton.Create(WizardForm);
  Button(AutoBox, 'on.png', CustomMessage('Autostart'), 38, 196, 22, 22, @AutoClick);
  ShowChoice(AutoBox, Autostart);
  AutoText := TNewStaticText.Create(WizardForm);
  Words(AutoText, CustomMessage('Autostart'), 72, 197, 10, White, False);
  AutoText.OnClick := @AutoClick;

  PathText := TNewStaticText.Create(WizardForm);
  Words(PathText, '', 38, 244, 9, Gray, False);
  PathText.Caption := MinimizePathName(WizardForm.DirEdit.Text, PathText.Font, ScaleX(500));
  FolderLink := TNewStaticText.Create(WizardForm);
  Words(FolderLink, CustomMessage('Folder'), 38, 266, 9, White, False);
  FolderLink.Font.Style := [fsUnderline];
  FolderLink.Cursor := crHand;
  FolderLink.OnClick := @FolderClick;
  FolderLink.Visible := not Before;

  Track := TBitmapImage.Create(WizardForm);
  Picture(Track, 'track.png', 38, 200, 504, 8);
  Track.Visible := False;
  Fill := TBitmapImage.Create(WizardForm);
  Picture(Fill, 'fill.png', 38, 200, 1, 8);
  Fill.Visible := False;

  MainButton := TBitmapButton.Create(WizardForm);
  Button(MainButton, 'button.png', '', 38, 322, 200, 44, @MainClick);
  MainText := TNewStaticText.Create(WizardForm);
  Words(MainText, '', 0, 0, 11, Ink, True);
  OnButton(MainText, Amber);
  MainText.OnClick := @MainClick;
  MainText.Cursor := crHand;
  Go := CustomMessage('Install');
  if Before then
    Go := CustomMessage('Update');
  Center(MainText, MainButton, Go);
  OtherButton := TBitmapButton.Create(WizardForm);
  Button(OtherButton, 'plain.png', CustomMessage('Close'), 250, 322, 140, 44, @OtherClick);
  OtherButton.Visible := False;
  OtherText := TNewStaticText.Create(WizardForm);
  Words(OtherText, '', 0, 0, 11, White, False);
  OnButton(OtherText, Raised);
  OtherText.OnClick := @OtherClick;
  OtherText.Cursor := crHand;
  Center(OtherText, OtherButton, CustomMessage('Close'));
  OtherText.Visible := False;
end;

procedure CurPageChanged(CurPageID: Integer);
var
  Main, Work, Done: Boolean;
begin
  Main := CurPageID = MainPage.ID;
  Done := CurPageID = wpFinished;
  Work := (CurPageID = wpPreparing) or (CurPageID = wpInstalling);
  IconBox.Visible := Main;
  IconText.Visible := Main;
  AutoBox.Visible := Main;
  AutoText.Visible := Main;
  PathText.Visible := Main;
  FolderLink.Visible := Main and not Before;
  Track.Visible := Work;
  Fill.Visible := Work;
  MainButton.Visible := Main or Done;
  MainText.Visible := Main or Done;
  OtherButton.Visible := Done;
  OtherText.Visible := Done;
  if Work then
    Hint.Caption := CustomMessage('Working');
  if Done then
  begin
    Title.Caption := CustomMessage('Done');
    Hint.Caption := CustomMessage('DoneHint');
    Center(MainText, MainButton, CustomMessage('Launch'));
    { Enter запускает Colert, как и большая кнопка. }
    Launch := True;
  end;
  { Enter нажимает обычную кнопку за краем окна, а рамки фокуса на нарисованной не видно. }
  if (Main or Done) and not WizardSilent and WizardForm.NextButton.CanFocus then
    WizardForm.ActiveControl := WizardForm.NextButton;
end;

procedure CurInstallProgressChanged(CurProgress, MaxProgress: Integer);
begin
  if MaxProgress > 0 then
    Fill.Width := ScaleX(504) * (CurProgress div 1024) div (MaxProgress div 1024 + 1);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  while not CloseColert do
    if WizardSilent or (MsgBox(CustomMessage('StillRunning'), mbError, MB_RETRYCANCEL) <> IDRETRY) then
    begin
      Result := CustomMessage('StillRunning');
      exit;
    end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  App: String;
  Code: Integer;
begin
  App := ExpandConstant('{app}\colert.exe');
  if CurStep = ssPostInstall then
  begin
    if Autostart then
      RegWriteStringValue(HKCU, RunKey, 'Colert', '"' + App + '" --background')
    else
      RegDeleteValue(HKCU, RunKey, 'Colert');
    if not Shortcut then
      DeleteFile(ExpandConstant('{userdesktop}\Colert.lnk'));
    { Удаление из списка программ Windows открывает вопрос в самом Colert: удалить или переустановить. }
    RegWriteStringValue(HKCU, AppKey, 'UninstallString', '"' + App + '" --leave');
    { Копия установщика для кнопки «Переустановить». }
    CopyFile(ExpandConstant('{srcexe}'), ExpandConstant('{app}\Colert-Setup.exe'), False);
    { Запись от пробной сборки 0.4.0, которая ставила себя сама. }
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\Colert');
  end;
  if (CurStep = ssDone) and ((Launch and not WizardSilent) or HasParam('/REINSTALL')) then
    Exec(App, '', ExpandConstant('{app}'), SW_SHOWNORMAL, ewNoWait, Code);
end;

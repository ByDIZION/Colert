# Запускает собранный Colert с включённым Защитником, создаёт плагин в мастерской и сообщает, что нашёл антивирус.
# Итог виден на странице сборки в разделе Annotations. Срабатывание сборку не останавливает, но заметно сразу.
$ErrorActionPreference = "Continue"
$exe = "$PWD\target\release\colert.exe"
function Say($kind, $text) { "::$kind::$(($text | Out-String).Trim() -replace '%','%25' -replace "`r",'' -replace "`n",'%0A')" }

# После включения служба Защитника перезапускается и какое-то время не отвечает.
function Retry($what, [scriptblock]$do) {
    for ($i = 1; $i -le 8; $i++) {
        try { return & $do } catch { $why = $_; Start-Sleep 10 }
    }
    Say "warning" "${what}: $why"
}
Retry "Исключения" { $old = (Get-MpPreference -ErrorAction Stop).ExclusionPath; if ($old) { Remove-MpPreference -ExclusionPath $old -ErrorAction Stop } }
Retry "Включение защиты" { Set-MpPreference -DisableRealtimeMonitoring $false -MAPSReporting Advanced -SubmitSamplesConsent NeverSend -ErrorAction Stop }
Retry "Обновление баз" { Update-MpSignature -ErrorAction Stop }
$s = Retry "Состояние" { Get-MpComputerStatus -ErrorAction Stop }
Say "notice" "Защитник: режим $($s.AMRunningMode), защита в реальном времени $($s.RealTimeProtectionEnabled), базы $($s.AntivirusSignatureVersion)"

Add-Type @"
using System;using System.Runtime.InteropServices;
public class Ui{
[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string c,string t);
[DllImport("user32.dll")]public static extern bool ClientToScreen(IntPtr h,ref P p);
[DllImport("user32.dll")]public static extern bool SetCursorPos(int x,int y);
[DllImport("user32.dll")]public static extern bool SetForegroundWindow(IntPtr h);
[DllImport("user32.dll")]public static extern void mouse_event(uint f,uint x,uint y,uint d,IntPtr e);
public struct P{public int x,y;}
public static void Click(IntPtr h,int x,int y){var p=new P{x=x,y=y};ClientToScreen(h,ref p);SetCursorPos(p.x,p.y);System.Threading.Thread.Sleep(300);mouse_event(2,0,0,0,IntPtr.Zero);System.Threading.Thread.Sleep(80);mouse_event(4,0,0,0,IntPtr.Zero);System.Threading.Thread.Sleep(700);}}
"@
Add-Type -AssemblyName System.Windows.Forms
Set-DisplayResolution -Width 1920 -Height 1080 -Force; Start-Sleep 3
$env:COLERT_HOME = "$env:RUNNER_TEMP\colert-home"
New-Item -ItemType Directory -Force $env:COLERT_HOME | Out-Null
Set-Content "$env:COLERT_HOME\settings.json" '{"install_offered":true}'  # иначе окно закроет вопрос об установке
$app = Start-Process $exe -PassThru
Start-Sleep 12
$w = [Ui]::FindWindow([NullString]::Value, "Colert"); [Ui]::SetForegroundWindow($w) | Out-Null
[Ui]::Click($w, 90, 248); [Ui]::Click($w, 420, 203); [System.Windows.Forms.SendKeys]::SendWait("my-test{ENTER}")
Start-Sleep 25
$made = Test-Path "$env:COLERT_HOME\drafts\my-test.cpp"
$text = "Мастерская: файл создан $made, Colert работает $(-not $app.HasExited)"
if (Test-Path "$env:COLERT_HOME\crash.log") { $text += "`n" + (Get-Content -Raw "$env:COLERT_HOME\crash.log") }
Say $(if ($made -and -not $app.HasExited) { "notice" } else { "warning" }) $text

# Ставим и запускаем утилиту: она скачивает движок и работает с adb, и антивирусы к этому внимательны.
[Ui]::SetForegroundWindow($w) | Out-Null; [Ui]::Click($w, 90, 204)
[Ui]::Click($w, 285, 43); [System.Windows.Forms.SendKeys]::SendWait("android"); Start-Sleep 1
function Press-First($done) { foreach ($y in 280, 308, 336) { [Ui]::Click($w, 560, $y); Start-Sleep 4; if (Test-Path $done) { return } } }
$id = "android-screen"; $dll = "$env:COLERT_HOME\installed\$id\main.dll"
Press-First "$env:COLERT_HOME\staging\$id.new"
for ($i = 0; $i -lt 60 -and -not (Test-Path $dll); $i++) { Start-Sleep 10 }
Start-Sleep 5; [Ui]::SetForegroundWindow($w) | Out-Null
Press-First "$env:COLERT_HOME\data\$id"
Start-Sleep 60
$engine = Test-Path "$env:COLERT_HOME\data\$id\scrcpy-win64-v5.2\adb.exe"
$log = Get-Content -Raw "$env:COLERT_HOME\data\$id\output.log" -ErrorAction SilentlyContinue
$text = "Утилита: установлена $(Test-Path $dll), движок на месте $engine, Colert работает $(-not $app.HasExited), процессов $(@(Get-Process colert -ErrorAction SilentlyContinue).Count)`n$(($log -split "`n" | Select-Object -Last 3) -join "`n")"
Say $(if ($engine -and -not $app.HasExited) { "notice" } else { "warning" }) $text
if (-not $app.HasExited) { $app.Kill() }

Retry "Проверка файла" { Start-MpScan -ScanType CustomScan -ScanPath (Split-Path $exe) -ErrorAction Stop }
$found = Retry "Журнал" { Get-MpThreatDetection -ErrorAction Stop } | ForEach-Object { $id = $_.ThreatID; "$((Get-MpThreat -ThreatID $id).ThreatName): $($_.Resources -join ', ')" }
if ($found) { Say "warning" "Защитник сработал:`n$($found -join "`n")" } else { Say "notice" "Защитник ничего не нашёл" }
Say "notice" "SHA-256 colert.exe: $((Get-FileHash $exe -ErrorAction SilentlyContinue).Hash)"
if (-not (Test-Path $exe)) { Say "error" "Защитник удалил colert.exe" }
exit 0

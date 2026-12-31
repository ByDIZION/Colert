import sys; sys.path.insert(0,'ci')
from lib import *
import uiautomation as A
def ps(c): return subprocess.run(['powershell','-c',c],capture_output=True,text=True,errors='replace').stdout
say(ps("$k=Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion'; $k.ProductName+' '+$k.DisplayVersion+' '+$k.CurrentBuild+'.'+$k.UBR"))
say(ps("query user; Get-Process explorer,LogonUI,dwm,sihost,ShellHost -EA 0 | select Name,Id,SessionId | ft | out-string; (Get-Process -Id $PID).SessionId; whoami; (Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon').Shell"))
root.withdraw(); 
ps("New-Item 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows\\OOBE' -Force | New-ItemProperty -Name DisablePrivacyExperience -Value 1 -PropertyType DWord -Force")
for i in range(4):
    u.SetCursorPos(867,656); wait(.4); u.mouse_event(2,0,0,0,0); wait(.1); u.mouse_event(4,0,0,0,0); wait(4); shot(f'o{i}',(0,0,1024,768))
    if win('Shell_TrayWnd') and i>1: break
say(subprocess.run(["ci/feat-arm.exe","61161244","59213768","61090762"],capture_output=True).stdout.decode("utf-8","replace")); wait(8); say(ps("Stop-Process -Name explorer -Force")); wait(12); shot('a0')
def tree(tag):
    bar=win('Shell_TrayWnd'); r=W.RECT(); t=u.FindWindowExW(bar,None,'TrayNotifyWnd',None); u.GetWindowRect(t,ctypes.byref(r)); say('==',tag,'TrayNotify',r.left,r.right)
    for c,d in A.WalkControl(A.ControlFromHandle(bar),maxDepth=9):
        q=c.BoundingRectangle; say(' '*d,c.ClassName,c.AutomationId,q.left,q.right)
try:
    tree('до'); d=os.path.abspath('ci/data/taskbar'); os.makedirs(d,exist_ok=True)
    p=subprocess.Popen([os.path.abspath('ci/host-arm.exe'),'--run',os.path.abspath('ci/taskbar-arm.dll')],stdin=subprocess.PIPE,stderr=open(out+'/taskbar.txt','ab'),env=dict(os.environ,COLERT_DATA_DIR=d,COLERT_LANG='ru'))
    wait(14); h=win('ColertTaskbarStyler'); say('окно',h); shot('a1'); click(h,250,130); wait(3); u.ShowWindow(h,0); wait(1); shot('a2'); tree('сияние'); stop(p,'taskbar'); wait(2); shot('a3')
except Exception as x: say(repr(x))

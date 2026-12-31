import sys; sys.path.insert(0,'ci')
from lib import *
import uiautomation as A
def ps(c): return subprocess.run(['powershell','-c',c],capture_output=True,text=True,errors='replace').stdout
say(ps("$k=Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion'; $k.ProductName+' '+$k.DisplayVersion+' '+$k.CurrentBuild+'.'+$k.UBR"))
say(ps("query user; Get-Process explorer,LogonUI,dwm,sihost,ShellHost -EA 0 | select Name,Id,SessionId | ft | out-string; (Get-Process -Id $PID).SessionId; whoami; (Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon').Shell"))
import struct
def ids(path):
    d=open(path,'rb').read(); n=len(d)//4; w=struct.unpack(f'<{n}I',d[:n*4]); f=set()
    for i in range(n):
        x=w[i]
        if x&0xFFE00000==0x52800000: # movz w
            for j in range(i+1,min(i+4,n)):
                y=w[j]
                if y&0xFFE00000==0x72A00000 and y&31==x&31: f.add(((y>>5)&0xffff)<<16|((x>>5)&0xffff)); break
        if 25_000_000<x<70_000_000: f.add(x)
    return {v for v in f if 25_000_000<v<70_000_000}
def enable():
    P=[]
    for g in (r'C:\Windows\SystemApps\MicrosoftWindows.Client.*\Taskbar.View.dll',r'C:\Windows\SystemApps\MicrosoftWindows.Client.*\SystemTray.dll',r'C:\Windows\SystemApps\MicrosoftWindows.Client.*\*Taskbar*.dll',r'C:\Program Files\WindowsApps\MicrosoftWindows.Client.*\*Taskbar*.dll',r'C:\Program Files\WindowsApps\MicrosoftWindows.Client.*\*SystemTray*.dll'): P+=glob.glob(g)
    P=[r'C:\Windows\System32\Taskbar.dll',r'C:\Windows\explorer.exe']+[q for q in sorted(set(P)) if 'Composer' not in q and 'Cross' not in q]; L=set()
    for q in P:
        i=ids(q); v=ps(f"(Get-Item '{q}').VersionInfo.FileVersion").strip(); say(q,v,len(i)); L|=i
    open("ids.txt","w").write("\n".join(map(str,sorted(L)))); r=subprocess.run(["ci/feat-arm.exe","ids.txt"],capture_output=True).stdout.decode('utf-8','replace'); open(out+'/feat.txt','w',encoding='utf-8').write(r); say('включено',len(L))
root.withdraw(); 
ps("New-Item 'HKLM:\\SOFTWARE\\Policies\\Microsoft\\Windows\\OOBE' -Force | New-ItemProperty -Name DisablePrivacyExperience -Value 1 -PropertyType DWord -Force")
for i in range(4):
    u.SetCursorPos(867,656); wait(.4); u.mouse_event(2,0,0,0,0); wait(.1); u.mouse_event(4,0,0,0,0); wait(4); shot(f'o{i}',(0,0,1024,768))
    if win('Shell_TrayWnd') and i>1: break
enable(); wait(8); say(ps("Stop-Process -Name explorer -Force")); wait(12); shot('a0')
def tree(tag):
    bar=win('Shell_TrayWnd'); r=W.RECT(); t=u.FindWindowExW(bar,None,'TrayNotifyWnd',None); u.GetWindowRect(t,ctypes.byref(r)); say('==',tag,'TrayNotify',r.left,r.right)
    for c,d in A.WalkControl(A.ControlFromHandle(bar),maxDepth=9):
        q=c.BoundingRectangle; say(' '*d,c.ClassName,c.AutomationId,q.left,q.right)
try:
    tree('до'); d=os.path.abspath('ci/data/taskbar'); os.makedirs(d,exist_ok=True)
    p=subprocess.Popen([os.path.abspath('ci/host-arm.exe'),'--run',os.path.abspath('ci/taskbar-arm.dll')],stdin=subprocess.PIPE,stderr=open(out+'/taskbar.txt','ab'),env=dict(os.environ,COLERT_DATA_DIR=d,COLERT_LANG='ru'))
    wait(14); h=win('ColertTaskbarStyler'); say('окно',h); shot('a1'); click(h,250,130); wait(3); u.ShowWindow(h,0); wait(1); shot('a2'); tree('сияние'); stop(p,'taskbar'); wait(2); shot('a3')
except Exception as x: say(repr(x))

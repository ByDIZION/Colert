import sys; sys.path.insert(0,'ci')
from lib import *
LWIN,ESC,SPACE=0x5B,0x1B,0x20
def one(t,f):
    try: f()
    except Exception as x: say(t,'ERR',repr(x))
def ps(c): return subprocess.run(['powershell','-c',c],capture_output=True,text=True,errors='replace').stdout
say(ps("$k=Get-ItemProperty 'HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion'; $k.CurrentBuild+'.'+$k.UBR"))
def main():
    b=run('taskbar'); wait(12); h=win('ColertTaskbarStyler'); u.ShowWindow(h,0); shot('t0'); click(h,60,180); wait(4); shot('t-frosty')
    n=run('notification-center'); wait(10); hn=win('ColertNotificationCenterStyler'); u.ShowWindow(hn,0)
    u.keybd_event(LWIN,0,0,0); key(SPACE); wait(1.5); shot('switch'); click(hn,60,180,4); shot('switch2'); u.keybd_event(LWIN,0,2,0); wait(1)
    s=run('start-menu'); wait(8); hs=win('ColertStartMenuStyler'); u.ShowWindow(hs,0); key(LWIN); wait(5); shot('start0'); click(hs,60,180); wait(4); shot('start1'); key(ESC); wait(1)
    subprocess.Popen(['explorer.exe','C:\\Windows']); wait(8); shot('e0'); e=run('file-explorer'); wait(12); he=win('ColertFileExplorerStyler'); u.ShowWindow(he,0); shot('e1'); click(he,60,180); wait(4); shot('e2')
    subprocess.Popen(['explorer.exe','shell:MyComputerFolder']); wait(8); shot('e3'); click(he,60,235); wait(4); shot('e4')
    for p,nm in ((e,'explorer'),(s,'start'),(n,'notif'),(b,'taskbar')): stop(p,nm)
    wait(3); shot('z')
one('main',main); crashes(); say(ps('Get-Process explorer,StartMenu*,Shell* | ft Name,Id,StartTime'))

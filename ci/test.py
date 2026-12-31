import sys; sys.path.insert(0,'ci')
from lib import *
import uiautomation as A
LWIN,N,ACT,ESC=0x5B,0x4E,0x41,0x1B
def one(f):
    say('==',f.__name__)
    try: f()
    except Exception as x: say(f.__name__,'ERR',repr(x))
def paper():
    Image.open('ci/paper.jpg').save('ci/paper.bmp'); u.SystemParametersInfoW(20,0,os.path.abspath('ci/paper.bmp'),3); root.withdraw(); wait(3)
def tray(tag):
    bar=win('Shell_TrayWnd'); r=W.RECT(); t=u.FindWindowExW(bar,None,'TrayNotifyWnd',None); u.GetWindowRect(t,ctypes.byref(r)); res=[]
    try:
        for c,d in A.WalkControl(A.ControlFromHandle(bar),maxDepth=8):
            if c.ClassName.startswith('SystemTray.') or c.AutomationId in('SystemTrayIcon','NotifyItemIcon','StartButton'):
                q=c.BoundingRectangle; res.append(f'{c.ClassName.split(".")[-1]}#{c.AutomationId}:{q.left}..{q.right}/{q.top}..{q.bottom}')
    except Exception as x: res.append(repr(x))
    say(tag,'TrayNotify',r.left,r.right,'|',' '.join(res))
def hover(tag,x,y=1056):
    u.SetCursorPos(x-3,y); wait(.3); u.SetCursorPos(x,y); wait(2.5); shot(tag,(1300,860,1920,1080)); u.SetCursorPos(900,500); wait(1)
def clickat(tag,x,y=1056):
    u.SetCursorPos(x,y); wait(.4); u.mouse_event(2,0,0,0,0); wait(.1); u.mouse_event(4,0,0,0,0); wait(3); shot(tag); key(ESC); wait(1)
def go():
    tray('до'); hover('h0',1860)
    p=run('taskbar'); wait(14); h=win('ColertTaskbarStyler'); click(h,250,130); u.ShowWindow(h,0); wait(2); tray('стиль')
    hover('h1',1610); clickat('c1',1610); hover('h2',1860); tray('после щелчка')
    key(LWIN); wait(2); key(ESC); wait(1); key(LWIN,ACT); wait(2); key(ESC); wait(1); key(LWIN,N); wait(2); key(ESC); wait(1); tray('после меню')
    for a in ('notepad','charmap'): subprocess.Popen('start "" '+a,shell=True); wait(2); tray(a)
    u.SystemParametersInfoW(20,0,os.path.abspath('ci/paper.bmp'),3); wait(3); tray('обои')
    # полноэкранное окно и назад
    root.deiconify(); root.geometry('1920x1080+0+0'); root.attributes('-topmost',True); wait(3); root.withdraw(); wait(3); tray('полный экран'); shot('b1',(0,1000,1920,1080))
    u.ChangeDisplaySettingsW(None,0); subprocess.run(['powershell','-c','Set-DisplayResolution -Width 1600 -Height 900 -Force; Start-Sleep 5; Set-DisplayResolution -Width 1920 -Height 1080 -Force']); wait(5); tray('разрешение'); shot('b2',(0,1000,1920,1080)); hover('h3',1610)
    stop(p,'taskbar'); wait(2); tray('конец')
for f in (paper,go): one(f)
crashes()

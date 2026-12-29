import sys; sys.path.insert(0,'ci')
from lib import *
import winreg
P=[(60,130),(250,130),(60,180),(250,180),(60,235),(250,235),(60,290),(250,290)]
LWIN,N,A,ESC=0x5B,0x4E,0x41,0x1B
def one(t,f):
    try: f()
    except Exception as x: say(t,'ERR',repr(x))
def battery():
    k=winreg.CreateKey(winreg.HKEY_CURRENT_USER,r'Software\WirelessBattery'); winreg.SetValueEx(k,'Language',0,winreg.REG_SZ,'ru')
    p=run('battery'); wait(22); found=[]
    CB=ctypes.WINFUNCTYPE(ctypes.c_bool,W.HWND,W.LPARAM)
    def f(h,l):
        q=W.DWORD(); u.GetWindowThreadProcessId(h,ctypes.byref(q))
        if q.value==p.pid:
            r=W.RECT(); u.GetWindowRect(h,ctypes.byref(r)); b=ctypes.create_unicode_buffer(300); u.GetClassNameW(h,b,300); t=ctypes.create_unicode_buffer(900); u.GetWindowTextW(h,t,900); say(b.value,r.left,r.top,r.right,r.bottom,u.IsWindowVisible(h),t.value[:120].replace('\n','|'))
            if u.IsWindowVisible(h) and r.right>r.left and r.top>=1030: found.append((r.left,r.top,r.right,r.bottom))
        return True
    u.EnumWindows(CB(f),0); u.EnumChildWindows(u.FindWindowW('Shell_TrayWnd',None),CB(f),0)
    shot('g-bar'); say(found)
    if found:
        x,y=(found[0][0]+found[0][2])//2,(found[0][1]+found[0][3])//2
        u.SetCursorPos(x-3,y); wait(.3); u.SetCursorPos(x,y); wait(3); shot('g-card')
        u.mouse_event(2,0,0,0,0); wait(.1); u.mouse_event(4,0,0,0,0); wait(2.5); shot('g-menu')
        for k in range(12): u.SetCursorPos(x-40-k%2,y-520+k); wait(.12)
        wait(2.5); shot('g-sub'); [u.SetCursorPos(x-40-k%2,y-420+k) or wait(.12) for k in range(12)]; wait(2.5); shot('g-sub2'); key(ESC); key(ESC); wait(1)
    p.stdin.write(b'open\n'); p.stdin.flush(); wait(5); shot('g-settings'); stop(p,'battery')
def styles():
    b=run('taskbar'); wait(14); h=win('ColertTaskbarStyler'); s=run('start-menu'); n=run('notification-center'); wait(10)
    hs=win('ColertStartMenuStyler'); hn=win('ColertNotificationCenterStyler')
    for q in (h,hs,hn): u.ShowWindow(q,0)
    def show(q,nm,x=560,y=140): u.SetWindowPos(q,0,x,y,0,0,1|4); u.ShowWindow(q,5); u.SetForegroundWindow(q); wait(2); shot(nm); u.ShowWindow(q,0)
    for i,nm in ((2,'t-frosty'),(4,'t-sunset'),(3,'t-ice'),(1,'t-glow')): click(h,*P[i]); wait(2); show(h,nm)
    click(h,*P[2]); 
    for i in (1,3,4): click(hs,*P[i],1); click(hn,*P[i],1); key(LWIN); wait(3); shot(f'p-start{i}'); key(ESC); wait(1); key(LWIN,N); wait(3); shot(f'p-notif{i}'); key(ESC); wait(1); key(LWIN,A); wait(3); shot(f'p-quick{i}'); key(ESC); wait(1)
    click(hs,*P[1],1); click(hn,*P[1],1); show(hs,'p-startwin'); show(hn,'p-notifwin')
    click(hs,400,410,2); key(LWIN); wait(3); shot('h-start'); key(ESC); wait(1)
    subprocess.run(['taskkill','/F','/IM','StartMenuExperienceHost.exe']); wait(9); key(LWIN); wait(6); shot('r-start'); key(ESC); wait(1)
    stop(s,'start'); stop(n,'notif'); stop(b,'taskbar'); wait(2); shot('z-end'); say(os.listdir(os.environ['TEMP']+'/Colert'))
one('battery',battery); one('styles',styles); crashes()

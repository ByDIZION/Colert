import sys,winreg; sys.path.insert(0,'ci')
from lib import *
import uiautomation as A
LWIN,N,ACT,ESC,ENTER,TAB=0x5B,0x4E,0x41,0x1B,0x0D,0x09
LOCAL=os.environ['LOCALAPPDATA']; APP=LOCAL+r'\Programs\Colert'; HOME=LOCAL+r'\Colert'; DESK=os.path.join(os.environ['USERPROFILE'],'Desktop')
def one(f):
    say('==',f.__name__); t=time.time()
    try: f()
    except Exception as x: say(f.__name__,'ERR',repr(x)); shot('err-'+f.__name__)
    say('   ',round(time.time()-t),'с')
def paper():
    Image.open('ci/paper.jpg').save('ci/paper.bmp'); u.SystemParametersInfoW(20,0,os.path.abspath('ci/paper.bmp'),3); root.withdraw(); wait(3)
def mouse(x,y,t=1.0,n=1):
    u.SetCursorPos(x,y); wait(.25)
    for _ in range(n): u.mouse_event(2,0,0,0,0); wait(.06); u.mouse_event(4,0,0,0,0); wait(.06)
    wait(t)
def tray(tag):
    bar=win('Shell_TrayWnd'); r=W.RECT(); t=u.FindWindowExW(bar,None,'TrayNotifyWnd',None); u.GetWindowRect(t,ctypes.byref(r)); res=[]
    try:
        for c,d in A.WalkControl(A.ControlFromHandle(bar),maxDepth=8):
            if c.ClassName.startswith('SystemTray.') or c.AutomationId in('SystemTrayIcon','NotifyItemIcon','StartButton'):
                q=c.BoundingRectangle; res.append(f'{c.ClassName.split(".")[-1]}#{c.AutomationId}:{q.left}..{q.right}')
    except Exception as x: res.append(repr(x))
    b=W.RECT(); w=0; own=[]
    while (w:=u.FindWindowExW(None,w or None,None,None)) and len(own)<9:
        n=ctypes.create_unicode_buffer(80); u.GetClassNameW(w,n,80)
        if u.IsWindowVisible(w) and ('atter' in n.value or 'WB' in n.value): u.GetWindowRect(w,ctypes.byref(b)); own.append(f'{n.value}:{b.left}..{b.right}/{b.top}..{b.bottom}')
    say(tag,'TrayNotify',r.left,r.right,'|',' '.join(res),'| свои',own)
def files(d): return sorted(os.path.relpath(os.path.join(a,f),d) for a,_,c in os.walk(d) for f in c)[:14] if os.path.exists(d) else None
def reg(path,name=None):
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER,path) as k: return winreg.QueryValueEx(k,name)[0] if name else True
    except OSError: return None
RUN=r'Software\Microsoft\Windows\CurrentVersion\Run'; UN=r'Software\Microsoft\Windows\CurrentVersion\Uninstall\{7C0E1E27-5C1D-4B52-9C0B-C01E27D1210A}_is1'
def state(tag): say(tag,'программа',files(APP),'| дом',files(HOME) and len(files(HOME)),'| автозапуск',reg(RUN,'Colert'),'| версия',reg(UN,'DisplayVersion'),reg(UN,'QuietUninstallString'),'| стол',os.listdir(DESK),'| пуск',[f for f in os.listdir(os.environ['APPDATA']+r'\Microsoft\Windows\Start Menu\Programs') if 'olert' in f])
def setup():
    subprocess.Popen(['target/setup/Colert-Setup.exe','/LANG=ru']); 
    for i in range(1,7):
        wait(3 if i<4 else 5); w=win('TWizardForm'); 
        if not w: say('мастер закрылся',i); break
        u.SetForegroundWindow(w); wait(.4); r=W.RECT(); u.GetWindowRect(w,ctypes.byref(r)); shot(f's{i}',(r.left,r.top,r.right,r.bottom))
        if i==2: # галочки: рабочий стол и автозапуск
            for n in('Создать значок на Рабочем столе','Запускать вместе с Windows'):
                for c,_ in A.WalkControl(A.ControlFromHandle(w),maxDepth=9):
                    if c.Name.startswith(n[:12]): q=c.BoundingRectangle; mouse(q.left+12,(q.top+q.bottom)//2,.4); break
            shot('s2b',(r.left,r.top,r.right,r.bottom))
        key(ENTER)
    wait(12); state('после установки')
def main(): return u.FindWindowW(None,'Colert')
def press(name,t=2,nth=0):
    w=main(); u.SetForegroundWindow(w); wait(.3); found=[]
    for _ in range(4):
        for c,_ in A.WalkControl(A.ControlFromHandle(w),maxDepth=12):
            if c.Name==name: found.append(c.BoundingRectangle)
        if len(found)>nth: break
        wait(1)
    if len(found)<=nth: say('нет кнопки',name); return False
    q=found[nth]; mouse((q.left+q.right)//2,(q.top+q.bottom)//2,t); return True
def dock():
    d=u.FindWindowExW(main(),None,'ColertDock',None)
    if not d: return None
    k=u.GetWindow(d,5); r=W.RECT(); u.GetWindowRect(k,ctypes.byref(r)); f=W.RECT(); u.GetWindowRect(d,ctypes.byref(f)); return k,(r.left,r.top,r.right,r.bottom),(f.left,f.top,f.right,f.bottom)
def glow():
    h=win('ColertTaskbarStyler'); say('стилер',h); click(h,250,130); wait(3)
def battery():
    tray('батарея и сияние'); shot('t1',(960,980,1920,1080)); 
    r=[c.BoundingRectangle for c,_ in A.WalkControl(A.ControlFromHandle(win('Shell_TrayWnd')),maxDepth=8) if c.AutomationId=='NotificationCenterButton']
    if r: mouse((r[0].left+r[0].right)//2,1056,3); shot('t2',(960,300,1920,1080)); key(ESC); wait(1)
    for i in range(3): wait(4); tray(f'ещё {i}')
    key(LWIN); wait(2); key(ESC); wait(2); tray('после пуска'); shot('t3',(960,980,1920,1080))
def inside():
    shot('i0')
    press('Утилиты',1,1); shot('i1'); press('Все',1)
    for n,name in enumerate(('Корзина у часов','Windows 11 Стили Панели Задач','Цвет Выделения Мышью','Автораскладка')):
        press(name); press('Настроить',3); shot(f'd{n}'); say(name,dock())
        d=dock()
        if d and n==0:
            x,y=d[1][:2]; mouse(x+178,y+270); wait(1); say('белый значок',open(HOME+r'\data\tray-bin\settings.ini',encoding='utf-16' if 0 else None,errors='replace').read()[:80]); shot('d0b')
            key(ESC); wait(1); say('после Esc',dock())
        if d and n==1:
            u.SetCursorPos(d[1][0]+200,d[1][1]+300); u.mouse_event(0x800,0,0,ctypes.c_uint(-360),0); wait(1); say('колесо',dock()); shot('d1b')
        if d and n==3:
            mouse(d[1][0]+120,d[1][1]+140); 
            for ch in 'GHBDTN ': u.keybd_event(ord(ch),0,0,0); wait(.05); u.keybd_event(ord(ch),0,2,0); wait(.12)
            wait(1.5); shot('d3b')
        press('Назад',2); say('назад',dock(),[bool(win(c)) for c in('ColertTrayBin','ColertTaskbarStyler','ColertSelectionColors','ColertLayoutSwitcher')])
def resize():
    press('Корзина у часов'); press('Настроить',2); u.ShowWindow(main(),3); wait(2); shot('r1'); say('развернуть',dock()); u.ShowWindow(main(),9); wait(1.5); say('вернуть',dock())
    u.PostMessageW(main(),0x10,0,0); wait(3); say('закрыли окно: осталось',main(),bool(win('ColertTrayBin')),'процессов',len(pids('colert')))
def bin():
    for i in range(3): open(f'{DESK}\\лишний{i}.txt','w').write('x'*50000)
    subprocess.run(['powershell','-c',f"Add-Type -A Microsoft.VisualBasic; 0..2 | % {{ [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile('{DESK}\\лишний'+$_+'.txt','OnlyErrorDialogs','SendToRecycleBin') }}"]); wait(4)
def shortcut():
    subprocess.Popen([APP+r'\colert.exe']); wait(4); press('Корзина у часов'); press('Ярлык на рабочий стол',3); shot('l1'); say('стол',os.listdir(DESK))
    u.PostMessageW(main(),0x10,0,0); wait(2)
    bin(); os.startfile(DESK+r'\Корзина у часов.lnk'); wait(4); h=win('ColertTrayBin'); say('ярлык: окно видно',u.IsWindowVisible(h)); u.SetForegroundWindow(h); wait(1); shot('l2')
    key(LWIN,ord('D')); wait(2); shot('l3'); key(LWIN,ord('D')); wait(1); u.ShowWindow(h,5); u.SetForegroundWindow(h); wait(1)
    r=W.RECT(); u.GetClientRect(h,ctypes.byref(r)); p=W.POINT(0,0); u.ClientToScreen(h,ctypes.byref(p)); mouse(p.x+335,p.y+177,3); shot('l4'); key(ENTER); wait(3); shot('l5'); u.ShowWindow(h,0)
def cold():
    # ярлык, когда Colert закрыт
    t=win('ColertTray'); u.PostMessageW(t,0x111,2,0); wait(12); say('закрыт',win('ColertTray'),pids('colert'))
    os.startfile(DESK+r'\Корзина у часов.lnk'); wait(10); say('холодный ярлык: окно',u.IsWindowVisible(win('ColertTrayBin') or 0),'главное',main(),'трей',bool(win('ColertTray')))
def cat():
    subprocess.Popen([APP+r'\colert.exe','--open','cat-cursor']); wait(25); shot('k1'); say(files(HOME+r'\data\cat-cursor\settings'))
def over():
    # поверх работающего
    t=time.time(); p=subprocess.run(['target/setup/Colert-Setup.exe','/VERYSILENT','/SUPPRESSMSGBOXES']); say('поверх',p.returncode,round(time.time()-t),pids('colert')); state('поверх')
def leave():
    subprocess.Popen([APP+r'\colert.exe']); wait(8); press('Настройки'); w=main(); 
    u.SetCursorPos(1100,600); u.mouse_event(0x800,0,0,ctypes.c_uint(-1200),0); wait(1); press('Удалить Colert',2); shot('u1'); press('Удалить',3); shot('u2'); wait(35); shot('u3')
    state('после удаления'); say('процессы',pids('colert'),'временные',files(os.environ['TEMP']+r'\Colert')); tray('конец')
def quiet():
    p=subprocess.run(['target/setup/Colert-Setup.exe','/VERYSILENT','/LANG=ru']); say(p.returncode); state('тихо')
def russian():
    subprocess.Popen([APP+r'\colert.exe','--open','cat-cursor']); wait(25)
    mouse(1318,190-0,2); shot('m1')
    w=u.FindWindowW(None,'Cat Cursor'); say(w)
    for root_ in (A.GetRootControl(),):
        for c,d in A.WalkControl(root_,maxDepth=9):
            if 'Русский' in (c.Name or ''): q=c.BoundingRectangle; say(c.ControlTypeName,c.Name,q.left,q.top); mouse((q.left+q.right)//2,(q.top+q.bottom)//2,3); break
    shot('m2'); key(ESC); mouse(1390,1310//2,1); shot('m3')
for f in (paper,quiet,russian): one(f)

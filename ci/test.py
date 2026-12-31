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
            x,y=d[1][:2]; mouse(x+178,y+270); wait(1); say('белый значок',open(HOME+r'\data\mini-bin\settings.ini',encoding='utf-16' if 0 else None,errors='replace').read()[:80]); shot('d0b')
            key(ESC); wait(1); say('после Esc',dock())
        if d and n==1:
            u.SetCursorPos(d[1][0]+200,d[1][1]+300); u.mouse_event(0x800,0,0,ctypes.c_uint(-360),0); wait(1); say('колесо',dock()); shot('d1b')
        if d and n==3:
            mouse(d[1][0]+120,d[1][1]+140); 
            for ch in 'GHBDTN ': u.keybd_event(ord(ch),0,0,0); wait(.05); u.keybd_event(ord(ch),0,2,0); wait(.12)
            wait(1.5); shot('d3b')
        press('Назад',2); say('назад',dock(),[bool(win(c)) for c in('ColertMiniBin','ColertTaskbarStyler','ColertSelectionColors','ColertLayoutSwitcher')])
def resize():
    press('Корзина у часов'); press('Настроить',2); u.ShowWindow(main(),3); wait(2); shot('r1'); say('развернуть',dock()); u.ShowWindow(main(),9); wait(1.5); say('вернуть',dock())
    u.PostMessageW(main(),0x10,0,0); wait(3); say('закрыли окно: осталось',main(),bool(win('ColertMiniBin')),'процессов',len(pids('colert')))
def bin():
    for i in range(3): open(f'{DESK}\\лишний{i}.txt','w').write('x'*50000)
    subprocess.run(['powershell','-c',f"Add-Type -A Microsoft.VisualBasic; 0..2 | % {{ [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile('{DESK}\\лишний'+$_+'.txt','OnlyErrorDialogs','SendToRecycleBin') }}"]); wait(4)
def shortcut():
    subprocess.Popen([APP+r'\colert.exe']); wait(4); press('Корзина у часов'); press('Ярлык на рабочий стол',3); shot('l1'); say('стол',os.listdir(DESK))
    u.PostMessageW(main(),0x10,0,0); wait(2)
    bin(); os.startfile(DESK+r'\Корзина у часов.lnk'); wait(4); h=win('ColertMiniBin'); say('ярлык: окно видно',u.IsWindowVisible(h)); u.SetForegroundWindow(h); wait(1); shot('l2')
    key(LWIN,ord('D')); wait(2); shot('l3'); key(LWIN,ord('D')); wait(1); u.ShowWindow(h,5); u.SetForegroundWindow(h); wait(1)
    r=W.RECT(); u.GetClientRect(h,ctypes.byref(r)); p=W.POINT(0,0); u.ClientToScreen(h,ctypes.byref(p)); mouse(p.x+335,p.y+177,3); shot('l4'); key(ENTER); wait(3); shot('l5'); u.ShowWindow(h,0)
def cold():
    # ярлык, когда Colert закрыт
    t=win('ColertTray'); u.PostMessageW(t,0x111,2,0); wait(12); say('закрыт',win('ColertTray'),pids('colert'))
    os.startfile(DESK+r'\Корзина у часов.lnk'); wait(10); say('холодный ярлык: окно',u.IsWindowVisible(win('ColertMiniBin') or 0),'главное',main(),'трей',bool(win('ColertTray')))
def cat():
    subprocess.Popen([APP+r'\colert.exe','--open','cat-cursor']); wait(25); shot('k1'); say(files(HOME+r'\data\cat-cursor\settings'))
def over():
    # поверх работающего
    t=time.time(); p=subprocess.run(['target/setup/Colert-Setup.exe','/VERYSILENT','/SUPPRESSMSGBOXES']); say('поверх',p.returncode,round(time.time()-t),pids('colert')); state('поверх')
def leave():
    subprocess.Popen([APP+r'\colert.exe']); wait(8); press('Настройки'); w=main(); 
    u.SetCursorPos(1100,600); u.mouse_event(0x800,0,0,ctypes.c_uint(-1200),0); wait(1); press('Удалить Colert',2); shot('u1'); press('Удалить',3); shot('u2'); wait(35); shot('u3')
    state('после удаления'); say('процессы',pids('colert'),'временные',files(os.environ['TEMP']+r'\Colert')); tray('конец')

os.environ['COLERT_CATALOG']=os.path.abspath('ci/cat')
def area(w): r=W.RECT(); u.GetWindowRect(w,ctypes.byref(r)); d=ctypes.windll.dwmapi; d.DwmGetWindowAttribute(w,9,ctypes.byref(r),16); return (r.left,r.top,r.right,r.bottom)
def wshot(n,w): u.SetForegroundWindow(w); wait(.6); shot(n,area(w))
def setup1():
    subprocess.Popen(['target/setup/Colert-Setup.exe','/LANG=en']); wait(5); w=win('TWizardForm'); say('en',w); wshot('se',w); u.PostMessageW(w,0x10,0,0); wait(2); shot('sx'); key(ENTER); wait(1); key(ord('Y')); wait(2)
    if win('TWizardForm'): subprocess.run(['taskkill','/f','/im','Colert-Setup.exe','/im','Colert-Setup.tmp'])
def setup2():
    subprocess.Popen(['target/setup/Colert-Setup.exe','/LANG=ru']); wait(5); w=win('TWizardForm'); wshot('s1',w); a=area(w)
    mouse(a[0]+60,a[1]+32+205,.6); shot('s1b',a); mouse(a[0]+60,a[1]+32+205,.4); mouse(a[0]+130,a[1]+32+344,.25)
    for i in range(6): shot(f's2{i}',a); wait(.25)
    wait(5); w=win('TWizardForm'); wshot('s3',w); mouse(a[0]+130,a[1]+32+344,10); state('установлен'); shot('m0')
def pages(l):
    w=main(); wshot(l+'1',w)
    press('Плагины' if l=='ru' else 'Plugins',4); wshot(l+'2',w); press('Windows 11 Стили Панели Задач' if l=='ru' else 'Windows 11 Taskbar Styles',4); wshot(l+'3',w)
    press('Утилиты' if l=='ru' else 'Utilities',3); wshot(l+'4',w); press('Установленные' if l=='ru' else 'Installed',2); press('Windows 11 Стили Панели Задач' if l=='ru' else 'Windows 11 Taskbar Styles',1)
    press('Настроить' if l=='ru' else 'Set up',3); wshot(l+'5',w); press('Вернуться' if l=='ru' else 'Back',1)
    press('Настройки' if l=='ru' else 'Settings',2); wshot(l+'6',w)
def ru(): pages('ru')
def en(): press('English',8); pages('en'); press('Русский',8)
def hidden():
    bar=win('Shell_TrayWnd'); b=u.FindWindowExW(bar,None,'Windows.UI.Composition.DesktopWindowContentBridge',None); g=u.GetWindowLongW(b,-16); tray('до'); u.SetWindowLongW(b,-16,g&~0x10000000); wait(8); tray('мост скрыт'); shot('t1',(960,980,1920,1080)); u.SetWindowLongW(b,-16,g); wait(3); shot('t2',(960,980,1920,1080))
def minibin():
    bin(); h=win('ColertMiniBin'); q=[f for f in ()]; u.PostMessageW(h,0x8003,0,0x203); wait(3); shot('b1'); key(ENTER); wait(3); say('корзина',subprocess.run(['powershell','-c',"(New-Object -C Shell.Application).NameSpace(10).Items().Count"],capture_output=True,text=True).stdout.strip()); shot('b2')
    u.PostMessageW(h,0x8003,(900<<16)|1500,0x7b); wait(2); shot('b3',(1200,600,1920,1080)); key(ESC)
def ask():
    s=reg(UN,'UninstallString'); say(s); t=time.time(); subprocess.Popen(s); wait(4); w=main(); wshot('q1',w); before=files(HOME); u.PostMessageW(w,0,0,0)
    press('Переустановить',2); shot('q2'); 
    for i in range(12): wait(1.5); shot(f'q3{i%3}'); 
    wait(12); state('переустановлен'); say('процессы',len([p for p in pids('colert') if p]),'окно',main(),'стилер',win('ColertTaskbarStyler'))
def cold2():
    t=win('ColertTray'); u.PostMessageW(t,0x111,2,0); wait(12); subprocess.Popen(reg(UN,'UninstallString')); wait(6); wshot('q5',main()); say('без плагинов',len([p for p in pids('colert') if p])); press('Отмена',4); say('после отмены',[p for p in pids('colert') if p])
def bye():
    subprocess.Popen(reg(UN,'UninstallString')); wait(6); press('Удалить полностью',4); shot('u1'); wait(25); shot('u2'); state('удалён'); say([p for p in pids('colert') if p],files(os.environ['TEMP']+r'\Colert'))
def edge():
    r=[c.BoundingRectangle.right for c,d in A.WalkControl(A.ControlFromHandle(win('Shell_TrayWnd')),maxDepth=8) if c.ClassName=='SystemTray.ShowDesktopButton']; return r and r[0]
def cycles():
    for i in range(6):
        press('Windows 11 Стили Панели Задач',.5); press('Остановить',.2+i*.5); a=edge(); press('Запустить',1); b=[]
        for k in range(8): wait(1); b.append(edge())
        say('цикл',i,'снят',a,'после',b)
    shot('c1',(720,980,1920,1080))
    subprocess.run(['powershell','-c','Set-DisplayResolution -Width 1600 -Height 900 -Force']); b=[]
    for k in range(9): wait(1); b.append(edge())
    say('1600',b); subprocess.run(['powershell','-c','Set-DisplayResolution -Width 1920 -Height 1080 -Force']); b=[]
    for k in range(9): wait(1); b.append(edge())
    say('1920',b)
    subprocess.run(['powershell','-c','Stop-Process -Name explorer -Force']); b=[]
    for k in range(16): wait(1); b.append(edge() if win('Shell_TrayWnd') else 0)
    say('проводник',b); shot('c2',(720,980,1920,1080))
def lang():
    press('Настройки',1); press('English',6); shot('c3',(720,980,1920,1080)); press('Русский',1); b=[]
    for k in range(7): wait(1); b.append(edge())
    say('язык',b); shot('c4',(720,980,1920,1080)); press('Установленные',1)
def bars():
    u.ShowWindow(main(),6); wait(3); shot('bar')
    u.ShowWindow(main(),9); wait(2)
def photo():
    bin(); subprocess.Popen(['target/release/colert.exe','--open','mini-bin']); wait(10); h=win('ColertMiniBin'); wshot('p',h)
for f in (paper,photo): one(f)

import sys; sys.path.insert(0,'ci')
from lib import *
from PIL import Image,ImageDraw
import winreg,glob
LWIN,N,A,ESC=0x5B,0x4E,0x41,0x1B
GLOW=(250,130)
def one(f):
    say('==',f.__name__)
    try: f()
    except Exception as x: say(f.__name__,'ERR',repr(x))
def paper():
    im=Image.new('RGB',(1920,1080)); d=ImageDraw.Draw(im)
    for y in range(1080): d.line((0,y,1920,y),fill=(250,135+y*20//1080,90-y*50//1080))
    for x in (120,520,1250,1500): d.rectangle((x,0,x+50,1080),fill=(35,20,45))
    p=os.path.abspath('ci/paper.bmp'); im.save(p); u.SystemParametersInfoW(20,0,p,3); wait(3)
def drag(a,b):
    u.SetCursorPos(*a); wait(.2); u.mouse_event(2,0,0,0,0); wait(.2)
    for i in range(1,11): u.SetCursorPos(a[0]+(b[0]-a[0])*i//10,a[1]+(b[1]-a[1])*i//10); wait(.05)
def modules(pid):
    say('mods',subprocess.run(['powershell','-c',f"(Get-Process -Id {pid}).Modules.ModuleName -match 'd3d|dxgi|nv|opengl|vulkan' -join ' '; (Get-Process -Id {pid}).WorkingSet64/1MB"],capture_output=True,text=True).stdout)
def app():
    e=dict(os.environ); e.pop('COLERT_HOME',None)
    p=subprocess.Popen([os.path.abspath('target/release/colert.exe')],env=e); wait(9); shot('c-first'); modules(p.pid)
    h=u.FindWindowW(None,'Colert'); r=W.RECT(); u.GetWindowRect(h,ctypes.byref(r)); say(r.left,r.top,r.right,r.bottom); globals()['H']=h
def selection():
    cols=[u.GetSysColor(i) for i in (13,14,26)]; p=run('selection'); wait(3); shot('s-win'); h=win('ColertSelectionColors')
    u.ShowWindow(h,0); say('sys',cols,[u.GetSysColor(i) for i in (13,14,26)])
    drag((300,300),(700,620)); shot('s-desk'); u.mouse_event(4,0,0,0,0); wait(.5)
    for i,x in enumerate((180,285,390)): u.ShowWindow(h,5); click(h,x-24,320,.5); 
    shot('s-win2'); u.ShowWindow(h,0); drag((300,300),(700,620)); shot('s-desk2'); u.mouse_event(4,0,0,0,0)
    stop(p,'selection'); say('after',[u.GetSysColor(i) for i in (13,14,26)])
APPS=['notepad','mspaint','charmap','regedit','taskmgr','cmd /k title one','osk','msinfo32']
def churn(tag):
    for k in range(3):
        ps=[]
        for a in APPS[:6]:
            ps.append(subprocess.Popen('start "" '+a,shell=True)); wait(.35)
        wait(.6); shot(f'{tag}{k}-a',(0,1000,1920,1080)); wait(3); shot(f'{tag}{k}-b',(0,1000,1920,1080))
        for a in ('notepad','charmap','taskmgr','mspaint','cmd','regedit'):
            subprocess.run(['taskkill','/F','/IM',a+'.exe'],capture_output=True); wait(.2)
        shot(f'{tag}{k}-c',(0,1000,1920,1080)); wait(3); shot(f'{tag}{k}-d',(0,1000,1920,1080))
def bar(n):
    p=run(n); wait(14); h=win('ColertTaskbarStyler'); click(h,*GLOW); wait(4); shot('b-'+n); u.ShowWindow(h,0); wait(1); churn('k-'+n); stop(p,n); wait(2); shot('b-end-'+n,(0,1000,1920,1080))
def old(): bar('taskbar-old')
def new(): bar('taskbar')
def menus():
    s=run('start-menu'); n=run('notification-center'); wait(12); hs=win('ColertStartMenuStyler'); hn=win('ColertNotificationCenterStyler')
    click(hs,*GLOW); click(hn,*GLOW); u.ShowWindow(hs,0); u.ShowWindow(hn,0)
    key(LWIN); wait(4); shot('m-start'); key(ESC); wait(1); key(LWIN,N); wait(4); shot('m-notif'); key(ESC); wait(1); key(LWIN,A); wait(4); shot('m-quick'); key(ESC); wait(1)
    key(LWIN); wait(3); shot('m-start2'); key(ESC); wait(1); stop(s,'start'); stop(n,'notif')
def folder():
    subprocess.Popen('explorer C:\\Windows'); subprocess.Popen('notepad'); wait(5); p=run('file-explorer'); wait(12); h=win('ColertFileExplorerStyler'); click(h,60,180); wait(3); shot('f-glow'); u.ShowWindow(h,0); shot('f-glow2'); stop(p,'explorer'); wait(2); shot('f-end'); say(pids('notepad'))
    say(subprocess.run(['powershell','-c',"Get-AppxPackage *Notepad* | % PackageFullName; Get-AppxPackage *Notepad* -AllUsers | % PackageFullName"],capture_output=True,text=True).stdout)
def other(n,exe,secs):
    p=run(n); wait(4); shot(n+'-load'); wait(secs); shot(n+'-1'); say(pids("'"+exe+"'")); p.stdin.write(b'open\n'); p.stdin.flush(); wait(6); shot(n+'-2')
    u.SetCursorPos(900,500); wait(2); shot(n+'-3'); say(p.poll()); stop(p,n); wait(1); say('left',pids("'"+exe+"'")); say(os.listdir('ci/data/'+n)); shot(n+'-4')
    p=run(n); wait(12); say('again',p.poll(),pids("'"+exe+"'")); p.kill(); wait(3); say('after kill',pids("'"+exe+"'"))
def cat(): other('cat','Cat Cursor',14)
def filee(): other('filee','Filee',60)

class KI(ctypes.Structure): _fields_=[('vk',W.WORD),('scan',W.WORD),('flags',W.DWORD),('time',W.DWORD),('extra',ctypes.c_size_t)]
def tap(vk,shift=False,t=.03):
    if shift: u.keybd_event(0xA0,0x2A,0,0)
    sc=u.MapVirtualKeyW(vk,0); u.keybd_event(vk,sc,0,0); wait(.015); u.keybd_event(vk,sc,2,0)
    if shift: u.keybd_event(0xA0,0x2A,2,0)
    wait(t)
KEYS={' ':0x20,',':0xBC,'.':0xBE,'/':0xBF,';':0xBA,"'":0xDE,'[':0xDB,']':0xDD,'`':0xC0}
def typ(text,t=.03):
    for ch in text:
        if ch=='<': tap(8,t=t); continue
        if ch=='^': u.keybd_event(0xA0,0x2A,0,0); wait(.03); u.keybd_event(0xA0,0x2A,2,0); wait(.05); u.keybd_event(0xA0,0x2A,0,0); wait(.03); u.keybd_event(0xA0,0x2A,2,0); wait(.6); continue
        if ch=='?': tap(0xBF,True,t); continue
        if ch=='!': tap(0x31,True,t); continue
        tap(KEYS.get(ch) or ord(ch.upper()),ch.isupper(),t)
def layout():
    say(subprocess.run(['powershell','-c','Get-WinUserLanguageList | % LanguageTag'],capture_output=True,text=True).stdout)
    p=run('layout'); wait(3); shot('l-win'); h=win('ColertLayoutSwitcher')
    e=u.FindWindowExW(h,None,'Edit',None); n=ctypes.create_unicode_buffer(500)
    tid=u.GetWindowThreadProcessId(h,None); u.GetKeyboardLayout.restype=ctypes.c_void_p
    def lay(x): u.PostMessageW(e,0x50,0,x); wait(.4)
    def case(name,text,start,want,t=.03):
        u.SendMessageW(e,12,0,ctypes.c_wchar_p('')); u.SetForegroundWindow(h); u.SetFocus(e); lay(start); typ(text,t); wait(.5); u.SendMessageW(e,13,500,n); say('OK ' if n.value==want else 'BAD',name,repr(text),repr(n.value),repr(want),hex(u.GetKeyboardLayout(tid) or 0))
    EN,RU=0x04090409,0x04190419
    case('ru','ghbdtn ',EN,'привет '); case('en','hello ',RU,'hello '); case('phrase','z gjitk ljvjq ',EN,'я пошел домой '); case('cap','Ghbdtn? rfr ltkf? ',EN,'Привет, как дела, ')
    case('keep','hello world this is fine ',EN,'hello world this is fine '); case('keepru','ghbdtn vbh ',RU,'привет мир '); case('undo','ghbdtn ^',EN,'ghbdtn '); case('learned','ghbdtn ',EN,'ghbdtn ')
    case('manual','abc^',EN,'фис'); case('manual2','abc^^',EN,'abc'); case('case','GHbdtn ',RU,'Привет '); case('typo','cltcm ',RU,'здесь '); case('bs','hello <<',RU,'hell'); case('retype','ujhjl <<<<<<',EN,'')
    typ('ujhjl ') ; wait(.5); u.SendMessageW(e,13,500,n); say('retype',repr(n.value))
    case('fast','ntrcn gjitk ,scnhj b ,tp jib,jr ',EN,'текст пошел быстро и без ошибок ',0); case('mix','ntrcn windows lkz google ',EN,'текст windows для google ')
    case('digits','abc123 C3PO qwe1 ',EN,'abc123 C3PO qwe1 ')
    shot('l-win2'); u.ShowWindow(h,0)
    q=subprocess.Popen('notepad'); wait(4); nh=u.GetForegroundWindow(); u.PostMessageW(nh,0x50,0,EN); wait(.5); typ('ghbdtn rfr ltkf hello '); wait(.6); shot('l-notepad'); subprocess.run(['taskkill','/F','/IM','notepad.exe'],capture_output=True)
    p.stdin.write(b'open\n'); p.stdin.flush(); wait(2); click(h,100,502,1); shot('l-win3'); stop(p,'layout')
def setup():
    def press(x,y,t=2):
        q=W.POINT(x,y); u.ClientToScreen(H,ctypes.byref(q)); u.SetForegroundWindow(H); u.SetCursorPos(q.x,q.y); wait(.4); u.mouse_event(2,0,0,0,0); wait(.1); u.mouse_event(4,0,0,0,0); wait(t)
    L=os.environ['LOCALAPPDATA']; A=os.environ['APPDATA']; R=r'HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Colert'
    spots=[L+r'\Programs\Colert',L+r'\Colert',os.environ['TEMP']+r'\Colert',A+r'\Microsoft\Windows\Start Menu\Programs\Colert.lnk']
    press(787,407,12); shot('c-installed'); say('установлено',[os.path.exists(x) for x in spots],subprocess.run(['reg','query',R],capture_output=True,text=True).stdout[:900])
    e=L+r'\Programs\Colert\colert.exe'; u.keybd_event(0x5B,0,0,0); u.keybd_event(0x5B,0,2,0); wait(3); shot('c-start'); key(ESC)
    t=time.time(); say('удаление',subprocess.run([e,'--uninstall','--quiet']).returncode,round(time.time()-t,1)); wait(8)
    say('осталось',[os.path.exists(x) for x in spots],subprocess.run(['reg','query',R],capture_output=True,text=True).returncode,pids('colert')); shot('c-gone')
def shots():
    k=winreg.CreateKey(winreg.HKEY_CURRENT_USER,r'Control Panel\Colors')
    p=run('selection'); wait(3); h=win('ColertSelectionColors'); shot('s1'); click(h,75,320,1); shot('s-amber'); u.ShowWindow(h,0)
    u.SystemParametersInfoW(20,0,None,3); import tkinter as tk
    subprocess.Popen('notepad ci\\demo.txt'); wait(4); key(0x11,0x41); wait(1); shot('s-text'); subprocess.run(['taskkill','/F','/IM','notepad.exe'],capture_output=True); wait(1)
    d=u.FindWindowW('Progman',None); u.ShowWindow(u.GetForegroundWindow(),6); key(0x5B,0x44); wait(2); drag((300,250),(900,700)); shot('s-desk'); u.mouse_event(4,0,0,0,0); key(0x5B,0x44); stop(p,'selection')
    q=run('layout'); wait(3); shot('l1'); stop(q,'layout')
open('ci/demo.txt','w',encoding='utf-8').write('Выделенный текст в вашем цвете.\n'*5)
def diag():
    for a,b in (('d0','d2'),('d1','d3')):
        s=run(a); n=run(b); wait(11); hs=win('ColertStartMenuStyler'); hn=win('ColertNotificationCenterStyler')
        for h in (hs,hn): click(h,60,180); u.ShowWindow(h,0)
        key(LWIN); wait(4); shot('y-'+a,(630,290,1290,1030)); key(ESC); wait(1); key(LWIN,A); wait(4); shot('y-q'+a,(1520,300,1920,1040)); key(ESC); wait(1); key(LWIN,N); wait(4); shot('y-n'+a,(1520,300,1920,1040)); key(ESC); wait(1); stop(s,a); stop(n,b); wait(3)
for f in (paper,diag): one(f)
crashes()

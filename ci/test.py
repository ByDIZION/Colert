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
one(paper); one(app); 
u.ShowWindow(u.FindWindowW(None,'Colert'),0)
for f in (selection,old,new,menus,folder,cat,filee): one(f)
crashes()

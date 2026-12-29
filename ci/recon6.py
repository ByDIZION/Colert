import sys; sys.path.insert(0,'ci')
from lib import *
LWIN,ESC,SPACE,N=0x5B,0x1B,0x20,0x4E
def one(t,f):
    try: f()
    except Exception as x: say(t,'ERR',repr(x))
def ps(c): return subprocess.run(['powershell','-c',c],capture_output=True,text=True,errors='replace').stdout
def show(q,nm): u.SetWindowPos(q,0,560,140,0,0,1|4); u.ShowWindow(q,5); u.SetForegroundWindow(q); wait(2); shot(nm); u.ShowWindow(q,0)
P={'glass':(60,130),'glow':(250,130),'frosty':(60,180),'ice':(250,180),'sunset':(60,235),'pine':(250,235)}
S={}
def bar():
    b=S['b']=run('taskbar'); n=S['n']=run('notification-center'); wait(16); h=win('ColertTaskbarStyler'); hn=S['hn']=win('ColertNotificationCenterStyler')
    for q in (h,hn): u.ShowWindow(q,0)
    click(h,*P['frosty']); wait(3); click(hn,*P['sunset'],3); u.keybd_event(LWIN,0,0,0); key(SPACE); wait(1.5); shot('switch-sunset'); u.keybd_event(LWIN,0,2,0); wait(1)
    show(hn,'notif-win'); stop(n,'notif'); wait(4); shot('bar-after')
def start():
    s=S['s']=run('start-menu'); wait(10); hs=win('ColertStartMenuStyler'); u.ShowWindow(hs,0); click(hs,*P['frosty']); key(LWIN); wait(5); shot('s0')
    click(hs,196,455); wait(3); shot('s1'); key(ESC); wait(1); key(LWIN); wait(3); shot('s1b'); click(hs,313,455); wait(3); shot('s2'); click(hs,79,455); wait(3); shot('s3'); click(hs,196,455); wait(3); shot('s4'); key(ESC); wait(1); show(hs,'s-win')
    key(LWIN); wait(2); stop(s,'start'); wait(2); shot('s-end'); key(ESC); wait(1)
def folders():
    subprocess.Popen(['explorer.exe','C:\\Windows']); wait(8); e=S['e']=run('file-explorer'); wait(14); he=win('ColertFileExplorerStyler'); u.ShowWindow(he,0); shot('f0')
    for k in ('frosty','sunset','pine','glow','ice'): click(he,*P[k]); wait(2); shot('f-'+k)
    click(he,100,368); wait(2); shot('f-top'); click(he,284,368); wait(1); click(he,*P['frosty'])
    f=win('CabinetWClass'); u.SetForegroundWindow(f); wait(1); key(0x11,N); wait(6); shot('f-new'); subprocess.Popen(['explorer.exe','shell:::{F874310E-B6B7-47DC-BC84-B9E6B38F5903}']); wait(12); shot("f-home"); show(he,'f-win'); stop(e,'folders'); wait(3); shot('f-end')
one('bar',bar); one('start',start); one('folders',folders); one('stop',lambda: stop(S['b'],'taskbar')); wait(2); shot('z'); crashes()
import shutil
for q in glob.glob(os.environ['TEMP']+'/agent.txt'): shutil.copy(q,out+'/agent.txt')
for q in glob.glob(r'C:\Windows\SystemApps\*StartMenuExperienceHost*\*')+glob.glob(r'C:\Windows\System32\Start*.dll'):
    if os.path.isfile(q):
        d=open(q,'rb').read(); say(q,len(d),[w for w in ('TopLevelHeader','AllListHeading','StartBlendedFlexFrame','PinnedListHeaderGrid') if w.encode() in d or w.encode('utf-16le') in d])
say(ps("Get-Process explorer | % { $p=$_.Id; $_.Modules | ? { $_.ModuleName -match 'Xaml|FrameworkUdk' } | % { \"$p $($_.FileName) $($_.FileVersionInfo.FileVersion)\" } }"))

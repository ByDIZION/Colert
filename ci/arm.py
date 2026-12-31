import sys; sys.path.insert(0,'ci')
from lib import *
import uiautomation as A
def ps(c): return subprocess.run(['powershell','-c',c],capture_output=True,text=True,errors='replace').stdout
root.withdraw(); subprocess.Popen(['explorer.exe']); wait(20)
for i in range(3): u.SetCursorPos(867,656); wait(.4); u.mouse_event(2,0,0,0,0); wait(.1); u.mouse_event(4,0,0,0,0); wait(4)
wait(12); ps("Stop-Process -Name explorer -Force"); wait(12)
def tray(tag):
    r=[(c.BoundingRectangle.left,c.BoundingRectangle.right) for c,d in A.WalkControl(A.ControlFromHandle(win('Shell_TrayWnd')),maxDepth=9) if c.ClassName.startswith('SystemTray.')]
    say(tag,min(a for a,b in r),max(b for a,b in r))
tray('до')
for n in ('taskbar','taskbad'):
    d=os.path.abspath('ci/data/'+n); os.makedirs(d,exist_ok=True)
    p=subprocess.Popen([os.path.abspath('ci/host-arm.exe'),'--run',os.path.abspath(f'ci/{n}-arm.dll')],stdin=subprocess.PIPE,stderr=open(out+f'/{n}.txt','ab'),env=dict(os.environ,COLERT_DATA_DIR=d,COLERT_LANG='ru'))
    wait(12); h=win('ColertTaskbarStyler'); click(h,250,130); 
    for i in range(4): wait(1.5); tray(n+str(i))
    u.ShowWindow(h,0); wait(1); shot(n,(0,668,1024,768)); stop(p,n); wait(3); tray('снят')
crashes()

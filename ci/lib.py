import os,sys,time,subprocess,ctypes,glob
from ctypes import wintypes as W
from PIL import Image,ImageGrab,ImageTk
import tkinter as tk
sys.stdout.reconfigure(encoding='utf-8')
out=os.path.abspath('ci/out11'); os.makedirs(out,exist_ok=True); u=ctypes.windll.user32
u.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
log=open(out+'/log.txt','a',encoding='utf-8')
def say(*a): print(*a,flush=True); print(*a,file=log,flush=True)
for c in ('CASCADIA_HOSTING_WINDOW_CLASS','ConsoleWindowClass','#32770'):
    w=u.FindWindowW(c,None)
    if w: u.ShowWindow(w,6)
wall=sorted(glob.glob(r'C:\Windows\Web\Wallpaper\Windows\*.jpg'))[-1]
root=tk.Tk(); root.overrideredirect(True); root.geometry('1920x1020+0+0'); pic=ImageTk.PhotoImage(Image.open(wall).resize((1920,1080))); tk.Label(root,image=pic,bd=0).place(x=0,y=0); root.update()
def wait(t):
    e=time.time()+t
    while time.time()<e: root.update(); time.sleep(.02)
def shot(n,box=(0,0,1920,1080)): ImageGrab.grab(box).save(f'{out}/{n}.png')
def key(*vks):
    for v in vks: u.keybd_event(v,u.MapVirtualKeyW(v,0),0,0); time.sleep(.05)
    for v in reversed(vks): u.keybd_event(v,u.MapVirtualKeyW(v,0),2,0); time.sleep(.05)
def run(n):
    d=os.path.abspath('ci/data/'+n); os.makedirs(d,exist_ok=True)
    return subprocess.Popen([os.path.abspath('target/release/colert.exe'),'--run',os.path.abspath(f'ci/{n}.dll')],stdin=subprocess.PIPE,stderr=open(f'{out}/{n}.txt','ab'),env=dict(os.environ,COLERT_DATA_DIR=d,COLERT_LANG='ru'))
def stop(p,n):
    t=time.time(); p.stdin.close()
    try: say(n,'exit',p.wait(40),round(time.time()-t,1))
    except Exception as x: say(n,'HUNG',x); p.kill()
def click(h,x,y,t=2.5): u.PostMessageW(h,0x201,0,(y<<16)|x); u.PostMessageW(h,0x202,0,(y<<16)|x); wait(t)
def win(c): return u.FindWindowW(c,None)
def pids(n):
    return subprocess.run(['powershell','-c',f"Get-Process {n} -EA 0 | % {{ $_.Name+' '+$_.Id }}"],capture_output=True,text=True).stdout.split('\n')
def crashes():
    say(subprocess.run(['powershell','-c',"Get-WinEvent -FilterHashtable @{LogName='Application';ProviderName='Application Error'} -MaxEvents 6 -ErrorAction SilentlyContinue | % { $_.TimeCreated.ToString() + ' ' + $_.Message.Substring(0,420) }"],capture_output=True,text=True,errors='replace').stdout)

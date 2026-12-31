import os,re,json,shutil,subprocess,tomllib,sys
H=os.path.join(os.environ['LOCALAPPDATA'],'Colert'); mods={}
for i in os.listdir('ci/mods'):
    s=f'ci/mods/{i}'; d=f'{H}/installed/{i}'; os.makedirs(d,exist_ok=True)
    for f in('main.cpp','icon.png'): shutil.copy(f'{s}/{f}',d)
    json.dump({'ru':tomllib.load(open(s+'/ru.toml','rb')),'en':tomllib.load(open(s+'/eng.toml','rb'))},open(d+'/texts.json','w'))
    h=tomllib.loads(re.match(r'/\*colert(.*?)\*/',open(s+'/main.cpp',encoding='utf-8').read(),re.S)[1])
    r=subprocess.run([sys.executable,'-m','ziglang','c++','-shared','-target','x86_64-windows-gnu','-std=c++23','-O2','-s','-w','-fno-sanitize=all','-DUNICODE','-D_UNICODE','-DWINVER=0x0A00','-D_WIN32_IE=0x0A00','-DNTDDI_VERSION=0x0A000008','-D__USE_MINGW_ANSI_STDIO=0','-Isrc/sdk','-include','colert_api.h',s+'/main.cpp','-o',d+'/main.dll','-luser32','-lgdi32','-lshell32','-lole32',*['-l'+l for l in h.get('libs',[])]],capture_output=True,text=True)
    print(i,r.returncode,r.stderr[-600:],flush=True)
    mods[i]={'enabled':i!='cat-cursor','source':'Catalog'}
json.dump({'language':'ru','look':'Dark','mods':mods},open(H+'/settings.json','w'))

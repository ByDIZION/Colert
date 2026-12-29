#include <windows.h>
#include <shellapi.h>
int main(){int n;auto a=CommandLineToArgvW(GetCommandLineW(),&n);auto l=LoadLibraryW(a[2]);if(!l)return 3;
if(!((BOOL(*)())GetProcAddress(l,"ColertStart"))())return 2;char b[64];DWORD g;
while(ReadFile(GetStdHandle(STD_INPUT_HANDLE),b,64,&g,0)&&g)((void(*)())GetProcAddress(l,"ColertOpen"))();
((void(*)())GetProcAddress(l,"ColertStop"))();return 0;}

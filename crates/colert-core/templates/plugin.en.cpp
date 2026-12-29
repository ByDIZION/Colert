/*colert
id = "MOD_ID"
name = "My plugin"
version = "0.1.0"
kind = "plugin"
summary = "Writes the active window title to the console"
author = "Me"
license = "MIT"
tags = ["example"]
libs = []
description = """
A longer description. It is shown on the page.
"""
*/

HANDLE g_stop;
HANDLE g_thread;

DWORD WINAPI Watch(void*) {
    HWND last = nullptr;
    // Check twice a second until Colert asks us to stop.
    while (WaitForSingleObject(g_stop, 500) == WAIT_TIMEOUT) {
        HWND now = GetForegroundWindow();
        if (now == last) continue;
        last = now;
        wchar_t title[256] = L"";
        GetWindowTextW(now, title, ARRAYSIZE(title));
        ColertLog(L"Active window: %ls", title);
    }
    return 0;
}

BOOL ColertStart() {
    ColertLog(L"Plugin started");
    g_stop = CreateEventW(nullptr, TRUE, FALSE, nullptr);
    g_thread = CreateThread(nullptr, 0, Watch, nullptr, 0, nullptr);
    return g_thread != nullptr;
}

void ColertStop() {
    SetEvent(g_stop);
    WaitForSingleObject(g_thread, 5000);
    ColertLog(L"Plugin stopped");
}

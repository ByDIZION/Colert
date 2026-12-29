/*colert
id = "MOD_ID"
name = "My plugin"
version = "0.1.0"
kind = "plugin"
summary = "Writes how long it has been running to the console"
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

DWORD WINAPI Work(void*) {
    int seconds = 0;
    // Wait one second at a time until Colert asks us to stop.
    while (WaitForSingleObject(g_stop, 1000) == WAIT_TIMEOUT) {
        ColertLog(L"Running for %d s", ++seconds);
    }
    return 0;
}

BOOL ColertStart() {
    ColertLog(L"Plugin started");
    g_stop = CreateEventW(nullptr, TRUE, FALSE, nullptr);
    g_thread = CreateThread(nullptr, 0, Work, nullptr, 0, nullptr);
    return g_thread != nullptr;
}

void ColertStop() {
    SetEvent(g_stop);
    WaitForSingleObject(g_thread, 5000);
    ColertLog(L"Plugin stopped");
}

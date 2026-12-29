/*colert
id = "MOD_ID"
name = "Мой плагин"
version = "0.1.0"
kind = "plugin"
summary = "Пишет в консоль, какое окно сейчас активно"
author = "Я"
license = "MIT"
tags = ["пример"]
libs = []
description = """
Здесь подробное описание. Его видно на странице.
"""
*/

HANDLE g_stop;
HANDLE g_thread;

DWORD WINAPI Watch(void*) {
    HWND last = nullptr;
    // Проверяем раз в полсекунды, пока Colert не попросит остановиться.
    while (WaitForSingleObject(g_stop, 500) == WAIT_TIMEOUT) {
        HWND now = GetForegroundWindow();
        if (now == last) continue;
        last = now;
        wchar_t title[256] = L"";
        GetWindowTextW(now, title, ARRAYSIZE(title));
        ColertLog(L"Активное окно: %ls", title);
    }
    return 0;
}

BOOL ColertStart() {
    ColertLog(L"Плагин запущен");
    g_stop = CreateEventW(nullptr, TRUE, FALSE, nullptr);
    g_thread = CreateThread(nullptr, 0, Watch, nullptr, 0, nullptr);
    return g_thread != nullptr;
}

void ColertStop() {
    SetEvent(g_stop);
    WaitForSingleObject(g_thread, 5000);
    ColertLog(L"Плагин остановлен");
}

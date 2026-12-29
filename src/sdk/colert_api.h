// API Colert. Подключается к плагинам и утилитам автоматически.
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Код должен определить две функции:
//   BOOL ColertStart()   запуск. Верните FALSE, если работать нельзя.
//   void ColertStop()    остановка. Уберите окна и дождитесь своих потоков.
// Долгую работу и окна запускайте в отдельном потоке: ColertStart должна быстро вернуть управление.
#pragma once
#include <winsock2.h>
#include <windows.h>

#include <cstdarg>
#include <cstdio>
#include <string>

extern "C" __declspec(dllexport) BOOL ColertStart();
extern "C" __declspec(dllexport) void ColertStop();

// Пишет строку в консоль Colert. Формат как у wprintf, строки передавайте через %ls.
inline void ColertLog(const wchar_t* format, ...) {
    wchar_t text[2048];
    va_list args;
    va_start(args, format);
    _vsnwprintf(text, 2047, format, args);
    va_end(args);
    text[2047] = 0;
    char line[2048 * 3 + 2];
    int size = WideCharToMultiByte(CP_UTF8, 0, text, -1, line, sizeof line - 1, nullptr, nullptr);
    if (size <= 0) return;
    line[size - 1] = '\n';
    DWORD written = 0;
    WriteFile(GetStdHandle(STD_ERROR_HANDLE), line, static_cast<DWORD>(size), &written, nullptr);
}

// Папка для данных. Сохраняется при обновлении.
inline std::wstring ColertDataDir() {
    wchar_t path[MAX_PATH * 4];
    DWORD n = GetEnvironmentVariableW(L"COLERT_DATA_DIR", path, ARRAYSIZE(path));
    return n && n < ARRAYSIZE(path) ? std::wstring(path, n) : std::wstring();
}

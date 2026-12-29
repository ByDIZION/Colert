/*colert
id = "MOD_ID"
name = "Моя утилита"
version = "0.1.0"
kind = "utility"
summary = "Открывает окно с текстом"
author = "Я"
license = "MIT"
tags = ["пример"]
libs = []
# Значок и снимки: прямые ссылки на картинки с GitHub или Imgur, например "https://i.imgur.com/имя.png"
icon = ""
photos = []
description = """
Здесь подробное описание. Ссылки пишутся так: [текст](https://example.com).
"""
# Видно по кнопке «Изменения». Новые версии дописывайте сверху.
changes = """
0.1.0
- Первая версия.
"""
*/

HWND g_window;
HANDLE g_thread;

LRESULT CALLBACK WindowProc(HWND window, UINT message, WPARAM w, LPARAM l) {
    switch (message) {
        case WM_PAINT: {
            PAINTSTRUCT paint;
            HDC dc = BeginPaint(window, &paint);
            RECT area;
            GetClientRect(window, &area);
            DrawTextW(dc, L"Привет из Colert!", -1, &area, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            EndPaint(window, &paint);
            return 0;
        }
        case WM_DESTROY:
            PostQuitMessage(0);
            return 0;
    }
    return DefWindowProcW(window, message, w, l);
}

DWORD WINAPI WindowThread(void*) {
    WNDCLASSW type = {};
    type.lpfnWndProc = WindowProc;
    type.hInstance = GetModuleHandleW(nullptr);
    type.hCursor = LoadCursorW(nullptr, MAKEINTRESOURCEW(32512));
    type.hbrBackground = reinterpret_cast<HBRUSH>(COLOR_WINDOW + 1);
    type.lpszClassName = L"MOD_ID";
    RegisterClassW(&type);
    g_window = CreateWindowW(type.lpszClassName, L"Моя утилита", WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                             CW_USEDEFAULT, CW_USEDEFAULT, 480, 320, nullptr, nullptr, type.hInstance, nullptr);
    ColertLog(L"Окно открыто");
    MSG message;
    while (GetMessageW(&message, nullptr, 0, 0) > 0) {
        TranslateMessage(&message);
        DispatchMessageW(&message);
    }
    ColertLog(L"Окно закрыто");
    ExitProcess(0);  // пользователь закрыл окно, утилита больше не нужна
}

BOOL ColertStart() {
    g_thread = CreateThread(nullptr, 0, WindowThread, nullptr, 0, nullptr);
    return g_thread != nullptr;
}

void ColertStop() {
    PostMessageW(g_window, WM_CLOSE, 0, 0);
    WaitForSingleObject(g_thread, 5000);
}

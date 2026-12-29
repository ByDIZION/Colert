/*colert
id = "MOD_ID"
name = "My utility"
version = "0.1.0"
kind = "utility"
summary = "Opens a window with text"
author = "Me"
license = "MIT"
tags = ["example"]
libs = []
# Icon and screenshots: direct links to pictures on GitHub or Imgur, e.g. "https://i.imgur.com/name.png"
icon = ""
photos = []
description = """
A longer description. Links look like this: [text](https://example.com).
"""
# Shown by the Changes button. Add new versions on top.
changes = """
0.1.0
- First version.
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
            DrawTextW(dc, L"Hello from Colert!", -1, &area, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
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
    g_window = CreateWindowW(type.lpszClassName, L"My utility", WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                             CW_USEDEFAULT, CW_USEDEFAULT, 480, 320, nullptr, nullptr, type.hInstance, nullptr);
    ColertLog(L"Window opened");
    MSG message;
    while (GetMessageW(&message, nullptr, 0, 0) > 0) {
        TranslateMessage(&message);
        DispatchMessageW(&message);
    }
    ColertLog(L"Window closed");
    ExitProcess(0);  // the user closed the window, so the utility is done
}

BOOL ColertStart() {
    g_thread = CreateThread(nullptr, 0, WindowThread, nullptr, 0, nullptr);
    return g_thread != nullptr;
}

void ColertStop() {
    PostMessageW(g_window, WM_CLOSE, 0, 0);
    WaitForSingleObject(g_thread, 5000);
}

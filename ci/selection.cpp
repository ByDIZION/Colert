/*colert
id = "selection-colors"
name = "Цвет Выделения Мышью"
version = "1.0.0"
kind = "plugin"
summary = "Меняет синий цвет выделения: текст, рамку на рабочем столе, пункты в списках"
author = "dizion"
license = "GPL-3.0-or-later"
homepage = "https://github.com/ByDIZION/colert-plugins/blob/main/plugins/selection-colors/main.cpp"
tags = ["выделение", "цвет", "мышь", "рамка", "рабочий стол", "текст", "подсветка", "оформление", "selection", "highlight", "color", "mouse", "desktop"]
libs = ["gdiplus", "comdlg32", "dwmapi"]
description = """
Заменяет стандартный синий цвет, которым Windows отмечает выделенное: рамку при выделении на рабочем столе, текст в полях и имена файлов при переименовании, пункты в списках.

• Семь готовых наборов: белый с серым текстом, графит, янтарь, мята, лаванда, роза и лайм.
• Свои цвета фона, текста и рамки. Результат виден сразу.

Настройки открываются кнопкой «Настроить» в Colert. Если остановить или удалить плагин, вернутся прежние цвета. В реестр он ничего не пишет.

Некоторые программы увидят новый цвет только после перезапуска. Браузеры на основе Chrome, Telegram и новые приложения Windows 11 рисуют выделение сами, на них плагин не действует. То же с подсветкой значков и файлов в Проводнике.
"""
changes = """
1.0.0 (30.12.2026)
- Первая версия.
"""
*/
/*colert-en
name = "Mouse Selection Colours"
summary = "Replaces the blue selection colour: text, the desktop selection box, list items"
description = """
Replaces the default blue that Windows uses for anything selected: the selection box on the desktop, text in fields, file names while renaming, items in lists.

• Seven ready-made sets: white with grey text, graphite, amber, mint, lavender, rose and lime.
• Your own colours for background, text and box. You see the result at once.

Settings open with the “Set up” button in Colert. Stop or remove the plugin and the previous colours come back. It writes nothing to the registry.

Some programs pick up the new colour only after a restart. Chrome-based browsers, Telegram and new Windows 11 apps draw the selection themselves, so the plugin does not affect them. The same goes for highlighted icons and files in File Explorer.
"""
changes = """
1.0.0 (30.12.2026)
- First version.
"""
*/

// Цвета меняет SetSysColors: они живут до выхода из Windows и нигде не сохраняются. Прежние цвета
// всегда лежат в реестре пользователя, поэтому вернуть их можно даже после сбоя.

#include <commdlg.h>
#include <dwmapi.h>
#include <windowsx.h>
#include <algorithm>
using std::max;
using std::min;
#include <gdiplus.h>
#include <string>

namespace {

struct Colors {
    COLORREF back, text, band;
    bool operator==(const Colors&) const = default;
};

constexpr COLORREF Hex(unsigned v) { return RGB((v >> 16) & 255, (v >> 8) & 255, v & 255); }

const Colors kWindows = { Hex(0x0078D7), Hex(0xFFFFFF), Hex(0x0066CC) };

struct Preset {
    const wchar_t* ru;
    const wchar_t* en;
    Colors colors;
};

const Preset kPresets[] = {
    { L"Белый", L"White", { Hex(0xFFFFFF), Hex(0x6B6F75), Hex(0x8A9097) } },
    { L"Графит", L"Graphite", { Hex(0x4A5058), Hex(0xFFFFFF), Hex(0x6B737C) } },
    { L"Янтарь", L"Amber", { Hex(0xF4A63C), Hex(0x1D1405), Hex(0xC77D14) } },
    { L"Мята", L"Mint", { Hex(0x7FD1AE), Hex(0x0E2A20), Hex(0x2E9A70) } },
    { L"Лаванда", L"Lavender", { Hex(0xB9A5F5), Hex(0x1C1436), Hex(0x7A5FD6) } },
    { L"Роза", L"Rose", { Hex(0xF2A0B5), Hex(0x3A0F1C), Hex(0xD0567A) } },
    { L"Лайм", L"Lime", { Hex(0xC4E35A), Hex(0x1E2605), Hex(0x7E9A1C) } },
    { L"Как в Windows", L"Windows blue", kWindows },
};

constexpr COLORREF kGround = Hex(0x15181C), kRaised = Hex(0x2A3037), kLine = Hex(0x3A424A), kTextColor = Hex(0xEDEEEA),
                   kMuted = Hex(0x9DA5AC), kAccent = Hex(0xF4A63C);
constexpr int kWidth = 460, kHeight = 610;
constexpr int kPresetCount = ARRAYSIZE(kPresets), kZones = kPresetCount + 3;
constexpr UINT WM_OPEN = WM_APP + 1, WM_LEAVE = WM_APP + 2;

HANDLE g_thread;
HWND g_window;
Colors g_colors = kPresets[0].colors;
std::wstring g_file;
int g_hot = -1, g_focus = -1;
bool g_choosing = false, g_quitting = false;

bool English() {
    static const bool english = [] {
        wchar_t lang[8] = {};
        return GetEnvironmentVariableW(L"COLERT_LANG", lang, 8) && wcscmp(lang, L"en") == 0;
    }();
    return english;
}
const wchar_t* T(const wchar_t* ru, const wchar_t* en) { return English() ? en : ru; }

// --- Цвета Windows -------------------------------------------------------------------------------

const int kWhich[] = { COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_HOTLIGHT };

void Apply(const Colors& c) {
    const COLORREF values[] = { c.back, c.text, c.band };
    bool same = true;
    for (int i = 0; i < 3; i++) same = same && GetSysColor(kWhich[i]) == values[i];
    // Лишний вызов заставил бы перерисоваться все окна, а нас ещё и зациклил бы на WM_SYSCOLORCHANGE.
    if (!same && !SetSysColors(3, kWhich, values)) ColertLog(L"Windows не приняла цвета, ошибка %lu", GetLastError());
}

/// Прежние цвета: то, что записано у пользователя, а если ничего, то стандартные.
Colors Original() {
    const auto read = [](const wchar_t* name, COLORREF fallback) {
        wchar_t text[64] = {};
        DWORD size = sizeof(text);
        int r, g, b;
        if (RegGetValueW(HKEY_CURRENT_USER, L"Control Panel\\Colors", name, RRF_RT_REG_SZ, nullptr, text, &size) != ERROR_SUCCESS ||
            swscanf(text, L"%d %d %d", &r, &g, &b) != 3) return fallback;
        return RGB(r, g, b);
    };
    return { read(L"Hilight", kWindows.back), read(L"HilightText", kWindows.text), read(L"HotTrackingColor", kWindows.band) };
}

void Load() {
    const auto read = [](const wchar_t* key, COLORREF fallback) {
        const int v = GetPrivateProfileIntW(L"colors", key, -1, g_file.c_str());
        return v < 0 || v > 0xFFFFFF ? fallback : Hex(v);
    };
    g_colors = { read(L"back", g_colors.back), read(L"text", g_colors.text), read(L"band", g_colors.band) };
}

void Save() {
    const auto write = [](const wchar_t* key, COLORREF c) {
        WritePrivateProfileStringW(L"colors", key, std::to_wstring(GetRValue(c) << 16 | GetGValue(c) << 8 | GetBValue(c)).c_str(), g_file.c_str());
    };
    write(L"back", g_colors.back);
    write(L"text", g_colors.text);
    write(L"band", g_colors.band);
}

void Change(const Colors& c) {
    g_colors = c;
    Save();
    Apply(c);
    InvalidateRect(g_window, nullptr, FALSE);
}

// --- Окно ----------------------------------------------------------------------------------------

int S(int v) { return MulDiv(v, GetDpiForWindow(g_window), 96); }

RECT Box(int x, int y, int w, int h) { return { S(x), S(y), S(x + w), S(y + h) }; }

/// Сначала готовые наборы, затем три своих цвета.
RECT Zone(int i) {
    if (i < kPresetCount) return Box(24 + i % 4 * 105, 288 + i / 4 * 70, 97, 62);
    return Box(24, 466 + (i - kPresetCount) * 36, 412, 32);
}

int HitTest(POINT p) {
    for (int i = 0; i < kZones; i++) {
        const RECT r = Zone(i);
        if (PtInRect(&r, p)) return i;
    }
    return -1;
}

Gdiplus::Color Paint(COLORREF c, BYTE alpha = 255) { return { alpha, GetRValue(c), GetGValue(c), GetBValue(c) }; }

void Round(HDC dc, const RECT& r, COLORREF fill, COLORREF line, int radius, int width = 1) {
    Gdiplus::Graphics g(dc);
    g.SetSmoothingMode(Gdiplus::SmoothingModeAntiAlias);
    const float w = static_cast<float>(S(width)), d = static_cast<float>(S(radius) * 2);
    const float x = r.left + w / 2, y = r.top + w / 2, right = r.right - w / 2 - 1, bottom = r.bottom - w / 2 - 1;
    Gdiplus::GraphicsPath path;
    path.AddArc(x, y, d, d, 180, 90);
    path.AddArc(right - d, y, d, d, 270, 90);
    path.AddArc(right - d, bottom - d, d, d, 0, 90);
    path.AddArc(x, bottom - d, d, d, 90, 90);
    path.CloseFigure();
    const Gdiplus::SolidBrush brush(Paint(fill));
    const Gdiplus::Pen pen(Paint(line), w);
    g.FillPath(&brush, &path);
    g.DrawPath(&pen, &path);
}

int Write(HDC dc, const wchar_t* text, RECT r, int size, int weight, COLORREF color, UINT format) {
    const HFONT font = CreateFontW(-S(size), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, L"Segoe UI");
    const HGDIOBJ old = SelectObject(dc, font);
    SetTextColor(dc, color);
    RECT measured = r;
    DrawTextW(dc, text, -1, &measured, (format & ~(DT_CENTER | DT_RIGHT | DT_VCENTER)) | DT_CALCRECT);
    DrawTextW(dc, text, -1, &r, format);
    SelectObject(dc, old);
    DeleteObject(font);
    return measured.right - measured.left;
}

void Fill(HDC dc, const RECT& r, COLORREF c) {
    const HBRUSH brush = CreateSolidBrush(c);
    FillRect(dc, &r, brush);
    DeleteObject(brush);
}

/// Кусочек рабочего стола с рамкой и строка с выделенным текстом.
void DrawPreview(HDC dc) {
    const RECT desk = Box(24, 64, 412, 124);
    {
        Gdiplus::Graphics g(dc);
        const Gdiplus::Rect area(desk.left, desk.top, desk.right - desk.left, desk.bottom - desk.top);
        const Gdiplus::LinearGradientBrush sky(area, Paint(Hex(0x24465C)), Paint(Hex(0x101E2B)), 60.0f);
        g.FillRectangle(&sky, area);
        const Gdiplus::SolidBrush folder(Paint(Hex(0xF2C14E))), flap(Paint(Hex(0xD9A233)));
        for (int i = 0; i < 2; i++) {
            const int x = 78 + i * 120;
            g.FillRectangle(&flap, S(x), S(88), S(22), S(8));
            g.FillRectangle(&folder, S(x), S(92), S(48), S(34));
        }
        const Gdiplus::Rect band(S(52), S(76), S(258), S(92));
        const Gdiplus::SolidBrush haze(Paint(g_colors.band, 90));
        const Gdiplus::Pen edge(Paint(g_colors.back), static_cast<float>(S(1)));
        g.FillRectangle(&haze, band);
        g.DrawRectangle(&edge, band);
    }
    Write(dc, T(L"Музыка", L"Music"), Box(52, 134, 100, 20), 13, FW_NORMAL, kTextColor, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    const RECT name = Box(184, 134, 76, 20);
    Fill(dc, name, g_colors.back);
    Write(dc, T(L"Папка", L"Folder"), name, 13, FW_NORMAL, g_colors.text, DT_CENTER | DT_SINGLELINE | DT_VCENTER);

    RECT line = Box(24, 188, 412, 48);
    Fill(dc, line, RGB(255, 255, 255));
    const UINT format = DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;
    line.left += S(16);
    line.left += Write(dc, T(L"Обычный текст, ", L"Plain text, "), line, 15, FW_NORMAL, Hex(0x202020), format);
    const wchar_t* selected = T(L"выделенный текст", L"selected text");
    const int width = Write(dc, selected, line, 15, FW_NORMAL, RGB(255, 255, 255), format);
    Fill(dc, { line.left, line.top + S(12), line.left + width, line.bottom - S(12) }, g_colors.back);
    Write(dc, selected, line, 15, FW_NORMAL, g_colors.text, format);
}

void Draw(HDC dc) {
    RECT all;
    GetClientRect(g_window, &all);
    Fill(dc, all, kGround);
    SetBkMode(dc, TRANSPARENT);
    const UINT plain = DT_LEFT | DT_SINGLELINE | DT_VCENTER;
    Write(dc, T(L"Цвет выделения", L"Selection colours"), Box(24, 16, 412, 36), 22, FW_SEMIBOLD, kTextColor, plain);
    DrawPreview(dc);
    Write(dc, T(L"Готовые наборы", L"Ready-made sets"), Box(24, 254, 412, 24), 15, FW_SEMIBOLD, kTextColor, plain);
    for (int i = 0; i < kPresetCount; i++) {
        const Preset& p = kPresets[i];
        const RECT r = Zone(i);
        const bool on = p.colors == g_colors;
        const COLORREF line = on ? kAccent : i == g_focus ? kTextColor : i == g_hot ? kMuted : kLine;
        Round(dc, r, kRaised, line, 8, on || i == g_focus ? 2 : 1);
        const RECT chip = { r.left + S(10), r.top + S(9), r.right - S(10), r.top + S(33) };
        Round(dc, chip, p.colors.back, p.colors.back, 5);
        Write(dc, T(L"Текст", L"Text"), chip, 13, FW_SEMIBOLD, p.colors.text, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
        Write(dc, T(p.ru, p.en), { r.left, r.top + S(35), r.right, r.bottom - S(5) }, 12, FW_NORMAL, on ? kTextColor : kMuted,
              DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    }
    Write(dc, T(L"Свои цвета", L"Your own colours"), Box(24, 434, 412, 24), 15, FW_SEMIBOLD, kTextColor, plain);
    const wchar_t* names[] = { T(L"Фон и край рамки", L"Background and box edge"), T(L"Текст", L"Text"),
                               T(L"Заливка рамки и ссылки в старых окнах", L"Box fill and links in older windows") };
    const COLORREF values[] = { g_colors.back, g_colors.text, g_colors.band };
    for (int i = 0; i < 3; i++) {
        const int zone = kPresetCount + i;
        RECT r = Zone(zone);
        Round(dc, r, kRaised, zone == g_focus ? kTextColor : zone == g_hot ? kMuted : kRaised, 7, zone == g_focus ? 2 : 1);
        Round(dc, { r.right - S(44), r.top + S(7), r.right - S(10), r.bottom - S(7) }, values[i], kLine, 4);
        r.left += S(12);
        Write(dc, names[i], r, 14, FW_NORMAL, kTextColor, plain);
    }
    Write(dc, T(L"Часть программ увидит новый цвет после перезапуска.", L"Some programs pick up the new colour after a restart."),
          Box(24, 578, 412, 20), 12, FW_NORMAL, kMuted, plain);
}

void Press(int zone) {
    if (zone < 0) return;
    if (zone < kPresetCount) return Change(kPresets[zone].colors);
    if (g_choosing) return;
    static COLORREF custom[16];
    for (int i = 0; i < kPresetCount; i++) custom[i] = kPresets[i].colors.back;
    Colors next = g_colors;
    COLORREF& value = zone == kPresetCount ? next.back : zone == kPresetCount + 1 ? next.text : next.band;
    CHOOSECOLORW ask = { sizeof(ask) };
    ask.hwndOwner = g_window;
    ask.lpCustColors = custom;
    ask.rgbResult = value;
    ask.Flags = CC_RGBINIT | CC_FULLOPEN;
    g_choosing = true;
    const bool ok = ChooseColorW(&ask);
    g_choosing = false;
    if (g_quitting) return PostMessageW(g_window, WM_LEAVE, 0, 0), void();
    if (ok) {
        value = ask.rgbResult;
        Change(next);
    }
}

LRESULT CALLBACK Proc(HWND window, UINT message, WPARAM wp, LPARAM lp) {
    switch (message) {
        case WM_OPEN:
            ShowWindow(window, IsIconic(window) ? SW_RESTORE : SW_SHOW);
            SetForegroundWindow(window);
            return 0;
        case WM_LEAVE:
            g_quitting = true;
            // Сначала закроется окно выбора цвета, оно пришлёт WM_LEAVE ещё раз.
            if (g_choosing) EnumThreadWindows(GetCurrentThreadId(), [](HWND w, LPARAM) -> BOOL {
                if (w != g_window && IsWindowVisible(w)) PostMessageW(w, WM_COMMAND, IDCANCEL, 0);
                return TRUE;
            }, 0);
            else DestroyWindow(window);
            return 0;
        case WM_CLOSE:
            ShowWindow(window, SW_HIDE);
            return 0;
        case WM_DESTROY:
            PostQuitMessage(0);
            return 0;
        case WM_SYSCOLORCHANGE:
        case WM_THEMECHANGED:
            // Смена темы Windows возвращает синий.
            if (!g_quitting) SetTimer(window, 1, 500, nullptr);
            return 0;
        case WM_TIMER:
            KillTimer(window, 1);
            if (!g_quitting) Apply(g_colors);
            return 0;
        case WM_ERASEBKGND:
            return 1;
        case WM_PAINT: {
            PAINTSTRUCT ps;
            const HDC dc = BeginPaint(window, &ps);
            RECT r;
            GetClientRect(window, &r);
            const HDC memory = CreateCompatibleDC(dc);
            const HBITMAP bitmap = CreateCompatibleBitmap(dc, r.right, r.bottom);
            const HGDIOBJ old = SelectObject(memory, bitmap);
            Draw(memory);
            BitBlt(dc, 0, 0, r.right, r.bottom, memory, 0, 0, SRCCOPY);
            SelectObject(memory, old);
            DeleteObject(bitmap);
            DeleteDC(memory);
            EndPaint(window, &ps);
            return 0;
        }
        case WM_MOUSEMOVE: {
            const int hot = HitTest({ GET_X_LPARAM(lp), GET_Y_LPARAM(lp) });
            if (hot != g_hot) {
                g_hot = hot;
                InvalidateRect(window, nullptr, FALSE);
            }
            TRACKMOUSEEVENT leave = { sizeof(leave), TME_LEAVE, window, 0 };
            TrackMouseEvent(&leave);
            return 0;
        }
        case WM_MOUSELEAVE:
            g_hot = -1;
            InvalidateRect(window, nullptr, FALSE);
            return 0;
        case WM_SETCURSOR:
            if (LOWORD(lp) != HTCLIENT) break;
            SetCursor(LoadCursorW(nullptr, g_hot >= 0 ? IDC_HAND : IDC_ARROW));
            return TRUE;
        case WM_LBUTTONDOWN:
            g_focus = -1;
            Press(HitTest({ GET_X_LPARAM(lp), GET_Y_LPARAM(lp) }));
            return 0;
        case WM_KEYDOWN: {
            const int step = wp == VK_TAB ? (GetKeyState(VK_SHIFT) < 0 ? -1 : 1) : wp == VK_RIGHT ? 1 : wp == VK_LEFT ? -1 : wp == VK_DOWN ? 4 : wp == VK_UP ? -4 : 0;
            if (step) g_focus = g_focus < 0 ? 0 : (g_focus + step + kZones) % kZones;
            else if (wp == VK_RETURN || wp == VK_SPACE) Press(g_focus);
            else if (wp == VK_ESCAPE) ShowWindow(window, SW_HIDE);
            InvalidateRect(window, nullptr, FALSE);
            return 0;
        }
        case WM_DPICHANGED: {
            const RECT* r = reinterpret_cast<RECT*>(lp);
            SetWindowPos(window, nullptr, r->left, r->top, r->right - r->left, r->bottom - r->top, SWP_NOZORDER | SWP_NOACTIVATE);
            InvalidateRect(window, nullptr, FALSE);
            return 0;
        }
    }
    return DefWindowProcW(window, message, wp, lp);
}

DWORD WINAPI Work(void* ready) {
    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    ULONG_PTR gdiplus;
    Gdiplus::GdiplusStartupInput input;
    Gdiplus::GdiplusStartup(&gdiplus, &input, nullptr);
    WNDCLASSW type = {};
    type.lpfnWndProc = Proc;
    type.hInstance = GetModuleHandleW(nullptr);
    type.hIcon = LoadIconW(type.hInstance, MAKEINTRESOURCEW(1));
    type.lpszClassName = L"ColertSelectionColors";
    RegisterClassW(&type);
    constexpr DWORD style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    g_window = CreateWindowExW(0, type.lpszClassName, T(L"Цвет Выделения Мышью", L"Mouse Selection Colours"), style, CW_USEDEFAULT, CW_USEDEFAULT, 100, 100,
                               nullptr, nullptr, type.hInstance, nullptr);
    if (g_window) {
        const BOOL dark = TRUE;
        DwmSetWindowAttribute(g_window, 20, &dark, sizeof(dark));
        RECT r = { 0, 0, S(kWidth), S(kHeight) };
        AdjustWindowRectExForDpi(&r, style, FALSE, 0, GetDpiForWindow(g_window));
        MONITORINFO screen = { sizeof(screen) };
        GetMonitorInfoW(MonitorFromWindow(g_window, MONITOR_DEFAULTTOPRIMARY), &screen);
        const int w = r.right - r.left, h = r.bottom - r.top;
        SetWindowPos(g_window, nullptr, (screen.rcWork.left + screen.rcWork.right - w) / 2,
                     max<LONG>(screen.rcWork.top, (screen.rcWork.top + screen.rcWork.bottom - h) / 2), w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        SetTimer(g_window, 1, 10, nullptr);  // цвета сменим, когда окно уже отвечает: о них узнают все окна сразу
    }
    SetEvent(ready);
    MSG message;
    while (g_window && GetMessageW(&message, nullptr, 0, 0) > 0) {
        TranslateMessage(&message);
        DispatchMessageW(&message);
    }
    Gdiplus::GdiplusShutdown(gdiplus);
    return 0;
}

}  // namespace

BOOL ColertStart() {
    g_file = std::wstring(ColertDataDir()) + L"\\settings.ini";
    const bool first = GetFileAttributesW(g_file.c_str()) == INVALID_FILE_ATTRIBUTES;
    Load();
    const HANDLE ready = CreateEventW(nullptr, TRUE, FALSE, nullptr);
    g_thread = CreateThread(nullptr, 0, Work, ready, 0, nullptr);
    if (g_thread) WaitForSingleObject(ready, INFINITE);
    CloseHandle(ready);
    if (!g_window) return FALSE;
    if (first) {
        Save();
        PostMessageW(g_window, WM_OPEN, 0, 0);
    }
    return TRUE;
}

void ColertStop() {
    PostMessageW(g_window, WM_LEAVE, 0, 0);
    WaitForSingleObject(g_thread, 5000);
    Apply(Original());
}

// Кнопка «Настроить» в Colert.
extern "C" __declspec(dllexport) void ColertOpen() {
    AllowSetForegroundWindow(GetCurrentProcessId());
    PostMessageW(g_window, WM_OPEN, 0, 0);
}

/*colert
id = "mini-bin"
version = "1.0.0"
kind = "utility"
author = "dizion"
license = "GPL-3.0-or-later"
homepage = "https://github.com/ByDIZION/colert-utilities/blob/main/utilities/mini-bin/main.cpp"
tags = ["корзина", "мини корзина", "очистить", "трей", "часы", "значок", "панель задач", "удалённые файлы", "мусор", "recycle bin", "trash", "tray", "empty", "minibin"]
libs = ["gdiplus", "dwmapi", "advapi32"]
*/

// Значок корзины у часов. Сколько в ней файлов и какого размера, говорит сама Windows (SHQueryRecycleBin),
// открывает и очищает её тоже Windows. Своего здесь только значок, меню и настройки.

#include <dwmapi.h>
#include <shellapi.h>
#include <shlobj.h>
#include <windowsx.h>
#include <algorithm>
using std::max;
using std::min;
#include <gdiplus.h>
#include <atomic>
#include <string>

namespace {

constexpr COLORREF Hex(unsigned v) { return RGB((v >> 16) & 255, (v >> 8) & 255, v & 255); }
constexpr COLORREF kGround = Hex(0x15181C), kRaised = Hex(0x2A3037), kLine = Hex(0x3A424A), kTextColor = Hex(0xEDEEEA),
                   kMuted = Hex(0x9DA5AC), kAccent = Hex(0xF4A63C), kOnAccent = Hex(0x1D1405);
constexpr int kWidth = 460, kHeight = 602, kFull = 4;
constexpr UINT WM_OPEN = WM_APP + 1, WM_LEAVE = WM_APP + 2, WM_TRAY = WM_APP + 3, WM_CHANGED = WM_APP + 4, WM_COUNTED = WM_APP + 5;
constexpr UINT kIconId = 0xB1;
constexpr UINT_PTR kSoon = 1, kNowAndThen = 2, kIconAgain = 3;
enum Menu { kOpen = 1, kEmpty, kSettings, kQuit };
enum Style { kColour, kLight, kDark, kLikeBar };

HANDLE g_thread, g_counter, g_count, g_stop;
HWND g_window;
UINT g_barCreated;
ULONG g_watch;
std::wstring g_file;
std::atomic<long long> g_files = 0, g_bytes = 0, g_room = 0;
std::atomic<bool> g_emptying = false;
int g_hot = -1, g_focus = -1;
HICON g_icon;

struct Settings {
    int style = kColour;
    int doubleClick = 1;  // 0 открыть, 1 очистить
    int limit = 1;        // с какого размера корзина полная, номер в kLimits
    int ask = 1, sound = 1;
} g_settings;

const long long kLimits[] = { 1ll << 30, 5ll << 30, 20ll << 30, 0 };  // 0: сколько разрешает Windows

bool English() {
    static const bool english = [] {
        wchar_t lang[8] = {};
        return GetEnvironmentVariableW(L"COLERT_LANG", lang, 8) && wcscmp(lang, L"en") == 0;
    }();
    return english;
}
const wchar_t* T(const wchar_t* ru, const wchar_t* en) { return English() ? en : ru; }

// --- Настройки -----------------------------------------------------------------------------------

struct Field {
    const wchar_t* name;
    int Settings::* value;
    int count;
};
const Field kFields[] = { { L"style", &Settings::style, 4 }, { L"double", &Settings::doubleClick, 2 }, { L"limit", &Settings::limit, 4 },
                          { L"ask", &Settings::ask, 2 }, { L"sound", &Settings::sound, 2 } };

void Load() {
    for (const Field& f : kFields) {
        const int v = GetPrivateProfileIntW(L"bin", f.name, g_settings.*f.value, g_file.c_str());
        if (v >= 0 && v < f.count) g_settings.*f.value = v;
    }
}

void Save() {
    for (const Field& f : kFields) WritePrivateProfileStringW(L"bin", f.name, std::to_wstring(g_settings.*f.value).c_str(), g_file.c_str());
}

// --- Корзина -------------------------------------------------------------------------------------

/// Сколько корзина может занять на всех дисках. Windows хранит это отдельно для каждого, в мегабайтах.
long long Room() {
    HKEY volumes;
    long long total = 0;
    if (RegOpenKeyExW(HKEY_CURRENT_USER, L"Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\BitBucket\\Volume", 0, KEY_READ, &volumes) == ERROR_SUCCESS) {
        wchar_t name[100];
        for (DWORD i = 0, size = 100; RegEnumKeyExW(volumes, i, name, &size, nullptr, nullptr, nullptr, nullptr) == ERROR_SUCCESS; i++, size = 100) {
            DWORD megabytes = 0, length = sizeof(megabytes);
            // Записи отключённых дисков остаются, их не считаем.
            const bool here = GetDriveTypeW((std::wstring(L"\\\\?\\Volume") + name + L"\\").c_str()) == DRIVE_FIXED;
            if (here && RegGetValueW(volumes, name, L"MaxCapacity", RRF_RT_REG_DWORD, nullptr, &megabytes, &length) == ERROR_SUCCESS) total += static_cast<long long>(megabytes) << 20;
        }
        RegCloseKey(volumes);
    }
    return total > 0 ? total : 20ll << 30;
}

/// Большую корзину Windows считает долго, поэтому в отдельном потоке.
DWORD WINAPI Count(void*) {
    const HANDLE wait[] = { g_stop, g_count };
    while (WaitForMultipleObjects(2, wait, FALSE, INFINITE) == WAIT_OBJECT_0 + 1) {
        SHQUERYRBINFO info = { sizeof(info) };
        if (FAILED(SHQueryRecycleBinW(nullptr, &info))) continue;
        g_room = Room();
        const bool files = g_files.exchange(info.i64NumItems) != info.i64NumItems, bytes = g_bytes.exchange(info.i64Size) != info.i64Size;
        if (files || bytes) PostMessageW(g_window, WM_COUNTED, 0, 0);
    }
    return 0;
}

int Level() {
    const long long files = g_files, bytes = g_bytes;
    if (files <= 0) return 0;
    long long full = kLimits[g_settings.limit];
    if (!full) full = max(1ll, g_room.load());
    return static_cast<int>(std::clamp(bytes * kFull / full + 1, 1ll, static_cast<long long>(kFull)));
}

std::wstring Size(long long bytes) {
    const wchar_t* ru[] = { L"Б", L"КБ", L"МБ", L"ГБ", L"ТБ" };
    const wchar_t* en[] = { L"B", L"KB", L"MB", L"GB", L"TB" };
    double v = static_cast<double>(bytes);
    int unit = 0;
    for (; v >= 1000 && unit < 4; unit++) v /= 1024;
    wchar_t text[40];
    swprintf(text, 40, unit && v < 10 ? L"%.1f" : L"%.0f", v);
    if (!English())
        for (wchar_t* c = text; *c; c++)
            if (*c == L'.') *c = L',';
    return std::wstring(text) + L" " + (English() ? en : ru)[unit];
}

std::wstring Contents() {
    const long long n = g_files;
    if (n <= 0) return T(L"Пусто", L"Empty");
    const wchar_t* word;
    if (English()) word = n == 1 ? L" item, " : L" items, ";
    else if (n % 10 == 1 && n % 100 != 11) word = L" файл, ";
    else if (n % 10 >= 2 && n % 10 <= 4 && (n % 100 < 12 || n % 100 > 14)) word = L" файла, ";
    else word = L" файлов, ";
    return std::to_wstring(n) + word + Size(g_bytes);
}

void OpenBin() {
    AllowSetForegroundWindow(ASFW_ANY);
    ShellExecuteW(nullptr, L"open", L"shell:RecycleBinFolder", nullptr, nullptr, SW_SHOWNORMAL);
}

/// Очистка может идти долго и сама задаёт вопрос, поэтому тоже отдельно от окна.
void EmptyBin() {
    if (g_files <= 0 || g_emptying.exchange(true)) return;
    const DWORD flags = SHERB_NOPROGRESSUI | (g_settings.ask ? 0 : SHERB_NOCONFIRMATION) | (g_settings.sound ? 0 : SHERB_NOSOUND);
    const HANDLE thread = CreateThread(nullptr, 0, [](void* flags) -> DWORD {
        CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
        const HRESULT hr = SHEmptyRecycleBinW(nullptr, nullptr, static_cast<DWORD>(reinterpret_cast<UINT_PTR>(flags)));
        if (FAILED(hr) && hr != HRESULT_FROM_WIN32(ERROR_CANCELLED) && hr != E_UNEXPECTED) ColertLog(L"Не удалось очистить корзину, код %08lx", hr);
        CoUninitialize();
        g_emptying = false;
        SetEvent(g_count);
        return 0;
    }, reinterpret_cast<void*>(static_cast<UINT_PTR>(flags)), 0, nullptr);
    if (thread) CloseHandle(thread);
    else g_emptying = false;
}

// --- Значок --------------------------------------------------------------------------------------

Gdiplus::Color Paint(COLORREF c, BYTE alpha = 255) { return { alpha, GetRValue(c), GetGValue(c), GetBValue(c) }; }

/// Корзина в квадрате size: крышка с ручкой, стакан сужается книзу, внутри столько, на сколько она заполнена.
void DrawBin(Gdiplus::Graphics& g, float x, float y, float size, int level, int style, bool lightBar) {
    using namespace Gdiplus;
    if (style == kLikeBar) style = lightBar ? kDark : kLight;
    const COLORREF edge = style == kColour ? Hex(0x9CC4DE) : style == kLight ? Hex(0xFFFFFF) : Hex(0x1B1B1B);
    const COLORREF fill = style != kColour ? edge : level >= kFull ? Hex(0xEF6F5E) : Hex(0xF4A63C);
    const float u = size / 16, line = max(1.0f, u * 1.15f);
    g.SetSmoothingMode(SmoothingModeAntiAlias);
    g.SetPixelOffsetMode(PixelOffsetModeHalf);
    const auto at = [&](float px, float py) { return PointF(x + px * u, y + py * u); };
    const float top = 5.0f, bottom = 14.6f, wide = 5.3f, narrow = 4.2f;
    const auto half = [&](float py) { return wide + (narrow - wide) * (py - top) / (bottom - top); };
    const PointF cup[] = { at(8 - wide, top), at(8 + wide, top), at(8 + narrow, bottom), at(8 - narrow, bottom) };
    if (style == kColour) {
        const SolidBrush glass(Paint(Hex(0x3E6C8A), 150));
        g.FillPolygon(&glass, cup, 4);
    }
    if (level > 0) {
        const float gap = style == kColour ? 0.0f : 1.35f, floor = bottom - gap, up = floor - (floor - top - 0.4f) * level / kFull;
        const PointF pile[] = { at(8 - half(up) + gap, up), at(8 + half(up) - gap, up), at(8 + half(floor) - gap, floor), at(8 - half(floor) + gap, floor) };
        const SolidBrush brush(Paint(fill));
        g.FillPolygon(&brush, pile, 4);
    }
    Pen pen(Paint(edge), line);
    pen.SetLineJoin(LineJoinRound);
    pen.SetStartCap(LineCapRound);
    pen.SetEndCap(LineCapRound);
    g.DrawPolygon(&pen, cup, 4);
    g.DrawLine(&pen, at(1.6f, 3.4f), at(14.4f, 3.4f));
    const PointF handle[] = { at(5.9f, 3.2f), at(6.4f, 1.4f), at(9.6f, 1.4f), at(10.1f, 3.2f) };
    g.DrawLines(&pen, handle, 4);
}

bool LightBar() {
    DWORD light = 0, size = sizeof(light);
    RegGetValueW(HKEY_CURRENT_USER, L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", L"SystemUsesLightTheme", RRF_RT_REG_DWORD, nullptr, &light, &size);
    return light != 0;
}

HICON MakeIcon() {
    const HWND bar = FindWindowW(L"Shell_TrayWnd", nullptr);
    const UINT dpi = bar ? GetDpiForWindow(bar) : 96;
    const int size = GetSystemMetricsForDpi(SM_CXSMICON, dpi ? dpi : 96);
    Gdiplus::Bitmap picture(size, size, PixelFormat32bppARGB);
    {
        Gdiplus::Graphics g(&picture);
        DrawBin(g, 0, 0, static_cast<float>(size), Level(), g_settings.style, LightBar());
    }
    HICON icon = nullptr;
    picture.GetHICON(&icon);
    return icon;
}

NOTIFYICONDATAW IconData() {
    NOTIFYICONDATAW d = { sizeof(d) };
    d.hWnd = g_window;
    d.uID = kIconId;
    return d;
}

void ShowIcon() {
    const HICON old = g_icon;
    g_icon = MakeIcon();
    NOTIFYICONDATAW d = IconData();
    d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
    d.uCallbackMessage = WM_TRAY;
    d.hIcon = g_icon;
    const std::wstring text = std::wstring(T(L"Корзина: ", L"Recycle Bin: ")) + Contents();
    wcsncpy(d.szTip, text.c_str(), ARRAYSIZE(d.szTip) - 1);
    if (!Shell_NotifyIconW(NIM_MODIFY, &d)) {
        // Панели задач ещё нет или она только что перезапустилась.
        if (Shell_NotifyIconW(NIM_ADD, &d)) {
            d.uVersion = NOTIFYICON_VERSION_4;
            Shell_NotifyIconW(NIM_SETVERSION, &d);
        } else {
            SetTimer(g_window, kIconAgain, 2000, nullptr);
        }
    }
    if (old) DestroyIcon(old);
}

void ShowMenu(int x, int y) {
    const HMENU menu = CreatePopupMenu();
    const std::wstring contents = Contents();
    AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, contents.c_str());
    AppendMenuW(menu, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(menu, MF_STRING, kOpen, T(L"Открыть корзину", L"Open Recycle Bin"));
    AppendMenuW(menu, MF_STRING | (g_files > 0 ? 0 : MF_GRAYED), kEmpty, T(L"Очистить корзину", L"Empty Recycle Bin"));
    AppendMenuW(menu, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(menu, MF_STRING, kSettings, T(L"Настройки", L"Settings"));
    AppendMenuW(menu, MF_STRING, kQuit, T(L"Убрать значок", L"Remove icon"));
    SetMenuDefaultItem(menu, g_settings.doubleClick ? kEmpty : kOpen, FALSE);
    SetForegroundWindow(g_window);  // иначе меню не закроется по щелчку мимо него
    TrackPopupMenuEx(menu, TPM_RIGHTBUTTON, x, y, g_window, nullptr);
    PostMessageW(g_window, WM_NULL, 0, 0);
    DestroyMenu(menu);
}

// --- Окно ----------------------------------------------------------------------------------------

int S(int v) { return MulDiv(v, GetDpiForWindow(g_window), 96); }
RECT Box(int x, int y, int w, int h) { return { S(x), S(y), S(x + w), S(y + h) }; }

struct Zone {
    int x, y, w, h;
    int Settings::* field;  // пусто у кнопок
    int value;              // у галочек -1
    const wchar_t* ru;
    const wchar_t* en;
};

const Zone kZones[] = {
    { 24, 238, 97, 66, &Settings::style, kColour, L"Цветной", L"Colour" },
    { 129, 238, 97, 66, &Settings::style, kLight, L"Белый", L"White" },
    { 234, 238, 97, 66, &Settings::style, kDark, L"Чёрный", L"Black" },
    { 339, 238, 97, 66, &Settings::style, kLikeBar, L"Как панель", L"Like taskbar" },
    { 234, 348, 202, 34, &Settings::doubleClick, 0, L"Открывает корзину", L"Opens the bin" },
    { 24, 348, 202, 34, &Settings::doubleClick, 1, L"Очищает корзину", L"Empties the bin" },
    { 24, 426, 97, 34, &Settings::limit, 0, L"1 ГБ", L"1 GB" },
    { 129, 426, 97, 34, &Settings::limit, 1, L"5 ГБ", L"5 GB" },
    { 234, 426, 97, 34, &Settings::limit, 2, L"20 ГБ", L"20 GB" },
    { 339, 426, 97, 34, &Settings::limit, 3, L"Предел", L"Its limit" },
    { 24, 478, 412, 28, &Settings::ask, -1, L"Спрашивать перед очисткой", L"Ask before emptying" },
    { 24, 510, 412, 28, &Settings::sound, -1, L"Звук после очистки", L"Play a sound after emptying" },
    { 24, 160, 202, 34, nullptr, kOpen, L"Открыть корзину", L"Open Recycle Bin" },
    { 234, 160, 202, 34, nullptr, kEmpty, L"Очистить", L"Empty" },
};
constexpr int kZoneCount = ARRAYSIZE(kZones);

RECT Place(int i) { return Box(kZones[i].x, kZones[i].y, kZones[i].w, kZones[i].h); }

int HitTest(POINT p) {
    for (int i = 0; i < kZoneCount; i++) {
        const RECT r = Place(i);
        if (PtInRect(&r, p)) return i;
    }
    return -1;
}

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

void Write(HDC dc, const wchar_t* text, RECT r, int size, int weight, COLORREF color, UINT format = DT_LEFT | DT_SINGLELINE | DT_VCENTER) {
    const HFONT font = CreateFontW(-S(size), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, L"Segoe UI");
    const HGDIOBJ old = SelectObject(dc, font);
    SetTextColor(dc, color);
    DrawTextW(dc, text, -1, &r, format);
    SelectObject(dc, old);
    DeleteObject(font);
}

void Draw(HDC dc) {
    RECT all;
    GetClientRect(g_window, &all);
    const HBRUSH ground = CreateSolidBrush(kGround);
    FillRect(dc, &all, ground);
    DeleteObject(ground);
    SetBkMode(dc, TRANSPARENT);
    constexpr UINT middle = DT_CENTER | DT_SINGLELINE | DT_VCENTER;
    const bool light = LightBar();
    Write(dc, T(L"Мини Корзина", L"Mini Recycle Bin"), Box(24, 16, 412, 34), 22, FW_SEMIBOLD, kTextColor);

    // Полоска как панель задач: пять состояний значка, нынешнее подсвечено.
    const COLORREF bar = light ? Hex(0xE8EBEF) : Hex(0x20262C);
    Round(dc, Box(24, 60, 412, 58), bar, kLine, 10);
    const int level = Level();
    for (int i = 0; i <= kFull; i++) {
        const int x = 42 + i * 48;
        if (i == level) Round(dc, Box(x - 5, 71, 36, 36), light ? Hex(0xFFFFFF) : kRaised, kAccent, 7);
        Gdiplus::Graphics g(dc);
        DrawBin(g, static_cast<float>(S(x + 1)), static_cast<float>(S(77)), static_cast<float>(S(24)), i, g_settings.style, light);
    }
    Write(dc, Contents().c_str(), Box(280, 60, 142, 58), 13, FW_NORMAL, light ? Hex(0x2A2D31) : kTextColor, DT_RIGHT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    Write(dc, T(L"Значок спрятан? Перетащите его из-под стрелки ˄ к часам.", L"No icon? Drag it out from under the ˄ arrow to the clock."), Box(24, 126, 412, 22), 12, FW_NORMAL, kMuted);

    const struct { int y; const wchar_t* text; } titles[] = { { 212, T(L"Вид значка", L"Icon style") }, { 318, T(L"Двойной щелчок", L"Double-click") },
                                                              { 396, T(L"Корзина полная, когда в ней", L"The bin is full at") } };
    for (const auto& t : titles) Write(dc, t.text, Box(24, t.y, 412, 24), 15, FW_SEMIBOLD, kTextColor);

    for (int i = 0; i < kZoneCount; i++) {
        const Zone& z = kZones[i];
        const RECT r = Place(i);
        const wchar_t* text = T(z.ru, z.en);
        const COLORREF idle = i == g_focus ? kTextColor : i == g_hot ? kMuted : kLine;
        if (!z.field) {
            const bool main = z.value == kEmpty, off = main && g_files <= 0;
            const COLORREF fill = main && !off ? kAccent : kRaised;
            Round(dc, r, fill, i == g_focus || i == g_hot ? kTextColor : fill, 7);
            Write(dc, text, r, 14, FW_SEMIBOLD, off ? kMuted : main ? kOnAccent : kTextColor, middle);
        } else if (z.value < 0) {
            const bool on = g_settings.*z.field;
            const RECT box = Box(z.x, z.y + 4, 20, 20);
            Round(dc, box, on ? kAccent : kRaised, on ? kAccent : idle == kLine ? kMuted : idle, 5);
            if (i == g_focus) Round(dc, box, on ? kAccent : kRaised, kTextColor, 5, 2);
            if (on) {
                Gdiplus::Graphics g(dc);
                g.SetSmoothingMode(Gdiplus::SmoothingModeAntiAlias);
                const Gdiplus::Pen pen(Paint(kOnAccent), S(20) / 10.0f);
                const auto at = [&](float x, float y) { return Gdiplus::PointF(box.left + S(20) * x, box.top + S(20) * y); };
                const Gdiplus::PointF tick[] = { at(0.24f, 0.52f), at(0.43f, 0.71f), at(0.77f, 0.31f) };
                g.DrawLines(&pen, tick, 3);
            }
            Write(dc, text, Box(z.x + 30, z.y, z.w - 30, z.h), 14, FW_NORMAL, kTextColor);
        } else {
            const bool on = g_settings.*z.field == z.value;
            Round(dc, r, kRaised, on ? kAccent : idle, 8, on || i == g_focus ? 2 : 1);
            if (z.field == &Settings::style) {
                const bool dark = z.value == kDark || (z.value == kLikeBar && light);
                const RECT chip = { r.left + S(10), r.top + S(8), r.right - S(10), r.top + S(38) };
                Round(dc, chip, dark ? Hex(0xE8EBEF) : Hex(0x20262C), dark ? Hex(0xE8EBEF) : Hex(0x20262C), 5);
                Gdiplus::Graphics g(dc);
                DrawBin(g, static_cast<float>((chip.left + chip.right - S(20)) / 2), static_cast<float>(chip.top + S(5)), static_cast<float>(S(20)), 2, z.value, light);
                Write(dc, text, { r.left, r.top + S(40), r.right, r.bottom - S(4) }, 12, FW_NORMAL, on ? kTextColor : kMuted, middle);
            } else {
                Write(dc, text, r, 14, FW_NORMAL, on ? kTextColor : kMuted, middle);
            }
        }
    }
    if (g_settings.limit == 3)
        Write(dc, (std::wstring(T(L"Windows разрешает ей занять ", L"Windows lets it take up ")) + Size(g_room)).c_str(), Box(24, 552, 412, 24), 12, FW_NORMAL, kMuted);
    else
        Write(dc, T(L"Это влияет только на значок, сам Colert ничего не удаляет.", L"This only changes the icon: Colert never deletes anything by itself."), Box(24, 552, 412, 24), 12, FW_NORMAL, kMuted);
}

void Press(int zone) {
    if (zone < 0) return;
    const Zone& z = kZones[zone];
    if (!z.field) return z.value == kOpen ? OpenBin() : EmptyBin();
    g_settings.*z.field = z.value < 0 ? !(g_settings.*z.field) : z.value;
    Save();
    ShowIcon();
    InvalidateRect(g_window, nullptr, FALSE);
}

void Activate() {
    if (g_settings.doubleClick) EmptyBin();
    else OpenBin();
}

LRESULT CALLBACK Proc(HWND window, UINT message, WPARAM wp, LPARAM lp) {
    if (message == g_barCreated && message) {
        ShowIcon();
        return 0;
    }
    switch (message) {
        case WM_OPEN:
            ShowWindow(window, IsIconic(window) ? SW_RESTORE : SW_SHOW);
            SetForegroundWindow(window);
            return 0;
        case WM_LEAVE: DestroyWindow(window); return 0;
        case WM_CLOSE: ShowWindow(window, SW_HIDE); return 0;
        case WM_DESTROY: {
            if (g_watch) SHChangeNotifyDeregister(g_watch);
            NOTIFYICONDATAW d = IconData();
            Shell_NotifyIconW(NIM_DELETE, &d);
            PostQuitMessage(0);
            return 0;
        }
        case WM_TRAY:
            switch (LOWORD(lp)) {
                case WM_LBUTTONDBLCLK: Activate(); break;
                case NIN_KEYSELECT: Activate(); break;
                case WM_CONTEXTMENU: ShowMenu(GET_X_LPARAM(wp), GET_Y_LPARAM(wp)); break;
            }
            return 0;
        case WM_COMMAND:
            switch (LOWORD(wp)) {
                case kOpen: OpenBin(); break;
                case kEmpty: EmptyBin(); break;
                case kSettings: PostMessageW(window, WM_OPEN, 0, 0); break;
                case kQuit: {
                    NOTIFYICONDATAW d = IconData();
                    Shell_NotifyIconW(NIM_DELETE, &d);
                    ExitProcess(0);  // Colert поймёт, что утилиту закрыл человек
                }
            }
            return 0;
        case WM_CHANGED: SetTimer(window, kSoon, 400, nullptr); return 0;  // при удалении папки таких сообщений сотни
        case WM_COUNTED:
            ShowIcon();
            InvalidateRect(window, nullptr, FALSE);
            return 0;
        case WM_TIMER:
            if (wp == kIconAgain) KillTimer(window, wp), ShowIcon();
            else {
                if (wp == kSoon) KillTimer(window, wp);
                SetEvent(g_count);
            }
            return 0;
        case WM_SETTINGCHANGE:
            if (lp && !wcscmp(reinterpret_cast<const wchar_t*>(lp), L"ImmersiveColorSet")) ShowIcon(), InvalidateRect(window, nullptr, FALSE);
            return 0;
        case WM_DISPLAYCHANGE: ShowIcon(); return 0;
        case WM_ERASEBKGND: return 1;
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
            if (hot != std::exchange(g_hot, hot)) InvalidateRect(window, nullptr, FALSE);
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
            const int step = wp == VK_TAB ? (GetKeyState(VK_SHIFT) < 0 ? -1 : 1) : wp == VK_RIGHT ? 1 : wp == VK_LEFT ? -1 : 0;
            if (step) g_focus = g_focus < 0 ? 0 : (g_focus + step + kZoneCount) % kZoneCount;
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
    CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
    ULONG_PTR gdiplus;
    Gdiplus::GdiplusStartupInput input;
    Gdiplus::GdiplusStartup(&gdiplus, &input, nullptr);
    g_barCreated = RegisterWindowMessageW(L"TaskbarCreated");
    WNDCLASSW type = {};
    type.lpfnWndProc = Proc;
    type.hInstance = GetModuleHandleW(nullptr);
    type.hIcon = LoadIconW(type.hInstance, MAKEINTRESOURCEW(1));
    type.lpszClassName = L"ColertMiniBin";
    RegisterClassW(&type);
    constexpr DWORD style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    g_window = CreateWindowExW(0, type.lpszClassName, T(L"Мини Корзина", L"Mini Recycle Bin"), style, CW_USEDEFAULT, CW_USEDEFAULT, 100, 100, nullptr, nullptr, type.hInstance, nullptr);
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
        ShowIcon();
        // Windows сообщает о новых файлах в корзине сама, а редкая проверка нужна на случай пропуска.
        PIDLIST_ABSOLUTE bin = nullptr;
        if (SUCCEEDED(SHGetSpecialFolderLocation(nullptr, CSIDL_BITBUCKET, &bin))) {
            const SHChangeNotifyEntry entry = { bin, TRUE };
            g_watch = SHChangeNotifyRegister(g_window, SHCNRF_ShellLevel | SHCNRF_InterruptLevel, SHCNE_DISKEVENTS | SHCNE_UPDATEIMAGE, WM_CHANGED, 1, &entry);
            CoTaskMemFree(bin);
        }
        SetTimer(g_window, kNowAndThen, 30000, nullptr);
    }
    SetEvent(ready);
    MSG message;
    while (g_window && GetMessageW(&message, nullptr, 0, 0) > 0) DispatchMessageW(&message);
    if (g_icon) DestroyIcon(g_icon);
    Gdiplus::GdiplusShutdown(gdiplus);
    CoUninitialize();
    return 0;
}

}  // namespace

BOOL ColertStart() {
    g_file = std::wstring(ColertDataDir()) + L"\\settings.ini";
    Load();
    g_stop = CreateEventW(nullptr, TRUE, FALSE, nullptr);
    g_count = CreateEventW(nullptr, FALSE, TRUE, nullptr);
    const HANDLE ready = CreateEventW(nullptr, TRUE, FALSE, nullptr);
    g_thread = CreateThread(nullptr, 0, Work, ready, 0, nullptr);
    if (g_thread) WaitForSingleObject(ready, INFINITE);
    CloseHandle(ready);
    if (!g_window) return FALSE;
    g_counter = CreateThread(nullptr, 0, Count, nullptr, 0, nullptr);
    return TRUE;
}

// Окно настроек, чтобы показать его прямо в Colert.
extern "C" __declspec(dllexport) HWND ColertWindow() { return g_window; }

// Открывает настройки отдельным окном: так делает ярлык на рабочем столе.
extern "C" __declspec(dllexport) void ColertOpen() { PostMessageW(g_window, WM_OPEN, 0, 0); }

void ColertStop() {
    SetEvent(g_stop);
    PostMessageW(g_window, WM_LEAVE, 0, 0);
    WaitForSingleObject(g_thread, 5000);
    WaitForSingleObject(g_counter, 3000);
}

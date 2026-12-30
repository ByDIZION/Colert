/*colert
id = "filee"
name = "Filee"
version = "1.0.0"
kind = "utility"
summary = "Меняет формат файлов перетаскиванием: картинки, документы, видео, архивы и другие"
author = "KnifeLemon"
license = "MIT"
homepage = "https://github.com/KnifeLemon/Filee"
tags = ["конвертер", "формат", "файлы", "картинки", "pdf", "видео", "документы", "converter", "convert", "files", "images"]
libs = ["winhttp", "bcrypt", "dwmapi"]
photos = ["https://raw.githubusercontent.com/KnifeLemon/Filee/main/docs/media/page-home-en.png", "https://raw.githubusercontent.com/KnifeLemon/Filee/main/docs/media/page-presets-en.png", "https://raw.githubusercontent.com/KnifeLemon/Filee/main/docs/media/page-toolbar-dark.png"]
description = """
Зажмите Ctrl, перетащите файлы и отпустите их на нужный формат в круглом меню у курсора. Готовый файл появится рядом с исходным. Всё делается на вашем компьютере, без отправки в интернет.

Это программа [Filee](https://github.com/KnifeLemon/Filee), её автор Myeonggu Kim (KnifeLemon). Colert ничего в ней не меняет: при первом запуске скачивает официальную переносную версию 2.8.0, проверяет, что файл не подменили, запускает и закрывает.

• Скачивается 172 МБ, на диске нужно около 500 МБ.
• Окно с настройками открывается кнопкой «Показать окно» в Colert.
• Обновляется Filee сама, из своего меню. Русский язык есть.
• При удалении стирается вместе с настройками. Файлы, которые вы сделали, останутся.
"""
changes = """
1.0.0 (30.12.2026)
- Первая версия.
"""
*/
/*colert-en
summary = "Converts files by dragging: images, documents, video, archives and more"
description = """
Hold Ctrl, drag files and drop them on a format in the round menu at your cursor. The result appears next to the original. Everything happens on your computer, nothing is uploaded.

This is [Filee](https://github.com/KnifeLemon/Filee) by Myeonggu Kim (KnifeLemon). Colert changes nothing in it: on first start it downloads the official portable version 2.8.0, checks that the file was not tampered with, runs it and closes it.

• The download is 172 MB and needs about 500 MB on disk.
• The settings window opens with the “Show window” button in Colert.
• Filee updates itself from its own menu.
• Removing it also erases its settings. The files you have made stay.
"""
changes = """
1.0.0 (30.12.2026)
- First version.
"""
*/

// Скачивает официальный выпуск чужой программы, сверяет его с известным хешем, запускает и закрывает вместе
// с утилитой. Сама программа остаётся такой, какой её сделал автор. Общий код: shared/launcher.cpp,
// main.cpp собирает tools/bundle.py.

#include <bcrypt.h>
#include <dwmapi.h>
#include <tlhelp32.h>
#include <winhttp.h>
#include <atomic>
#include <map>
#include <mutex>
#include <string>
#include <vector>

namespace {

struct Package {
    const wchar_t* path;  // после https://github.com
    const char* sha256;
    unsigned megabytes;
};

constexpr wchar_t kName[] = L"Filee", kExe[] = L"Filee.exe", kVersion[] = L"2.8.0";
const Package kPackages[] = {
    { L"/KnifeLemon/Filee/releases/download/v2.8.0/Filee-2.8.0-win-Portable.zip", "e065718e82a939eb547234567bcb9ded4016a3e9204d7c801c553403f8d625f4", 172 },
    { L"/KnifeLemon/Filee/releases/download/v2.8.0/Filee-2.8.0-win-arm64-Portable.zip", "27a14ab0b398068ac3ef118398e4d9e2560f3cd01f3937c1b9507f7b3dcb5782", 155 },
};
constexpr const wchar_t* kDataVariable = nullptr;  // переносная версия хранит всё рядом с собой
constexpr const wchar_t* kQuit = L"--quit";
constexpr bool kUpdatesItself = true;
constexpr int kRestartSeconds = 25;

constexpr COLORREF Hex(unsigned v) { return RGB((v >> 16) & 255, (v >> 8) & 255, v & 255); }
constexpr COLORREF kGround = Hex(0x15181C), kRaised = Hex(0x2A3037), kText = Hex(0xEDEEEA), kMuted = Hex(0x9DA5AC), kAccent = Hex(0xF4A63C),
                   kOnAccent = Hex(0x1D1405), kBad = Hex(0xF08377);
constexpr UINT WM_OPEN = WM_APP + 1, WM_LEAVE = WM_APP + 2, WM_STATE = WM_APP + 3, WM_HIDE = WM_APP + 4;

HANDLE g_stop, g_retry, g_ui, g_worker, g_job;
HWND g_window;
std::atomic<bool> g_running = false;
std::mutex g_lock;
std::wstring g_status;
bool g_failed = false;
int g_percent = -1;

bool English() {
    static const bool english = [] {
        wchar_t lang[8] = {};
        return GetEnvironmentVariableW(L"COLERT_LANG", lang, 8) && wcscmp(lang, L"en") == 0;
    }();
    return english;
}
const wchar_t* T(const wchar_t* ru, const wchar_t* en) { return English() ? en : ru; }

std::wstring Folder() { return ColertDataDir() + L"\\app"; }
std::wstring Exe() { return Folder() + L"\\" + kExe; }
bool Exists(const std::wstring& path) { return GetFileAttributesW(path.c_str()) != INVALID_FILE_ATTRIBUTES; }
bool Stopping() { return WaitForSingleObject(g_stop, 0) == WAIT_OBJECT_0; }

void Say(const std::wstring& text, int percent = -1, bool failed = false) {
    {
        std::lock_guard lock(g_lock);
        if (g_status != text) ColertLog(L"%ls", text.c_str());
        g_status = text;
        g_percent = percent;
        g_failed = failed;
    }
    PostMessageW(g_window, WM_STATE, 0, 0);
}

// --- Файлы ---------------------------------------------------------------------------------------

struct Internet {
    HINTERNET h = nullptr;
    ~Internet() {
        if (h) WinHttpCloseHandle(h);
    }
};

const Package& Choose() {
    USHORT process = 0, machine = 0;
    IsWow64Process2(GetCurrentProcess(), &process, &machine);
    return kPackages[machine == IMAGE_FILE_MACHINE_ARM64 && ARRAYSIZE(kPackages) > 1 ? 1 : 0];
}

/// Качает сразу на диск и по дороге считает хеш. Возвращает пустую строку, если связь оборвалась.
std::string Download(const Package& package, const std::wstring& to) {
    Internet session{ WinHttpOpen(L"Colert", WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, nullptr, nullptr, 0) };
    if (!session.h) return {};
    WinHttpSetTimeouts(session.h, 15000, 15000, 30000, 30000);
    Internet server{ WinHttpConnect(session.h, L"github.com", INTERNET_DEFAULT_HTTPS_PORT, 0) };
    if (!server.h) return {};
    Internet request{ WinHttpOpenRequest(server.h, L"GET", package.path, nullptr, nullptr, nullptr, WINHTTP_FLAG_SECURE) };
    if (!request.h || !WinHttpSendRequest(request.h, nullptr, 0, nullptr, 0, 0, 0) || !WinHttpReceiveResponse(request.h, nullptr)) return {};
    DWORD status = 0, size = sizeof(status);
    WinHttpQueryHeaders(request.h, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, nullptr, &status, &size, nullptr);
    if (status != 200) return {};
    const HANDLE file = CreateFileW(to.c_str(), GENERIC_WRITE, 0, nullptr, CREATE_ALWAYS, 0, nullptr);
    BCRYPT_HASH_HANDLE hash = nullptr;
    bool ok = file != INVALID_HANDLE_VALUE && BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &hash, nullptr, 0, nullptr, 0, 0) == 0;
    std::vector<char> buffer(256 << 10);
    unsigned long long done = 0;
    const unsigned long long most = (package.megabytes + 2ull) << 20;
    while (ok) {
        DWORD got = 0, written = 0;
        ok = WinHttpReadData(request.h, buffer.data(), static_cast<DWORD>(buffer.size()), &got);
        if (!ok || !got) break;
        done += got;
        ok = done <= most && !Stopping() && WriteFile(file, buffer.data(), got, &written, nullptr) && written == got &&
             BCryptHashData(hash, reinterpret_cast<PUCHAR>(buffer.data()), got, 0) == 0;
        wchar_t text[120];
        swprintf(text, 120, T(L"Скачиваю %ls: %u из %u МБ", L"Downloading %ls: %u of %u MB"), kName, static_cast<unsigned>(done >> 20), package.megabytes);
        Say(text, static_cast<int>(std::min<unsigned long long>(100, done * 100 / (package.megabytes * 1048576ull))));
    }
    unsigned char raw[32] = {};
    ok = ok && BCryptFinishHash(hash, raw, sizeof(raw), 0) == 0;
    if (hash) BCryptDestroyHash(hash);
    if (file != INVALID_HANDLE_VALUE) CloseHandle(file);
    if (!ok) return {};
    std::string text;
    for (const unsigned char b : raw) {
        text += "0123456789abcdef"[b >> 4];
        text += "0123456789abcdef"[b & 15];
    }
    return text;
}

/// Запускает программу и возвращает её процесс. `job` закроет её, если утилита упадёт, но отпустит её помощников.
PROCESS_INFORMATION Launch(const std::wstring& exe, const wchar_t* args, const std::wstring& folder, bool job, DWORD flags = 0) {
    std::wstring line = L"\"" + exe + L"\" " + args;
    STARTUPINFOW si = { sizeof(si) };
    PROCESS_INFORMATION pi = {};
    if (!CreateProcessW(exe.c_str(), line.data(), nullptr, nullptr, FALSE, CREATE_SUSPENDED | flags, nullptr, folder.c_str(), &si, &pi)) {
        ColertLog(L"Не запускается %ls, ошибка %lu", exe.c_str(), GetLastError());
        return {};
    }
    if (job) AssignProcessToJobObject(g_job, pi.hProcess);
    ResumeThread(pi.hThread);
    CloseHandle(pi.hThread);
    return pi;
}

int RunAndWait(const std::wstring& exe, const wchar_t* args, const std::wstring& folder, DWORD timeout) {
    const HANDLE process = Launch(exe, args, folder, true, CREATE_NO_WINDOW).hProcess;
    if (!process) return -1;
    DWORD code = 1;
    if (WaitForSingleObject(process, timeout) == WAIT_OBJECT_0) GetExitCodeProcess(process, &code);
    else TerminateProcess(process, 1);
    CloseHandle(process);
    return static_cast<int>(code);
}

void Erase(const std::wstring& folder) {
    WIN32_FIND_DATAW found;
    const HANDLE search = FindFirstFileW((folder + L"\\*").c_str(), &found);
    if (search == INVALID_HANDLE_VALUE) return;
    do {
        if (!wcscmp(found.cFileName, L".") || !wcscmp(found.cFileName, L"..")) continue;
        const std::wstring path = folder + L"\\" + found.cFileName;
        if (found.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY && !(found.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT)) Erase(path);
        else DeleteFileW(path.c_str());
    } while (FindNextFileW(search, &found));
    FindClose(search);
    RemoveDirectoryW(folder.c_str());
}

/// true, если программа на месте. `fresh` говорит, что её только что скачали.
bool Prepare(bool& fresh) {
    const std::wstring data = ColertDataDir(), settings = data + L"\\launcher.ini";
    wchar_t version[40] = {};
    GetPrivateProfileStringW(L"app", L"version", L"", version, 40, settings.c_str());
    // Программы, которые обновляются сами, второй раз не скачиваем.
    if (Exists(Exe()) && (kUpdatesItself || !wcscmp(version, kVersion))) return true;
    const std::wstring archive = data + L"\\download.zip", unpacked = data + L"\\app.new";
    const Package& package = Choose();
    Say(std::wstring(T(L"Скачиваю ", L"Downloading ")) + kName, 0);
    const std::string hash = Download(package, archive);
    if (hash != package.sha256) {
        DeleteFileW(archive.c_str());
        if (!Stopping())
            Say(hash.empty() ? T(L"Не удалось скачать. Проверьте интернет и свободное место на диске", L"Could not download. Check the internet and free disk space")
                             : T(L"Файл пришёл не таким, каким его выложил автор, поэтому он удалён", L"The file differs from what the author published, so it was deleted"),
                -1, true);
        return false;
    }
    Say(T(L"Распаковываю", L"Unpacking"), 100);
    Erase(unpacked);
    CreateDirectoryW(unpacked.c_str(), nullptr);
    wchar_t system[MAX_PATH];
    GetSystemDirectoryW(system, MAX_PATH);
    // tar есть в Windows 10 и 11 и умеет ZIP. Имена без папок, чтобы не споткнуться о русские буквы в пути.
    const int code = RunAndWait(std::wstring(system) + L"\\tar.exe", L"-xf download.zip -C app.new", data, 180000);
    DeleteFileW(archive.c_str());
    if (code == 0 && Exists(unpacked + L"\\" + kExe)) {
        Erase(Folder());
        // Антивирус может ещё проверять новые файлы.
        for (int i = 0; i < 20 && !Exists(Exe()); i++) {
            if (!MoveFileW(unpacked.c_str(), Folder().c_str())) Sleep(500);
        }
    }
    if (!Exists(Exe())) {
        ColertLog(L"tar: %d, ошибка %lu", code, GetLastError());
        Say(T(L"Не удалось распаковать. Возможно, мешает антивирус", L"Could not unpack. An antivirus may be blocking it"), -1, true);
        return false;
    }
    WritePrivateProfileStringW(L"app", L"version", kVersion, settings.c_str());
    fresh = true;
    return true;
}

// --- Программа -----------------------------------------------------------------------------------

/// Работающая копия именно из нашей папки. Нужна, когда программа перезапустила себя после обновления.
HANDLE FindRunning(DWORD except = 0) {
    const std::wstring ours = Exe();
    const HANDLE list = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    PROCESSENTRY32W entry = { sizeof(entry) };
    HANDLE found = nullptr;
    for (BOOL more = Process32FirstW(list, &entry); more && !found; more = Process32NextW(list, &entry)) {
        if (_wcsicmp(entry.szExeFile, kExe) || entry.th32ProcessID == except) continue;
        const HANDLE process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | SYNCHRONIZE | PROCESS_TERMINATE, FALSE, entry.th32ProcessID);
        if (!process) continue;
        wchar_t path[1024];
        DWORD size = 1024;
        if (QueryFullProcessImageNameW(process, 0, path, &size) && !_wcsicmp(path, ours.c_str())) found = process;
        else CloseHandle(process);
    }
    CloseHandle(list);
    return found;
}

void Close(HANDLE process, DWORD thread) {
    if (kQuit) RunAndWait(Exe(), kQuit, Folder(), 8000);
    else if (thread) PostThreadMessageW(thread, WM_QUIT, 0, 0);
    if (WaitForSingleObject(process, 3000) != WAIT_OBJECT_0) TerminateProcess(process, 0);
    // Помощник программы возвращает стрелку мыши и держит файл ещё мгновение.
    for (int i = 0; i < 12; i++) {
        const HANDLE left = FindRunning();
        if (!left) break;
        WaitForSingleObject(left, 250);
        CloseHandle(left);
    }
}

/// Возвращает false, если программа закрылась, не успев поработать.
bool Work(bool fresh) {
    const ULONGLONG started = GetTickCount64();
    PROCESS_INFORMATION pi = Launch(Exe(), fresh ? L"" : L"--background", Folder(), true);
    if (!pi.hProcess) return false;
    HANDLE process = pi.hProcess;
    DWORD thread = pi.dwThreadId;
    g_running = true;
    Say(T(L"Работает", L"Running"));
    PostMessageW(g_window, WM_HIDE, 0, 0);
    for (;;) {
        const HANDLE wait[] = { g_stop, process };
        if (WaitForMultipleObjects(2, wait, FALSE, INFINITE) == WAIT_OBJECT_0) {
            Close(process, thread);
            break;
        }
        CloseHandle(process);
        process = nullptr;
        thread = 0;
        for (int i = 0; i < kRestartSeconds && !process; i++) {
            if (WaitForSingleObject(g_stop, 1000) == WAIT_OBJECT_0) return true;
            process = FindRunning();
        }
        if (!process) {
            g_running = false;
            return GetTickCount64() - started > (kRestartSeconds + 4) * 1000ull;
        }
    }
    CloseHandle(process);
    g_running = false;
    return true;
}

DWORD WINAPI Worker(void*) {
    while (!Stopping()) {
        bool fresh = false;
        if (Prepare(fresh)) {
            if (Work(fresh)) {
                if (!Stopping()) ExitProcess(0);  // человек сам закрыл программу
                return 0;
            }
            if (Stopping()) return 0;
            Say(std::wstring(kName) + T(L" не запускается. Возможно, другая копия уже работает: закройте её и повторите",
                                        L" does not start. Another copy may be running: close it and try again"), -1, true);
        }
        if (Stopping()) return 0;
        PostMessageW(g_window, WM_OPEN, 0, 0);
        const HANDLE wait[] = { g_stop, g_retry };
        WaitForMultipleObjects(2, wait, FALSE, INFINITE);
    }
    return 0;
}

// --- Окно загрузки -------------------------------------------------------------------------------

int S(int v) { return MulDiv(v, GetDpiForWindow(g_window), 96); }
RECT Box(int x, int y, int w, int h) { return { S(x), S(y), S(x + w), S(y + h) }; }
RECT Button() { return Box(24, 128, 130, 34); }

void Fill(HDC dc, const RECT& r, COLORREF color) {
    const HBRUSH brush = CreateSolidBrush(color);
    FillRect(dc, &r, brush);
    DeleteObject(brush);
}

void Write(HDC dc, const wchar_t* text, RECT r, int size, int weight, COLORREF color, UINT format) {
    const HFONT font = CreateFontW(-S(size), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, 0, 0, CLEARTYPE_QUALITY, 0, L"Segoe UI");
    const HGDIOBJ old = SelectObject(dc, font);
    SetTextColor(dc, color);
    DrawTextW(dc, text, -1, &r, format);
    SelectObject(dc, old);
    DeleteObject(font);
}

void Draw(HDC dc) {
    std::wstring status;
    int percent;
    bool failed;
    {
        std::lock_guard lock(g_lock);
        status = g_status;
        percent = g_percent;
        failed = g_failed;
    }
    RECT all;
    GetClientRect(g_window, &all);
    Fill(dc, all, kGround);
    SetBkMode(dc, TRANSPARENT);
    Write(dc, kName, Box(24, 18, 392, 34), 21, FW_SEMIBOLD, kText, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
    Write(dc, status.c_str(), Box(24, 58, 392, 60), 14, FW_NORMAL, failed ? kBad : kMuted, DT_LEFT | DT_WORDBREAK);
    if (failed) {
        const RECT r = Button();
        Fill(dc, r, kAccent);
        Write(dc, T(L"Повторить", L"Try again"), r, 14, FW_SEMIBOLD, kOnAccent, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    } else if (percent >= 0) {
        Fill(dc, Box(24, 136, 392, 6), kRaised);
        RECT r = Box(24, 136, 392, 6);
        r.right = r.left + (r.right - r.left) * percent / 100;
        Fill(dc, r, kAccent);
    }
}

void Retry() {
    {
        std::lock_guard lock(g_lock);
        if (!g_failed) return;
        g_failed = false;
    }
    SetEvent(g_retry);
    InvalidateRect(g_window, nullptr, FALSE);
}

LRESULT CALLBACK Proc(HWND window, UINT message, WPARAM wp, LPARAM lp) {
    switch (message) {
        case WM_OPEN:
            if (g_running) {
                // Второй запуск просит первую копию показать своё окно.
                AllowSetForegroundWindow(ASFW_ANY);
                if (const HANDLE process = Launch(Exe(), L"", Folder(), false).hProcess) CloseHandle(process);
                return 0;
            }
            ShowWindow(window, IsIconic(window) ? SW_RESTORE : SW_SHOW);
            SetForegroundWindow(window);
            return 0;
        case WM_HIDE:
        case WM_CLOSE:
            ShowWindow(window, SW_HIDE);
            return 0;
        case WM_LEAVE:
            DestroyWindow(window);
            return 0;
        case WM_DESTROY:
            PostQuitMessage(0);
            return 0;
        case WM_STATE:
            InvalidateRect(window, nullptr, FALSE);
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
        case WM_LBUTTONUP: {
            const RECT r = Button();
            if (PtInRect(&r, { static_cast<short>(LOWORD(lp)), static_cast<short>(HIWORD(lp)) })) Retry();
            return 0;
        }
        case WM_KEYDOWN:
            if (wp == VK_RETURN || wp == VK_SPACE) Retry();
            if (wp == VK_ESCAPE) ShowWindow(window, SW_HIDE);
            return 0;
    }
    return DefWindowProcW(window, message, wp, lp);
}

DWORD WINAPI Ui(void* ready) {
    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    WNDCLASSW type = {};
    type.lpfnWndProc = Proc;
    type.hInstance = GetModuleHandleW(nullptr);
    type.hIcon = LoadIconW(type.hInstance, MAKEINTRESOURCEW(1));
    type.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    type.lpszClassName = L"ColertLauncher";
    RegisterClassW(&type);
    constexpr DWORD style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    g_window = CreateWindowExW(0, type.lpszClassName, kName, style, CW_USEDEFAULT, CW_USEDEFAULT, 100, 100, nullptr, nullptr, type.hInstance, nullptr);
    if (g_window) {
        const BOOL dark = TRUE;
        DwmSetWindowAttribute(g_window, 20, &dark, sizeof(dark));
        RECT r = { 0, 0, S(440), S(182) };
        AdjustWindowRectExForDpi(&r, style, FALSE, 0, GetDpiForWindow(g_window));
        const int w = r.right - r.left, h = r.bottom - r.top;
        SetWindowPos(g_window, nullptr, (GetSystemMetrics(SM_CXSCREEN) - w) / 2, (GetSystemMetrics(SM_CYSCREEN) - h) / 2, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
    SetEvent(ready);
    MSG message;
    while (g_window && GetMessageW(&message, nullptr, 0, 0) > 0) {
        TranslateMessage(&message);
        DispatchMessageW(&message);
    }
    return 0;
}

}  // namespace

BOOL ColertStart() {
    if (kDataVariable) SetEnvironmentVariableW(kDataVariable, (ColertDataDir() + L"\\settings").c_str());
    g_stop = CreateEventW(nullptr, TRUE, FALSE, nullptr);
    g_retry = CreateEventW(nullptr, FALSE, FALSE, nullptr);
    g_job = CreateJobObjectW(nullptr, nullptr);
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION limits = {};
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK;
    SetInformationJobObject(g_job, JobObjectExtendedLimitInformation, &limits, sizeof(limits));
    const HANDLE ready = CreateEventW(nullptr, TRUE, FALSE, nullptr);
    g_ui = CreateThread(nullptr, 0, Ui, ready, 0, nullptr);
    if (g_ui) WaitForSingleObject(ready, INFINITE);
    CloseHandle(ready);
    if (!g_window) return FALSE;
    if (!Exists(Exe())) PostMessageW(g_window, WM_OPEN, 0, 0);
    g_worker = CreateThread(nullptr, 0, Worker, nullptr, 0, nullptr);
    return g_worker != nullptr;
}

void ColertStop() {
    SetEvent(g_stop);
    WaitForSingleObject(g_worker, 11500);
    PostMessageW(g_window, WM_LEAVE, 0, 0);
    WaitForSingleObject(g_ui, 2000);
}

// Кнопка «Показать окно» в Colert.
extern "C" __declspec(dllexport) void ColertOpen() {
    PostMessageW(g_window, WM_OPEN, 0, 0);
}

/*colert
id = "MOD_ID"
name = "Мой плагин"
version = "0.1.0"
kind = "plugin"
summary = "Пишет в консоль, сколько он уже работает"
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

HANDLE g_stop;
HANDLE g_thread;

DWORD WINAPI Work(void*) {
    int seconds = 0;
    // Ждём секунду, пока Colert не попросит остановиться.
    while (WaitForSingleObject(g_stop, 1000) == WAIT_TIMEOUT) {
        ColertLog(L"Работаю %d с", ++seconds);
    }
    return 0;
}

BOOL ColertStart() {
    ColertLog(L"Плагин запущен");
    g_stop = CreateEventW(nullptr, TRUE, FALSE, nullptr);
    g_thread = CreateThread(nullptr, 0, Work, nullptr, 0, nullptr);
    return g_thread != nullptr;
}

void ColertStop() {
    SetEvent(g_stop);
    WaitForSingleObject(g_thread, 5000);
    ColertLog(L"Плагин остановлен");
}

# Утилиты для Colert

Отдельные инструменты со своим окном или значком у часов.
Ставятся в приложении [Colert](https://github.com/ByDIZION/Colert), раздел «Утилиты»: выберите и нажмите «Установить».

[Скачать Colert](https://github.com/ByDIZION/Colert/releases/latest) · [Discord](https://discord.gg/6fXSvrYB5m)

| Название | Что делает | Подробнее |
|---|---|---|
| Трансляция экрана на PC (Android) | Экран телефона на компьютере, управление мышью и клавиатурой | [utilities/android-screen](utilities/android-screen) |
| Автораскладка | Исправляет слова, набранные не в той раскладке | [utilities/layout-switcher](utilities/layout-switcher) |
| Мини Корзина | Значок корзины у часов: двойной щелчок очищает | [utilities/mini-bin](utilities/mini-bin) |
| Cat Cursor | Зверёк вместо стрелки мыши, автор brocketdesign | [utilities/cat-cursor](utilities/cat-cursor) |
| Filee | Меняет формат файлов перетаскиванием, автор KnifeLemon | [utilities/filee](utilities/filee) |

## Лицензии

Лицензия каждого файла указана в его паспорте.
«Трансляция экрана на PC (Android)» скачивает официальную сборку [scrcpy](https://github.com/Genymobile/scrcpy) 5.2 и сверяет
её контрольную сумму. Автор scrcpy Romain Vimont, лицензия Apache 2.0.

Cat Cursor и Filee не изменены и здесь не лежат: утилита скачивает официальный выпуск со страницы автора и сверяет его
контрольную сумму. [Filee](https://github.com/KnifeLemon/Filee): автор Myeonggu Kim (KnifeLemon), лицензия MIT, значок
взят оттуда же. [Cat Cursor](https://github.com/brocketdesign/cat-cursor): автор brocketdesign, лицензию он не указал,
права на программу, значок и снимки принадлежат ему. Русский перевод к ней сделан для Colert
(`shared/cat-cursor.ru.json`) и кладётся в папку языков самой программы.

«Мини Корзина» написана с нуля, идея взята у MiniBin (Mike Edward Moras).

«Автораскладка» написана с нуля. Статистика языков посчитана по спискам частот
[wordfreq](https://github.com/rspeer/wordfreq) (Robyn Speer, CC BY-SA 4.0), её собирает `tools/words.py`.

Устройство репозитория: [STRUCTURE.md](STRUCTURE.md).

# Плагины Colert

Отсюда приложение [Colert](https://github.com/ByDIZION/Colert) берёт раздел «Плагины».
Всё, что появляется здесь, видят все пользователи. Менять репозиторий может только его владелец.

| Название | Что делает | Код |
|---|---|---|
| Battery Live | Заряд беспроводных мышей, клавиатур, наушников и геймпадов на панели задач | [plugins/battery-live](plugins/battery-live) |
| Windows 11 Стили Панели Задач | Стеклянная, цветная или парящая островом панель задач | [plugins/taskbar-styler](plugins/taskbar-styler) |
| Windows 11 Стили Меню | Стили меню «Пуск» и окна поиска | [plugins/start-menu-styler](plugins/start-menu-styler) |
| Windows 11 Стили Центра Уведомлений | Стили уведомлений, календаря и быстрых настроек | [plugins/notification-center-styler](plugins/notification-center-styler) |
| Цвет Выделения Мышью | Свой цвет выделения вместо синего: текст, рамка на рабочем столе, списки | [plugins/selection-colors](plugins/selection-colors) |
| Windows 11 Стили Проводника | Стили окон папок: вкладки, строка адреса, меню, Блокнот | [plugins/file-explorer-styler](plugins/file-explorer-styler) |

## Как устроен репозиторий

```
plugins/
  my-plugin/     папка называется так же, как id
    main.cpp     весь код и паспорт: id, version, автор, лицензия
    ru.toml      название, описание и история изменений на русском
    eng.toml     то же на английском
    icon.png     значок: квадратный PNG до 1 МБ
    photos/      снимки 1.png, 2.png…: PNG или JPG до 8 МБ
shared/          общий код плагинов со стилями, после правки запустите tools/bundle.py
tools/           скрипты для владельца
index.json       список для приложения, GitHub собирает его сам
```

В `ru.toml` и `eng.toml` одинаковые поля: `name` название, `summary` строка под ним, `description` описание, `changes`
история изменений. Правьте их прямо на GitHub: приложение берёт тексты оттуда.

## Добавить или обновить

1. Положите файлы, как показано выше.
2. При обновлении поднимите `version` в `main.cpp` и допишите в начало `changes` в обоих файлах, что изменилось: это видно
   в Colert по кнопке «Изменения».
3. Сохраните в ветку `main`. У пользователей всё появится через 5–10 минут.

Если нужно исправить только текст, версию поднимать не надо. Без `eng.toml` тоже можно: тогда все увидят русский текст.

Если в файлах ошибка, список останется прежним, а причина будет во вкладке Actions.
Как писать код: [docs/CREATE.md](https://github.com/ByDIZION/Colert/blob/main/docs/CREATE.md).

## Доступ

Репозиторий должен быть открытым (Public), иначе приложения не смогут скачать код. Читать его могут все, изменять только
владелец. Прежде чем принять чужое предложение, прочитайте код: у пользователей он запустится с их правами.

## Лицензии

Лицензия каждого файла указана в его паспорте.
Идея плагинов со стилями и названия элементов Windows взяты у модов m417z для Windhawk, код написан заново.
Battery Live основан на [Wireless Device Battery Monitor](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor)
автора krisgfx9, GPL-3.0-or-later. Обновить его из версии для Windhawk:
`python tools/port_battery_live.py battery-live.wh.cpp 1.0.4 "Что нового" "What is new"`

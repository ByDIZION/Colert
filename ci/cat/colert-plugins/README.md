# Плагины для Colert

Дополняют Windows: стиль панели задач и меню, заряд устройств, цвет выделения.
Ставятся в приложении [Colert](https://github.com/ByDIZION/Colert), раздел «Плагины»: выберите и нажмите «Установить».

[Скачать Colert](https://github.com/ByDIZION/Colert/releases/latest) · [Discord](https://discord.gg/6fXSvrYB5m)

| Название | Что делает | Подробнее |
|---|---|---|
| Battery Live | Заряд беспроводных мышей, клавиатур, наушников и геймпадов на панели задач | [plugins/battery-live](plugins/battery-live) |
| Windows 11 Стили Панели Задач | Стеклянная, цветная или парящая островом панель задач | [plugins/taskbar-styler](plugins/taskbar-styler) |
| Windows 11 Стили Меню | Стили меню «Пуск» и окна поиска | [plugins/start-menu-styler](plugins/start-menu-styler) |
| Windows 11 Стили Центра Уведомлений | Стили уведомлений, календаря и быстрых настроек | [plugins/notification-center-styler](plugins/notification-center-styler) |
| Цвет Выделения Мышью | Свой цвет выделения вместо синего: текст, рамка на рабочем столе, списки | [plugins/selection-colors](plugins/selection-colors) |
| Windows 11 Стили Проводника | Стили окон папок: вкладки, строка адреса, меню, Блокнот | [plugins/file-explorer-styler](plugins/file-explorer-styler) |

## Лицензии

Лицензия каждого файла указана в его паспорте.
Идея плагинов со стилями и названия элементов Windows взяты у модов m417z для Windhawk, код написан заново.
Battery Live основан на [Wireless Device Battery Monitor](https://github.com/krisgfx9/Wireless-Device-Battery-Monitor)
автора krisgfx9, GPL-3.0-or-later. Обновить его из версии для Windhawk:
`python tools/port_battery_live.py battery-live.wh.cpp 1.0.4 "Что нового" "What is new"`

Устройство репозитория: [STRUCTURE.md](STRUCTURE.md).

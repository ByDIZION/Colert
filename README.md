<p align="center">
  <img src="src/assets/colert.png" width="112" alt="Colert">
</p>

<h1 align="center">Colert</h1>

<p align="center">
  <b>Плагины и утилиты для Windows в одном приложении</b><br>
  Бесплатно и с открытым кодом
</p>

<p align="center"><b>Русский</b> · <a href="README.en.md">English</a></p>

<p align="center">
  <a href="https://github.com/ByDIZION/Colert/releases/latest"><img src="https://img.shields.io/badge/Скачать-Colert-F4A63C?style=for-the-badge&logo=github&logoColor=white" alt="Скачать"></a>
  <a href="https://discord.gg/6fXSvrYB5m"><img src="https://img.shields.io/badge/Discord-присоединиться-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Discord"></a>
</p>

<p align="center">
  <img src="https://img.shields.io/github/v/release/ByDIZION/Colert?label=версия&color=2A3037" alt="Версия">
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-2A3037" alt="Windows 10, 11">
  <img src="https://img.shields.io/badge/лицензия-GPL--3.0-2A3037" alt="GPL-3.0">
</p>

![Главное окно Colert](docs/images/ru-main.png)

## Что это

Colert собирает в одном окне то, чего не хватает Windows. **Плагины** меняют саму систему: стиль панели задач, меню «Пуск»,
Проводника. **Утилиты** это отдельные инструменты: телефон на экране компьютера, корзина у часов, исправление раскладки.

Выбираете в списке, нажимаете «Установить», настраиваете тут же. Не понравилось: «Удалить», и Windows снова прежняя.

## Возможности

- **Каталог** со снимками, описаниями и историей изменений.
- **Настройки прямо в окне** программы, без лишних окон.
- **Ярлыки утилит** на рабочем столе.
- **Обновления в один щелчок** для программы, плагинов и утилит.
- **Полное удаление**: следов в системе не остаётся.
- **Русский и английский**, светлая и тёмная тема.
- **Мастерская**: можно написать свой плагин или утилиту на C++.

## Снимки

| Утилиты | Настройки плагина |
|---|---|
| ![Страница утилиты](docs/images/ru-page.png) | ![Настройки панели задач](docs/images/ru-tune.png) |

Панель задач в стиле «Сияние»:

![Панель задач в стиле «Сияние»](docs/images/taskbar.png)

Установщик:

<img src="docs/images/ru-setup.png" width="480" alt="Установщик Colert">

## Что есть в каталоге

| [Плагины](https://github.com/ByDIZION/colert-plugins) | |
|---|---|
| Windows 11 Стили Панели Задач | Стеклянная, цветная или парящая островом панель |
| Windows 11 Стили Меню | Стили меню «Пуск» и поиска |
| Windows 11 Стили Центра Уведомлений | Стили уведомлений, календаря и быстрых настроек |
| Windows 11 Стили Проводника | Стили окон папок и Блокнота |
| Battery Live | Заряд беспроводных устройств на панели задач |
| Цвет Выделения Мышью | Свой цвет выделения вместо синего |

| [Утилиты](https://github.com/ByDIZION/colert-utilities) | |
|---|---|
| Трансляция экрана на PC (Android) | Экран телефона на компьютере, управление мышью и клавиатурой |
| Автораскладка | Исправляет слова, набранные не в той раскладке |
| Мини Корзина | Корзина у часов: двойной щелчок очищает |
| Cat Cursor | Котик вместо стрелки мыши |
| Filee | Меняет формат файлов перетаскиванием |

## Установка

1. Откройте страницу [последней версии](https://github.com/ByDIZION/Colert/releases/latest) и скачайте `Colert-Setup.exe`.
2. Запустите его и нажмите «Установить». Права администратора не нужны.

Установщик есть начиная с версии 0.5.0. Без установки подойдёт `Colert-windows.zip`: внутри один файл `colert.exe`.

Нужна 64-битная Windows 10 или 11. Плагины со стилями работают в Windows 11.

<details>
<summary>Windows предупреждает о неизвестном издателе</summary>

<br>

У программы пока нет платной цифровой подписи. Нажмите «Подробнее», затем «Выполнить в любом случае». Код открыт, а файлы
собирает GitHub: это видно на вкладке [Actions](https://github.com/ByDIZION/Colert/actions).

</details>

<details>
<summary>Как удалить</summary>

<br>

В настройках Colert или в списке программ Windows. Colert спросит, поставить программу заново с вашими плагинами или стереть
всё полностью.

</details>

## Вопросы и идеи

Пишите в [Discord](https://discord.gg/6fXSvrYB5m) или в [Issues](https://github.com/ByDIZION/Colert/issues).

## Для разработчиков

[Написать свой плагин](docs/CREATE.md) · [Как устроен Colert](ARCHITECTURE.md) · [Собрать из исходников](docs/BUILD.md) ·
[История версий](CHANGELOG.md)

Лицензия [GPL-3.0-or-later](LICENSE).

# Исходники и сборка

## Что где лежит

```
src/
  app/        окно, мастерская, трей, обновление
  core/       формат, каталог, компилятор, установка, запуск, тесты
  sdk/        то, что доступно авторам: заголовки и примеры
  assets/     значок
setup/        установщик
docs/         как написать своё
CHANGELOG.md  история версий
```

Плагины и утилиты живут отдельно: [colert-plugins](https://github.com/ByDIZION/colert-plugins) и
[colert-utilities](https://github.com/ByDIZION/colert-utilities).

- Написать своё: [CREATE.md](CREATE.md)
- Как всё устроено внутри: [ARCHITECTURE.md](../ARCHITECTURE.md)

## Как собрать

Нужны [Rust](https://rustup.rs) и Visual Studio Build Tools с компонентом C++.

    set COLERT_OWNER=ByDIZION
    cargo build --release

Установщик собирает [Inno Setup 6.7](https://jrsoftware.org/isinfo.php): `iscc /DAppVersion=0.5.0 setup\colert.iss`.

GitHub собирает программу и установщик сам после каждого изменения: вкладка Actions, «Сборка».

## Как выпустить версию

1. Поднимите `version` в `Cargo.toml` и допишите раздел в `CHANGELOG.md`.
2. Actions, «Сборка», Run workflow, галочка «Выпустить эту версию для всех».

После этого у всех, кто нажмёт «Проверить обновление», появится новая версия.

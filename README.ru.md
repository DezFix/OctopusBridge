<p align="center">
  <img src="ui/emblem.png" width="160" alt="OctopusBridge">
</p>

<h1 align="center">OctopusBridge</h1>

<p align="center"><b>Перевод и читы для одиночных игр на Ren'Py, RPG Maker, Godot и Twine</b></p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0-blue.svg" alt="GPL-3.0"></a>
  <a href="https://github.com/DezFix/OctopusBridge/releases"><img src="https://img.shields.io/github/v/release/DezFix/OctopusBridge?include_prereleases&color=blue" alt="Release"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%2F11-blue" alt="Windows 10/11">
  <a href="https://ko-fi.com/dezfix"><img src="https://img.shields.io/badge/Ko--fi-support-FF5E5B?logo=ko-fi&logoColor=white" alt="Ko-fi"></a>
</p>

<p align="center"><a href="README.md">English version</a></p>

> **Версия 8 — ранняя альфа**, написана с нуля на Rust. Старая версия на Python (7.36) осталась на [странице релизов](https://github.com/DezFix/OctopusBridge/releases).

![Обзор](docs/screenshots/overview.png)

## Что умеет

- **Переводит игру целиком до запуска.** Текст собирается из файлов игры и переводится пачками параллельно. То, что появляется только во время игры, переводится на ходу.
- **Не переписывает текст игры.** Перевод лежит рядом с игрой, в папке `ob_translation`.
- **Бесплатные переводчики без ключей.** Google, Яндекс и Bing, переключаются сами. ИИ по желанию: любой сервис, совместимый с OpenAI.
- **Таблица с правкой.** Оригинал, перевод, место и статус, исправить можно прямо в ячейке.
- **Читы во время игры.** Деньги, предметы, переменные, переключатели, сцены, скорость и другое, зависит от движка.
- **Файлы и карты.** Просмотр, сохранение и замена картинок, звука и шрифтов. Карты RPG Maker с событиями, которые можно менять.

![Читы](docs/screenshots/cheats.png)
![Карта](docs/screenshots/map.png)

## Движки

| Движок | Проверено на настоящих играх |
|---|---|
| RPG Maker MV / MZ | да |
| Ren'Py | 8.3; версии 6 и 7 ещё нет |
| Godot 3 и 4 | пока одна игра |
| Twine | SugarCube; Harlowe, Chapbook и Snowman ещё нет |

**В планах, пока не поддерживаются:** Unity, Wolf RPG, TyranoScript, AjinSyoujyo и обычные HTML-игры. Пока они есть только в старой версии 7.36.

Не поддерживаются: RPG Maker XP, VX и Ace, игры в `app.asar`, текст на картинках.

## Как пользоваться

1. Скачай exe со [страницы релизов](https://github.com/DezFix/OctopusBridge/releases), установка не нужна. Файл не подписан, поэтому Windows может предупредить: **Подробнее**, затем **Выполнить в любом случае**.
2. Перетащи в окно папку игры или её exe.
3. Нажми **Перевести игру**, потом **Играть**.

Программа говорит на языке Windows. Русский или английский можно выбрать в **Настройках**, **Язык программы**.

Храни копию сохранений и меняй только те игры, которые тебе можно менять.

## Сборка

Нужны Rust и WebView2 (в Windows 11 он уже есть).

```powershell
cargo install tauri-cli --version "^2"
cd app
cargo tauri build --no-bundle
```

Готовый файл: `target/release/octopusbridge.exe`.

## Лицензия

[GPL-3.0](LICENSE). Нашёл ошибку? [Напиши](https://github.com/DezFix/OctopusBridge/issues). Хочешь помочь развитию? [Ko-fi](https://ko-fi.com/dezfix).

# Frame Recorder 0.7.0

Приложение на Rust для записи одного монитора в Windows 10 22H2 и Windows 11 x64. Интерфейс на egui/eframe, захват экрана через DXGI Desktop Duplication. Готовая запись сохраняется в MP4 с видео H.264 и звуком AAC.

## Сборка в Windows x64

Установите стабильный Rust через rustup, Visual Studio Build Tools с компонентом «Разработка классических приложений на C++», Windows SDK и Python 3.9 или новее. Для первой сборки понадобится интернет. Откройте **Developer PowerShell for VS 2022** в корне проекта. Проверьте доступность компилятора ресурсов командой `Get-Command rc.exe`.

```powershell
rustup target add x86_64-pc-windows-msvc
py -3 scripts/prepare_ffmpeg.py
cargo build --locked --release --target x86_64-pc-windows-msvc
Copy-Item target/x86_64-pc-windows-msvc/release/frame-recorder.exe Frame.exe
.\Frame.exe
```

Приложению достаточно одного Frame.exe. При запуске оно распаковывает FFmpeg во временную папку, при штатном выходе удаляет её. Сетевое подключение для записи не требуется.

### Как подготовить FFmpeg

Скрипт скачивает [Gyan FFmpeg 9.1 essentials x64](https://www.gyan.dev/ffmpeg/builds/packages/ffmpeg-9.1-essentials_build.zip), сверяет SHA-256 архива и извлечённого файла, затем помещает только ffmpeg.exe в dist. Резервный источник — [релиз Gyan на GitHub](https://github.com/GyanD/codexffmpeg/releases/tag/9.1). Можно передать ранее загруженный архив через `py -3 scripts/prepare_ffmpeg.py --archive путь/ffmpeg-9.1-essentials_build.zip`. Существующий файл с другой контрольной суммой скрипт не заменяет.

В репозитории нет готового FFmpeg. Исходный build.rs сжимает его при сборке и создаёт значок из src/icon.rs. Не удаляйте eframe или Cargo.lock.

### Кросс-компиляция из Linux

Понадобятся rustup, Python 3, MinGW-w64 с компилятором POSIX и windres. На Debian установите gcc-mingw-w64-x86-64-posix и binutils-mingw-w64-x86-64. Работающая конфигурация сборки использовала rustc 1.100.1.

```bash
rustup target add x86_64-pc-windows-gnu
python3 scripts/prepare_ffmpeg.py
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc-posix
cargo build --locked --release --target x86_64-pc-windows-gnu
```

Результат находится в `target/x86_64-pc-windows-gnu/release/frame-recorder.exe`. Обычная сборка без Windows-цели на Linux выводит только сообщение о требуемой системе.

## Проверки

Для тестов установите ffmpeg и ffprobe в PATH на машине, которая запускает тесты. Нужны libx264, AAC и фильтры lavfi. В Windows можно добавить в PATH каталог bin из распакованного архива Gyan. В Linux подходит системная сборка FFmpeg.

```bash
cargo fmt --check
cargo test --locked --release
cargo clippy --locked --release --target x86_64-pc-windows-gnu -- -D warnings
```

Для Clippy в Windows используйте цель x86_64-pc-windows-msvc. Тесты синтетических сигналов и файлов не проверяют реальные микрофон, драйверы и видеокарту. Для ручной проверки выберите монитор и оба аудиоустройства, запишите движение и голос, поставьте на паузу, продолжите, нажмите «Стоп» и дождитесь окончания сохранения. Откройте результат кнопкой «Записи» и проверьте звук, длительность и синхронизацию.

## Возможности и ограничения

- Шесть размеров от 426 × 240 до 2560 × 1440. Цель — 60 кадров/с. Предпросмотр 240p при 5 кадрах/с можно отключить. Курсор попадает в запись.
- Программа пробует NVENC, AMF и Quick Sync, при необходимости использует x264. Итоговая нагрузка зависит от компьютера.
- Системный звук и микрофон объединяются в одну дорожку 48 кГц. Базовые коэффициенты составляют 0,33 и 1,0. При сохранении возможно дополнительное ослабление системного звука.
- Записи находятся в `%USERPROFILE%\Videos\Frame`. Оставьте место для временных сегментов и готового MP4. После сбоя сохраните папку .partial для возможного восстановления.

## Структура проекта

- src/main.rs, ui.rs, title.rs, icon.rs — запуск, окно, элементы управления и значок.
- src/app.rs, diagnostics.rs, settings.rs, storage.rs — управление записью, статистика, параметры и хранение.
- src/desktop.rs, dxgi.rs, encoder.rs, engine.rs — мониторы, захват и запуск процесса FFmpeg.
- src/audio.rs, balance.rs, muxer.rs — WASAPI через CPAL, баланс и создание MP4.
- eframe — локальная версия 0.31.1 с объединением запросов перерисовки при движении мыши. Изменены native/glow_integration.rs и native/mod.rs, добавлен native/motion.rs внутри eframe/src.
- Measure-Frame.ps1 измеряет потребление ресурсов запущенного Frame.exe и дочерних процессов. bench.py — отдельный синтетический тест x264 для Unix, например `python3 bench.py ultrafast`.
- installer.nsi — сохранённый вспомогательный сценарий NSIS старой раскладки. Для его запуска после сборки скопируйте Frame.exe, README.md, REPORT.md и Measure-Frame.ps1 в dist и выполните `makensis installer.nsi`. Этот сценарий дополнительно упаковывает внешнюю копию FFmpeg. Для однофайловой версии он не требуется.

## Лицензирование

Собственный код Frame Recorder распространяется по лицензии GNU GPL v3 (GPL-3.0-only) — см. [LICENSE](LICENSE). Copyright (c) 2026 fiuwak.

Сторонние компоненты сохраняют собственные лицензии: см. [уведомления о компонентах](THIRD_PARTY.md), [реестр зависимостей](licenses/README.md) и лицензии FFmpeg в dist/.

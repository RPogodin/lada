# Исходники и проверка

Рабочий каталог для всех команд — корень с `Cargo.toml`. Архив `Lada-source.zip` содержит каталог `vendor/` с исходниками зависимостей из `Cargo.lock` и конфигурацию Cargo для автономной сборки. Инструменты сборки, SDK и браузеры в архив не входят.

## Среда

- macOS с Command Line Tools, системными AppKit, WebKit, AudioToolbox, CoreMIDI и UniformTypeIdentifiers для GUI. Минимальная версия развёртывания 13.0.
- Rust 1.89+ с Cargo, редакция 2024. Локальная проверка использует стабильную 1.101.0. Для универсального приложения установите стандартные библиотеки Rust под `x86_64-apple-darwin` и `aarch64-apple-darwin`. Для сборки только на текущей машине достаточно родной цели.
- Python 3 для упаковки локальной конфигурации, проверки документации и сбора лицензий. Node и внешние инструменты нужны только для дополнительных интеграционных тестов.
- Если в рабочем каталоге есть отдельный Rust в `.toolchain`, команда `source scripts/env.sh` включает его только в текущем сеансе оболочки. В исходном архиве этот каталог отсутствует. При обычной установке используется Rust из PATH.

## Сборка

```sh
source scripts/env.sh
cargo build --offline --locked --release
target/release/edo --version
target/release/edo gui --workspace "$PWD/target/test-score"
```

Для разработки непосредственно в копии без `vendor/` при пустом кэше один раз выполните `cargo fetch --locked`. В автономном архиве этот шаг можно пропустить. Если одна из архитектур отсутствует, при установленном rustup её можно добавить через `rustup target add aarch64-apple-darwin x86_64-apple-darwin`.

```sh
CARGO_NET_OFFLINE=true scripts/package-mac.sh
scripts/package-source.sh
```

В `dist/` появятся `Lada.app`, `Lada-macOS.zip`, `Lada-source.zip`, `Lada-guide.html`, `lada.mcp.json` и `lada-review.mcp.json`. В файлах настроек записан абсолютный путь к локальной сборке. Скрипт упаковки вызывает `lipo` и `codesign` с локальной подписью ad hoc, затем проверяет подпись. Готовая иконка находится в `native/Lada.icns`. Для её пересоздания из `native/icon.m` запустите `REBUILD_ICON=1 scripts/package-mac.sh`.

### Поддержка VST3 и Audio Unit на дорожках

Перед сборкой укажите полный путь к [VST3 SDK](../../plugin/BUILD.md) в `VST3_SDK` и добавьте CMake в PATH. Скрипт упаковки соберёт и подпишет Universal-библиотеку `LadaTracks.dylib` в папке Frameworks. В исполняемом файле Cargo и в сборке без SDK доступны Rift, Wave и FX. Для подключения внешних инструментов используйте полную сборку приложения.

```sh
python3 scripts/qa-track-mac.py dist/Lada.app dls --lang ru
```

Эта дополнительная проверка откроет Apple DLS во временном проекте, сохранит состояние плагина и проверит стерео WAV 24 бит. Для проверки установленного и активированного Omnisphere вместо `dls` используйте `vst` или `au`.

## Сборка Rift и Wave

Подготовьте [VST3 SDK](../../plugin/BUILD.md#build-wave-and-rift-as-instruments). В архив `dist/Lada-Instruments-macOS.zip` входят два независимых VST3 для Mac и инструкции на двух языках. В каждом есть подписанный помощник `Contents/Helpers/lada-vst-mcp`. Для [связи с окном](MCP.md#vst3-mcp) достаточно одного из них. Настольное приложение умеет запускать тот же сервер командой `edo mcp --vst`.

```sh
source scripts/env.sh
scripts/build-instruments.sh
scripts/test-instruments.sh headless
LADA_LANG=ru scripts/test-instruments.sh ui
REUSE_INSTRUMENTS=1 scripts/package-instruments.sh
python3 -I scripts/package-rift.py dist/Lada.app/Contents/MacOS/edo dist/Lada-Rift.zip
```

Последняя команда собирает редактируемую «Радиотень» в 24 EDO по данным собранного приложения. Она получает рифф через [Rift MCP](MCP.md#rift-mcp), записывает его всеми шестью тембрами и сверяет файлы `.ladasynth` с дорожками проекта. Для работы только над тембрами в редакторе используйте `edo --workspace DIR mcp --rift --review-only`.

## Сборка выпуска из коммита

Скрипт собирает **Git HEAD** в отдельной временной папке. Незакоммиченные правки остаются за пределами сборки. Подготовьте [VST3 SDK](../../plugin/BUILD.md) и акустический банк. Перед выпуском задайте версию пакета в `Cargo.toml`, обновите `Cargo.lock`, увеличьте номер сборки в `native/Info.plist` и добавьте датированную запись в [CHANGELOG.md](../../CHANGELOG.md). Сохраните изменения в Git. Приложение и плагин получат версию из Cargo.

```sh
source scripts/env.sh
python3 -I scripts/package-release.py
```

В `dist/releases/vX.Y.Z/` появятся архивы приложения и плагина для Intel и Apple Silicon, редактируемые примеры, страница для прослушивания, оба автономных руководства, журнал изменений, идентификатор коммита и контрольные суммы. Скрипт проверяет подписи и архивы, запускает валидатор VST3, тестовый хост и проверки выпуска. Папка с готовой версией защищена от замены. Для проверки копии выполните в папке версии `shasum -a 256 -c SHA256SUMS.txt`. Публикация выполняется отдельно.

## CLI

```sh
EDO="$PWD/dist/Lada.app/Contents/MacOS/edo"
"$EDO" --help
"$EDO" tools
"$EDO" guide > "$PWD/target/Lada-guide.html"
"$EDO" --workspace "$PWD/target/test-score" score
"$EDO" --workspace "$PWD/target/test-score" export "$PWD/target/score.lada"
"$EDO" --workspace "$PWD/target/test-score" render "$PWD/target/score.lada" "$PWD/target/score.wav"
"$EDO" --workspace "$PWD/target/test-score" render "$PWD/target/score.lada" "$PWD/target/loop.wav" --loop
"$EDO" --workspace "$PWD/target/test-score" export "$PWD/target/loop.stems" --loop
"$EDO" --workspace "$PWD/target/test-score" levels "$PWD/target/score.lada"
"$EDO" --workspace "$PWD/target/test-score" render "$PWD/target/score.lada" "$PWD/target/level.wav" --lufs -16 --peak -1 --limit-db 2
"$EDO" --workspace "$PWD/target/test-score" examples "$PWD/target/etudes"
"$EDO" --workspace "$PWD/target/test-score" export "$PWD/target/score.mid"
"$EDO" --workspace "$PWD/target/test-score" export "$PWD/target/score.midi"
"$EDO" --workspace "$PWD/target/test-score" export "$PWD/target/parts.midstems"
"$EDO" --workspace "$PWD/target/test-score" export "$PWD/target/parts.mpe"
"$EDO" --workspace "$PWD/target/test-score" export "$PWD/target/score.scl"
"$EDO" --workspace "$PWD/target/test-score" export "$PWD/target/score.kbm"
"$EDO" --workspace "$PWD/target/test-score" export "$PWD/target/score.scala"
"$EDO" --workspace "$PWD/target/test-score" export "$PWD/target/parts.stems"
```

В CLI расширение `.mid` выбирает SMF 0, `.midi` — многодорожечный SMF 1. Папка `.midstems` содержит отдельный MIDI для каждой партии с нотами. В папке `.mpe` используются раздельные каналы MPE для каждой одновременной ноты. В GUI тип задаётся через список, сами MIDI сохраняются с расширением `.mid`.

Существующие пути CLI не заменяет. Для повторного запуска используйте новые имена. `render` открывает копию проекта для вывода, без подмены партитуры в сессии. Параметр `--workspace` имеет приоритет над `LADA_HOME`. Вне macOS доступны функции CLI и stdio MCP. Нативное окно привязано к macOS.

Команда `examples` создаёт новую папку с 20 этюдами, двумя версиями восьмитактового демо и пьесой «Пока горит окно» на 32 такта. Упаковка для macOS кладёт все 23 проекта в `dist/Lada-examples.zip`. Отдельно создаются `dist/Lada-19EDO.wav`, `dist/Lada-Acoustic.wav`, `dist/Lada-31EDO.lada` и `dist/Lada-31EDO.wav`. Файл `dist/Lada-31EDO-master.wav` получает целевую громкость −14 LUFS с потолком −1 dBTP без сжатия пиков. Измерения исходного и готового звука сохраняются в `dist/Lada-31EDO-levels.json`.

Банк [VSCO 2 CE](ACOUSTIC.md) находится в `assets/acoustic`. Собранное приложение ищет его в `Contents/Resources/assets/acoustic`. Отдельный бинарный файл использует исходный каталог сборки или путь `LADA_ACOUSTIC` к папке с `bank.pcm`.

## Тесты

```sh
source scripts/env.sh
cargo fmt --all -- --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo test --locked --offline --release -- --include-ignored --nocapture
cargo build --locked --offline --release
python3 -I scripts/docs-smoke.py target/release/edo
node scripts/timing-smoke.cjs target/release/edo
```

Расширенный прогон с `--include-ignored` рендерит все 1 024 тембра и проверяет, что звуки не молчат, уровни конечны и выборки PCM не совпадают побайтно. Это проверка сигнала. Восприятие контраста между тембрами требует прослушивания. Нагрузочный тест измеряет отношение длительности аудио ко времени вычислений на конкретном процессоре.

Дополнительные проверки используют локально установленные `@modelcontextprotocol/sdk` версии 1.x и Playwright с WebKit. Можно задать `MCP_SDK` как абсолютный путь к `dist/esm` внутри пакета SDK и `LADA_PW` как путь к каталогу пакета `playwright`. Для них нужны Node и заранее установленный браузер Playwright.

```sh
node scripts/mcp-smoke.mjs target/release/edo
node scripts/ui-smoke.cjs target/release/edo
LADA_STRESS=1 node scripts/ui-smoke.cjs target/release/edo
```

Первый сценарий запускает дочерний MCP-сервер в отдельной временной сессии. Второй открывает встроенный интерфейс в headless WebKit и связывает его с тем же обработчиком Rust по двум локальным каналам. Он проверяет мышь, клавиатуру, запись MIDI-событий, масштаб, A/B, ответ агента, обмен WAV и экспорт. Для системных диалогов в тесте подставляются временные пути. Скриншоты находятся в `output/playwright/`.

Третья команда дополнительно загружает 50 000 нот в 600 EDO, измеряет отрисовку, проверяет отображение силы нажатия и передачу выделения в MCP. Тест `tests/pipe.rs` запускает отдельный процесс сервера, отменяет ожидание и рендер и проверяет восстановление чтения после слишком большого сообщения.

Для проверки WKWebView, открытия AudioQueue, команды системного меню «Выбрать всё» и автоматического выхода можно запустить нативное окно в изолированной сессии. Используйте новое имя снимка.

```sh
SMOKE_DIR="$(mktemp -d)"
LADA_SMOKE_PNG="$SMOKE_DIR/window.png" dist/Lada.app/Contents/MacOS/edo gui --workspace "$SMOKE_DIR/score"
```

### Мелодические переходы и поиск

Тесты `glide` сверяют форму переходов и непрерывность высоты, давления и яркости по тикам во всех двадцати строях. В `intonation::map` проверяется выбор ближайшего простого отношения полным перебором для 2–600 EDO. В `motif::repeats` есть поиск копий, переносов, зеркальных ходов и голосов аккорда, постраничная выдача и пример с 50 000 нот. В WebKit сценарий `scripts/ui-smoke.cjs` сравнивает результаты поиска с MCP, выделяет каждую четвёртую позицию и сверяет ID. Проверяются размеры графика при ширине 900 пикселей и отсутствие правок проекта при поиске.

Тест `desktop::excerpt_tests` сравнивает пробу выделенных нот с отдельным рендером отфильтрованного проекта в соло и полным миксом на том же интервале. Проверяются временные повторы, возврат к исходному курсору и ошибки ID. В `realtime::tests::hard_cuts_and_restarts_do_not_click` оценивается максимальная разность соседних отсчётов синуса при одновременных командах транспорта, коротком буфере, принудительной остановке и исчерпании 24 голосов предпрослушивания.

При `LADA_SIZING=1` сценарий `scripts/ui-smoke.cjs` проверяет неизменность области сетки при смене текста подсказок на 16 размерах окна. `LADA_CHAT=1` запускает отдельный сценарий ручного обмена JSON. В нём проверяются выбор сопровождения, повторное открытие, ошибка в ноте, устаревший ответ, прослушивание вариантов, выбор, отмена и новая партия. Внешнее подключение к чатам не требуется. Дополнительно тесты `shift::tests` сравнивают перенос по ступеням с полным перебором, а `chat::tests` проверяют состав исходного текста и отклонение недопустимых команд.

### Время записи и экспорт петель

`scripts/timing-smoke.cjs` использует встроенный модуль Node VM. Он проверяет синтаксис всего интерфейса из собранного файла и сравнивает его модули записи с исходниками. Затем проверяет время исполнения на сменах темпа, повторе, при компенсации задержки, разной силе привязки и переполнении очереди MIDI.

`tests/cycle.rs` сравнивает PCM24 нескольких повторов с непрерывным рендером. Дополнительно проверяются скачки панорамы, голоса в затухании, отмена во время подготовки, совпадение длины отдельных партий и пики при повторе уже нормализованного файла.

В схемах инструментов применяется [диалект JSON Schema по умолчанию в MCP](https://modelcontextprotocol.io/specification/2025-11-25/basic#json-schema-usage). Одинаковые определения операций сгруппированы, чтобы список инструментов занимал меньше места в контексте агента.

### Проверка регистров WAV

Тесты модуля `registers` разделяют 48 калибровочных тонов с разными уровнями при 24, 44,1 и 48 кГц, проверяют ручную замену высоты, дрейф, распознавание близких опор, перенос сэмплов в чистую сессию, отмену и отказ при устаревшей версии. Тест `early_peak_matches_complete_search` сравнивает поиск основной частоты с полным расчётом нормализованной разности для 120 сигналов. Досрочный выход возможен только для первого подходящего максимума, который сохранится даже при сходстве 1 на следующих задержках.

Файл `scripts/qa-tones.cjs` строит короткую запись из отдельных нот. Сценарий SDK отправляет её в `sound_receive`, получает нарезку через `sound_inbox` и прослушивает одну клавишу и предложение с пятью регистрами. Проверка WebKit открывает локальный WAV и входящий файл, изменяет контуры мышью и вручную, прослушивает, отменяет изменения и сверяет партитуру.

### Проверка живого обмена

В модульных тестах `sound_live::tests` используется локальный Unix-сокет. Такие же права нужны для этих сценариев в WebKit. В режиме разработки на macOS отдельная проверка запускает UI-протокол с обычным аудиовыходом на нулевой громкости. Нужен доступ к устройству вывода, микрофон не используется.

```sh
python3 -I scripts/live-smoke.py target/release/edo
```

Тест открывает временную сессию, запускает клиента в режиме предложений и сравнивает оригинал с 4 секундами записи при одновременном возврате WAV. Затем замеряет время 180 запросов `exchange`. Тестовый режим `LADA_TEST_QUEUE=1` действует только для `ui-stdio`. Громкость системы не меняется.

### Проверка CoreMIDI

Вход учитывает [MIDITimeStamp](https://developer.apple.com/documentation/coremidi/miditimestamp) из каждого [MIDIEventPacket](https://developer.apple.com/documentation/coremidi/midieventpacket/timestamp). `native/midi_input.h` читает пакеты UMP. `native/window.m` группирует подряд идущие движения контроллеров, сохраняя исходные метки с шагом микросекунды. `ui/miditime.js` сопоставляет монотонные часы двух процессов. Время нажатия и длительность берутся из событий. Точность привязки к воспроизведению зависит от запуска аудиоочереди и задержки устройства. В тесте передаётся 1152 события CC74 с интервалами между пакетами 1,25 мс. Поток приёмника задерживается на 60 мс для проверки очередности и времени после накопления событий.

Отдельная программа для macOS создаёт закрытый виртуальный источник, соединяет его с настоящим портом ввода приложения и проверяет порядок событий, фильтрацию и отключение. Для передачи событий используется ссылка на источник внутри одного процесса. Окно редактора заменено приёмником сообщений. Тест не требует внешней клавиатуры или подключения сетевой MIDI-сессии.

```sh
clang -fobjc-arc -fblocks -mmacosx-version-min=13.0 -Wall -Wextra -Wno-unused-parameter -framework Cocoa -framework WebKit -framework AudioToolbox -framework UniformTypeIdentifiers -framework CoreMIDI scripts/coremidi-smoke.m -o target/coremidi-smoke
target/coremidi-smoke
```

Тест выхода дополнительно создаёт скрытый порт теми же функциями, что и Lada. Он проверяет 131 слово UMP в четырёх пакетах с двумя временными метками. Для проверки полного пути добавьте `LADA_SMOKE_DAW=1` к приведённой выше команде с `LADA_SMOKE_PNG`. Окно откроет **только закрытый** тестовый источник, проверит свойство `kMIDIPropertyPrivate` и соединится с ним по ссылке. В журнале сравните числа `on` и `off`, наличие давления, колесо и строку `Lada private MPE released ok`.

При обычной работе порт создаётся только по команде из окна передачи. Его создаёт [MIDISourceCreateWithProtocol](https://developer.apple.com/documentation/coremidi/midisourcecreatewithprotocol(_:_:_:_:)), данные рассылает [MIDIReceivedEventList](https://developer.apple.com/documentation/coremidi/midireceivedeventlist(_:_:)) с ненулевыми [метками системных часов](https://developer.apple.com/documentation/coremidi/miditimestamp). Поток аудио отправляет в ограниченную очередь только время и размер буфера. Поток MIDI сопоставляет с ними позиции событий MPE в кадрах 48 кГц. Начальная оценка задержки составляет два буфера по 256 кадров. Результат в реальной DAW зависит от обработки меток времени, буферов и задержки её синтезаторов.

### Независимая сверка Scala

Необязательная проверка использует заголовки MIT [Surge Tuning Library](https://github.com/surge-synthesizer/tuning-library/tree/fce2d895f1a9c7a5d1a447db25a6eb1a9a3a62ed). В папку `.research/surge-tuning` помещаются `Tunings.h`, `TuningsImpl.h` и `TuningsConcepts.h` из каталога `include` этой версии. Они нужны только для независимой проверки. Инструмент читает SCL и KBM и рассчитывает частоту каждой клавиши. Сценарий сравнивает результат с формулой EDO по данным проектов.

```sh
clang++ -std=c++20 -O1 -I.research/surge-tuning scripts/scala-check.cpp -o target/scala-check
python3 -I scripts/scala-smoke.py target/release/edo target/scala-check
```

Для независимой сверки TUN поместите [AnaMark Tuning Library](https://github.com/zardini123/AnaMark-Tuning-Library/tree/9d6160141f53235807ac65381ab3839a35ab4856) в `.research/ana-check`. Библиотека нужна только для теста. Проверка охватывает карты партий в 31 проекте и все 128 клавиш четырёх раскладок C–C. Файлы содержат две таблицы из [разделов 3.5 и 3.6 спецификации AnaMark](https://www.mark-henning.de/files/am/Tuning_File_V2_Doc.pdf). На результат в синтезаторе также влияют его собственная настройка, транспозиция и модуляции.

```sh
clang++ -std=c++17 -I.research/ana-check scripts/tun-check.cpp \
  .research/ana-check/TUN_Scale.cpp .research/ana-check/TUN_StringTools.cpp -o target/tun-check
python3 -I scripts/scala-smoke.py target/release/edo target/scala-check target/tun-check
```

### Сверка громкости и пиков

`edo levels` измеряет активную партитуру. С путём к `.lada` команда работает с указанным проектом без замены открытой сессии. Параметры измерителя соответствуют стерео 48 кГц. Для взвешивания, двух порогов и полифазной интерполяции в 4 раза использованы приложения 1 и 2 [ITU-R BS.1770-5](https://www.itu.int/rec/R-REC-BS.1770-5-202311-I/en). Мгновенное и кратковременное окна равны 400 мс и 3 с. Максимумы ищутся через 10 мс. Для интегральной громкости перекрытие окон 75%. В `tests/meter.rs` синтезируются стереосигналы по таблице 1 [EBU Tech 3341](https://tech.ebu.ch/docs/tech/tech3341.pdf). Это инженерные проверки, у программы нет сертификации измерительного прибора.

Для независимой сверки понадобится распакованная [libebur128 1.2.6](https://github.com/jiixyj/libebur128/releases/tag/v1.2.6). Укажите папку с `ebur128.c` и `ebur128.h`. Утилита читает WAV каждого примера и сравнивает его с результатом `levels` для исходного проекта. Межотсчётные пики могут немного отличаться из-за разных фильтров интерполяции. Библиотека требуется только для этой проверки.

```sh
EBU=/path/to/libebur128-1.2.6/ebur128
clang -O3 -I"$EBU" scripts/levels-check.c "$EBU/ebur128.c" -lm -o target/levels-check
python3 -I scripts/levels-smoke.py target/release/edo target/levels-check
python3 -I scripts/master-smoke.py target/release/edo target/levels-check
```

### Измерения банка

Готовый индекс `assets/timbres.json` встроен в приложение. После изменения голосов, огибающих, сэмплов или рендерера обновите его и проверьте ещё раз.

```sh
cargo run --release --offline --locked --example measure_bank -- assets/timbres.json
cargo test --release --offline --locked --lib timbres -- --include-ignored --nocapture
cargo test --release --offline --locked --test timbres
```

Для каждого номера звучат 110, 220, 440 и 880 Гц с силой 100. На каждую ноту приходится секунда сухого звука и ещё 400 мс после отпускания. Атака измеряется до половины наибольшего 20-миллисекундного RMS окном в один период с шагом 0,25 мс. Уровни удержания и затухания относятся к тому же максимуму. Для спектра используется преобразование Фурье по 2048 отсчётам с окном Ханна. Энергия распределяется по 12 полосам вокруг гармоник и суммарной верхней полосе. Яркость — центр энергии спектра, делённый на частоту ноты. В расстояние входят отдельно начало и середина звука, нарастание и два относительных уровня. Сходство ориентировочное, оценка слушателя может отличаться.

## Общие возможности обоих редакторов

Все нынешние и будущие функции работы с партитурой должны быть доступны и в сетке ступеней, и в Continuum Roll. Используйте общую модель Rust и общие команды. Смена вида сохраняет ID, высоты, кривые, выделение, воспроизведение, ревизию и историю отмены. Правки времени и высоты сохраняют все семь параметров звука. Явно описывайте ограничения внешних синтезаторов.

Проверяйте оба вида в Lada и Lada Roll VST3, на русском и английском языках, мышью и клавиатурой, в узком окне и с отключёнными анимациями. Для MCP нужна эквивалентная операция в координатах партитуры с возможностью проверки, прослушивания и предложения правки без управления интерфейсом. Сравнивайте оба вида на одном сохранённом проекте. Сопровождайте новое поведение регрессионным тестом.

## Устройство

| Узел | Реализация |
|---|---|
| Проект и транзакции | `src/music.rs`, `edit.rs`, `phrasing.rs`, `analysis.rs`, `workspace.rs` |
| Метки и монтаж по тактам | `src/arrange.rs`, `ui/arrange.js` |
| Карта темпа и перевод между тиками, секундами и отсчётами | `src/tempo.rs`, `ui/tempo.js` |
| Подбор второго голоса | `src/counterline.rs`, `ui/counterline.js` |
| Подписи ступеней и текстовый ввод | `src/spelling.rs`, `src/sequence.rs`, `src/desktop/typing.rs`, `ui/piano.js`, `ui/typing.js` |
| Сравнение строев и проба X | `src/contrast.rs`, `src/listening.rs`, `src/listening/player.rs`, `ui/listening.js` |
| Интонация отрывка и сохранение конкретного варианта B | `src/intonation/phrase.rs`, `src/listening.rs`, `ui/balance.js` |
| Живой обмен с клиентом и запись стереоответа | `src/sound_live.rs`, `src/sound_live/`, `ui/duplex.js`, `scripts/sound-duplex.py` |
| Нормализация и проверка PCM24 | `src/master.rs`, `src/meter.rs`, `ui/export.js` |
| Лады, аккорды и этюды | `src/tuning.rs`, `intonation.rs`, `etudes.rs`, `demo.rs` |
| Раскладки клавиш для музыканта и агента | `src/keyboard.rs`, `ui/keyboard.js` |
| Рисование линии и перевод в ноты | `src/contour.rs`, `src/desktop/typing.rs`, `ui/contour.js` |
| Звуковой движок | `src/bank.rs`, `src/bank/partials.rs`, `acoustic.rs`, `synth.rs`, `sampler.rs`, `realtime.rs`, `resample.rs`, `wav.rs` |
| Сборка партии из вариантов MCP | `src/takes/assembly.rs`, `src/takes/assembly/splice.rs`, `src/desktop/assembly.rs`, `ui/assembly.js` |
| Автоматизация | `src/automation.rs`, `ui/automation.js` |
| Микшер и измерение уровня | `src/mix.rs`, `meter.rs`, `ui/mixer.js` |
| Виртуальный выход MPE | `src/outgoing.rs`, `src/outgoing/`, `native/midi_output.h`, `ui/daw.js` |
| Перенос партий между проектами | `src/parts.rs`, `src/desktop/library.rs`, `src/workspace.rs`, `ui/collection.js` |
| Личные инструменты | `src/presets.rs`, `src/desktop/presets.rs`, `ui/presets.js` |
| Измерение и нарезка WAV | `src/registers.rs`, `src/desktop/registers.rs`, `src/wav.rs`, `ui/registers.js` |
| MIDI, Scala, фоновый экспорт | `src/midi.rs`, `export.rs`, `scala.rs`, `ui/scala.js`, `bounce.rs` |
| Одноголосная транскрипция | `src/transcribe.rs`, `ui/transcribe.js` |
| MCP, запросы и сравнение вариантов | `src/mcp.rs`, `bridge.rs`, `drafts.rs`, `takes.rs`, `rollmap.rs` |
| Окно и системный ввод | `src/desktop.rs`, `native/window.m`, `build.rs` |
| Руководство, поиск и сборка HTML | `src/guide.rs`, `ui/manual.js`, `ui/manual.css`, `ui/guide.js` и собственные снимки редактора в `docs/figures/` |
| Редактор, панели, изгибы, интервалы | `ui/index.html` и `ui/*.js`, `ui/style.css` |

Для транскрипции используется собственная реализация нормированной функции квадратичной разности во временной области. Выбор пиков основан на работе Маклауда и Уайвилла [A Smarter Way to Find Pitch](https://quod.lib.umich.edu/cgi/p/pod/dod-idx/smarter-way-to-find-pitch.pdf?c=icmc%3Bidno%3Dbbp2372.2005.107%3Bformat%3Dpdf). После фильтрации и пересчёта до 12 кГц анализатор рассматривает окна по 48 мс с шагом в 10 мс. Разделение на ноты и преобразование в текущий строй выполняются отдельно.

Внешние библиотеки перечислены в [NOTICE.txt](../NOTICE.txt). Список пересоздаётся командой `python3 -I scripts/notices.py` по метаданным Cargo. Патчи синтезатора и примеры написаны для проекта. Лицензии программных библиотек не распространяются автоматически на файлы WAV пользователя.

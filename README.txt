phoenix-bypass — обход Phoenix ClientAccessGate (DLL + лаунчер + watcher)
================================================================================

ЧТО ВНУТРИ
----------
  access_gate/          — патч client.access.read
  phoenix_gate/         — phoenix_gate.dll, phoenix_gate_launcher.exe
  phoenix_watcher/      — phoenix_watcher.exe (инжект при запуске Discord)
  build.ps1             — сборка (артефакты cargo → build\)
  release/              — только готовые файлы после build.ps1 (без мусора)
  build/                — кэш сборки cargo (можно не трогать)

ТРЕБОВАНИЯ
----------
  Windows 10/11, x64
  Установленный Discord Phoenix (%LOCALAPPDATA%\Discord\phoenix-*\Discord.exe)
  Инструменты для сборки C++ (для rustup): Visual Studio Build Tools
    или «Разработка классических приложений на C++» в Visual Studio

КАК УСТАНОВИТЬ RUST
-------------------
1. Открой в браузере: https://rustup.rs/
   (зеркало: https://www.rust-lang.org/tools/install)

2. Скачай и запусти rustup-init.exe (64-bit).

3. В консоли установщика выбери вариант по умолчанию (1) — stable, x86_64-pc-windows-msvc.

4. После установки закрой и снова открой PowerShell или cmd.

5. Проверка:
     rustc --version
     cargo --version

   Должны показаться версии (например rustc 1.xx, cargo 1.xx).

КАК СОБРАТЬ
-----------
1. Открой PowerShell.

2. Перейди в эту папку:
     cd путь\к\phoenix-bypass

   Пример:
     cd C:\Users\user\Desktop\dis-acc-manager\phoenix-bypass

3. Запусти скрипт сборки:
     .\build.ps1

   Если PowerShell ругается на выполнение скриптов:
     Set-ExecutionPolicy -Scope CurrentUser RemoteSigned
     .\build.ps1

4. Готовые файлы (папка release\ — только то, что нужно для запуска):
     release\phoenix_watcher.exe
     release\phoenix_gate_launcher.exe
     release\phoenix_gate.dll
     release\access_gate_manifest.json
     release\README.txt

   Служебные файлы cargo: build\release-fast\ (не раздавать)

РУЧНАЯ СБОРКА (без build.ps1)
------------------------------
     cargo build --workspace --profile release-fast --target-dir build

     затем скопируй нужное в release\ вручную или запусти build.ps1

КАК ПОЛЬЗОВАТЬСЯ
----------------
  Вариант A — лаунчер (инжект до старта процесса, предпочтительно):
    Положи в одну папку launcher.exe, phoenix_gate.dll, access_gate_manifest.json
    Запусти phoenix_gate_launcher.exe

  Вариант B — phoenix_watcher (без окна консоли):
    В одной папке: phoenix_watcher.exe, phoenix_gate.dll, access_gate_manifest.json
    Запусти phoenix_watcher.exe (работает в фоне).
    Открой Discord Phoenix как обычно — watcher сам подгрузит DLL.

  Для watcher и лаунчера dll + manifest должны лежать в той же папке, что и exe.

АВТОЗАПУСК phoenix_watcher
----------------------------
  Watcher должен стартовать вместе с Windows. Папку release\ лучше не переносить
  после настройки автозапуска (в реестре/ярлыке — полный путь к exe).

  Способ 1 — папка «Автозагрузка» (проще всего)
    1. Win+R → shell:startup → Enter
    2. ПКМ → Создать → Ярлык
    3. Объект: полный путь к phoenix_watcher.exe, например:
         C:\Users\ИМЯ\...\phoenix-bypass\release\phoenix_watcher.exe
    4. Имя ярлыка: Phoenix Watcher

  Способ 2 — реестр (текущий пользователь)
    PowerShell (подставь свой путь к exe):

      $exe = "C:\полный\путь\phoenix-bypass\release\phoenix_watcher.exe"
      reg add "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" `
        /v "PhoenixWatcher" /t REG_SZ /d "`"$exe`"" /f

    Удалить из автозагрузки:
      reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" `
        /v "PhoenixWatcher" /f

  Способ 3 — «Диспетчер задач» → вкладка «Автозагрузка»
    Можно включить/отключить ярлык или запись Run, если она там видна.

  Проверка: перезагрузка ПК → в «Диспетчере задач» → «Подробности»
    должен быть процесс phoenix_watcher.exe.

  Остановить watcher: «Диспетчер задач» → завершить phoenix_watcher.exe.

ПРИМЕЧАНИЯ
----------
  • Первый cargo build скачает зависимости из интернета (crates.io, git).
  • Антивирус может ругаться на DLL-инжект — это ожидаемо для такого кода.
  • После обновления Discord может понадобиться новый access_gate_manifest.json
    (положи рядом с DLL или задай переменную DIS_ACC_GATE_MANIFEST).
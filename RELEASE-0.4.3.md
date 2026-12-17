# WinCleaner 0.4.3

**English** · [Русский](#русский)

## ⚠️ The installer is not code-signed

Windows will show "Windows protected your PC / Unknown publisher" on first run.
That appears for any unsigned installer. To continue: **More info** → **Run
anyway**. The source is here if you prefer to build it yourself.

## Fixed: some catalogue apps would not install

Checked every catalogue entry against the live winget index. Four were broken:

| Entry | Problem |
|---|---|
| OBS Studio | `OBSStudio.OBSStudio` — id does not exist |
| EA app | `EA.EADesktop` — id does not exist |
| Krita | `Krita.Krita` — id does not exist |
| WhatsApp | no package in the winget source at all |

The first three now use their real ids (`OBSProject.OBSStudio`,
`ElectronicArts.EADesktop`, `KDE.Krita`), each verified with `winget show`.
WhatsApp was removed: it exists only in the Microsoft Store source, so anyone
with the Store removed could never install it from here.

## Fixed: install failures said nothing useful

When installation failed, the app showed winget's last line of output — often a
hex code in a language that did not match the interface. Worse, on a system
without App Installer the message was just "winget not found", with no hint that
the whole feature was unavailable.

The Install tab now checks what this machine can actually do and says so before
you click anything:

- **No App Installer** — the message explains that catalogue installs cannot
  work and points to the vendor links instead.
- **App Installer present but winget won't start** — tells you to repair App
  Installer in Settings → Apps → Advanced app settings.
- **No Store** — a note explains that Store-only apps will not install, and that
  vendor links cover those cases.

Failures during install are also translated into an action instead of a code:

| winget says | you see |
|---|---|
| `No package found`, `0x8a150014` | the id changed; run `winget source update` or use the vendor site |
| `0x8a15000f`, `0x8a150042` | no connection to the source; check internet or blocking of `cdn.winget.microsoft.com` |
| msstore search failed | the app is Store-only and the Store is gone; use the vendor site |
| `0x80073D02`, `0x80073CF9` | installation interrupted; free space on C: and retry |

## Also in this build

- The disk map opens the real drive root instead of the folder the app was
  started from, and shows up to 200 entries per level.
- Partly deleted folders are reported separately instead of being counted as
  fully deleted.

## Requirements

- Windows 10 or 11, 64-bit
- Administrator rights for system caches, services and restore points

## Checksum

```
SHA-256: 9EC3FAFD232915EDF440D1A91D5F82EB5C690357E9D779FE7EFF3D5B047F77E5
```

```powershell
certutil -hashfile WinCleaner-Setup.exe SHA256
```

Author: Winlein — https://t.me/Winlein

---

# Русский

## ⚠️ Установщик без цифровой подписи

При первом запуске Windows покажет «Windows защитила ваш компьютер /
Неизвестный издатель». Так бывает с любым неподписанным установщиком. Чтобы
продолжить: **Подробнее** → **Всё равно запустить**.

## Исправлено: часть программ из каталога не устанавливалась

Сверил каждый пункт каталога с живым индексом winget. Четыре были сломаны:

| Пункт | Проблема |
|---|---|
| OBS Studio | `OBSStudio.OBSStudio` — такого id нет |
| EA app | `EA.EADesktop` — такого id нет |
| Krita | `Krita.Krita` — такого id нет |
| WhatsApp | в источнике winget пакета нет вообще |

Первые три теперь используют настоящие id (`OBSProject.OBSStudio`,
`ElectronicArts.EADesktop`, `KDE.Krita`), каждый проверен командой
`winget show`. WhatsApp убран: он есть только в источнике Microsoft Store,
поэтому у кого Store вырезан — поставить его отсюда было нельзя.

## Исправлено: при сбое установки ничего не было понятно

Раньше при ошибке показывалась последняя строка вывода winget — часто это
шестнадцатеричный код на языке, не совпадающем с интерфейсом. А на системе без
«Установщика приложений» сообщение было просто «winget не найден», без намёка,
что вся функция недоступна.

Теперь вкладка «Установка» проверяет, что вообще может эта машина, и говорит об
этом заранее:

- **Нет App Installer** — сообщение объясняет, что установка из каталога
  невозможна, и предлагает ссылки на сайты производителей.
- **App Installer есть, но winget не запускается** — советует восстановить его
  в «Параметры → Приложения → Дополнительные компоненты».
- **Нет Store** — примечание объясняет, что программы только из Store не
  установятся, и что ссылки на сайты производителей это покрывают.

Ошибки при установке тоже переведены в действие, а не в код:

| winget сообщает | вы видите |
|---|---|
| `No package found`, `0x8a150014` | идентификатор сменился; выполните `winget source update` или возьмите программу с сайта |
| `0x8a15000f`, `0x8a150042` | нет связи с источником; проверьте интернет или блокировку `cdn.winget.microsoft.com` |
| сбой поиска в msstore | программа только в Store, а Store удалён; возьмите с сайта производителя |
| `0x80073D02`, `0x80073CF9` | установка прервана; освободите место на диске C: и повторите |

## Также в этой сборке

- Карта диска открывает настоящий корень диска, а не папку, откуда запущена
  программа, и показывает до 200 объектов на уровень.
- Частично удалённые папки показываются отдельно, а не считаются удалёнными
  целиком.

## Требования

- Windows 10 или 11, 64-бит
- Права администратора — для системных кешей, служб и точки восстановления

## Контрольная сумма

```
SHA-256: 9EC3FAFD232915EDF440D1A91D5F82EB5C690357E9D779FE7EFF3D5B047F77E5
```

```powershell
certutil -hashfile WinCleaner-Setup.exe SHA256
```

Автор: Winlein — https://t.me/Winlein

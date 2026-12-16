# WinCleaner 0.4.0

**English** · [Русский](#русский)

A system utility for Windows 10/11: cache cleanup on every disk, program removal
with leftover scanning, startup manager, reversible tweaks, app setup links and
a disk map.

## ⚠️ The installer is not code-signed

A code-signing certificate costs several hundred dollars a year, so the
installer is unsigned. Windows will show a blue screen when you run it:

> Windows protected your PC
> Unknown publisher

That does **not** mean the file contains a virus — Windows shows it for any
unsigned installer. To continue:

1. Click **More info**
2. Then **Run anyway**

If that warning puts you off, don't run it. That is a reasonable reaction, and
the source is open for you to read or build it yourself.

## Why this release exists

Two antivirus engines flagged 0.3.3. Neither name described anything in the
code — one was a generic machine-learning score, the other a .NET trojan family
in a native Rust binary — but the investigation turned up a real problem worth
fixing.

Earlier versions bundled third-party installers: 7-Zip, DDU, MSI Afterburner,
Autoruns and NVIDIA Profile Inspector. Five of those were signed by their
vendors. **Two were not** — 7-Zip and NVIDIA Inspector — and they came from a
folder of unknown origin. A repacked archiver with an added payload is one of
the oldest tricks there is, and nothing in the package let a user check.

So the bundle is gone.

## What changed in 0.4.0

- **No bundled third-party software.** The installer now contains only this
  application: the executable, the WebView2 loader and the icons. It shrank
  from 45 MB to about 6 MB.
- **The Install tab opens vendor pages instead.** 7-Zip, Autoruns, Process
  Explorer, DDU, NVIDIA Inspector, Afterburner, and the GPU driver pages — every
  link goes to the manufacturer's own site.
- **Process Explorer added** to the guide: it shows which process holds a file
  open, which explains most "this folder is in use" results from the cleaner.
- Vendor links now mention checking the digital signature before running
  anything downloaded from a third-party site.

## What was verified before publishing

- The bundled payload is empty: `src-tauri/resources/tools/` is no longer part
  of the build, and no command in the app launches a file from it.
- The app binary has no networking imports at all (`WinHttp`, `InternetOpen`,
  `WSAStartup`, `Socket`), no process-injection APIs, and a `.text` entropy of
  6.26 — packed malware is usually above 7.2.
- The installer's SHA-256 is published below; compare it after downloading.

## What cannot be verified

- The binary is not reproducible: building the same source twice does not give
  byte-identical output. Without that, "the installer matches the source" stays
  a claim, not a proof. Signing would not fix this either.
- No code-signing certificate, so SmartScreen still warns.

## Requirements

- Windows 10 or 11, 64-bit
- Administrator rights for system caches, services and restore points

## Checksum

```
SHA-256: 5E18E0B170930115DDE7A2A899F92DFE2E6FFB8A1AED84613468449B5F848B7B
```

Verify after downloading:

```powershell
certutil -hashfile WinCleaner-Setup.exe SHA256
```

Author: Winlein — https://t.me/Winlein

---

# Русский

Системная утилита для Windows 10/11: чистка кешей на всех дисках, удаление
программ с поиском остатков, управление автозагрузкой, обратимые твики, ссылки
на установку программ и карта диска.

## ⚠️ Установщик без цифровой подписи

Цифровой сертификат стоит несколько сотен долларов в год, поэтому установщик
не подписан. При запуске Windows покажет синий экран:

> Windows защитила ваш компьютер
> Неизвестный издатель

Это **не** значит, что в файле вирус — так Windows сообщает о любом
неподписанном установщике. Чтобы продолжить:

1. Нажмите «Подробнее»
2. Затем «Всё равно запустить»

Если такое предупреждение вас не устраивает — не запускайте. Это правильная
реакция. Исходный код открыт, его можно проверить и собрать самостоятельно.

## Зачем этот выпуск

Два антивируса пометили 0.3.3. Ни одно из названий не описывало код: первое —
общая оценка машинной модели, второе — семейство .NET-трояна в нативном
Rust-бинарнике. Но проверка вскрыла настоящую проблему, которую стоило убрать.

В прошлых версиях внутрь паковались установщики сторонних программ: 7-Zip, DDU,
MSI Afterburner, Autoruns и NVIDIA Profile Inspector. Пять из них подписаны
производителями. **Два — нет**: 7-Zip и NVIDIA Inspector, причём они пришли из
папки неизвестного происхождения. Перепакованный архиватор с добавленным
содержимым — один из самых старых способов подсунуть лишнее, и проверить пакет
было нечем.

Теперь этого нет.

## Что изменилось в 0.4.0

- **Внутри нет сторонних программ.** Установщик содержит только это
  приложение: исполняемый файл, загрузчик WebView2 и иконки. Размер упал
  с 45 МБ до примерно 6 МБ.
- **Вкладка «Установка» открывает страницы производителей.** 7-Zip, Autoruns,
  Process Explorer, DDU, NVIDIA Inspector, Afterburner и страницы драйверов
  видеокарт — каждая ссылка ведёт на официальный сайт.
- **Добавлен Process Explorer**: показывает, какой процесс держит файл. Это
  объясняет большинство результатов «папка занята» при чистке.
- В подсказках к ссылкам появилось напоминание проверять цифровую подпись
  перед запуском скачанного со сторонних сайтов.

## Что проверено перед публикацией

- Внутри пакета пусто: `src-tauri/resources/tools/` больше не входит в сборку,
  и ни одна команда в программе не запускает оттуда файл.
- В бинарнике нет сетевых импортов (`WinHttp`, `InternetOpen`, `WSAStartup`,
  `Socket`), нет функций инъекции в процессы, энтропия `.text` — 6.26
  (у упакованных вредоносов обычно выше 7.2).
- SHA-256 установщика опубликован ниже — сверьте его после скачивания.

## Что проверить нельзя

- Сборка не воспроизводимая: два прогона одного и того же кода дают разные
  байты. Без этого «установщик собран из этих исходников» остаётся заявлением,
  а не доказательством. Подпись этого тоже не решает.
- Сертификата нет, поэтому SmartScreen предупреждает.

## Требования

- Windows 10 или 11, 64-бит
- Права администратора — для системных кешей, служб и точки восстановления

## Контрольная сумма

```
SHA-256: 5E18E0B170930115DDE7A2A899F92DFE2E6FFB8A1AED84613468449B5F848B7B
```

Проверить после скачивания:

```powershell
certutil -hashfile WinCleaner-Setup.exe SHA256
```

Автор: Winlein — https://t.me/Winlein

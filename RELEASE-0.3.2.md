# WinCleaner 0.3.2

**English** · [Русский](#русский)

A system utility for Windows 10/11: cache cleanup on every disk, program removal
with leftover scanning, startup manager, reversible tweaks, app and driver
setup, disk map.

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
the source is open for you to read or build yourself.

## What's new in 0.3.2

- **Donation dialog removed.** The "Support the project" row and its crypto
  address window are gone, along with the QR code dependency. The app is
  simply free, with no support prompt anywhere in the interface.

## Still in from 0.3.0

- **Plain-text report export** — the Report button on the Cleanup tab writes a
  `.txt` with disks, found junk and applied tweaks. Nothing is deleted; the file
  describes the current state.
- **English documentation** — the README is English-first with a Russian
  version linked at the top.

## Requirements

- Windows 10 or 11, 64-bit
- Administrator rights for system caches, services and restore points

## Checksum

```
SHA-256: 97F5534115F44F64CB35465B14DABE85B1EF88ABDBDE0A47752054BE0C4436E3
```

Verify after downloading:

```powershell
certutil -hashfile WinCleaner-Setup.exe SHA256
```

Author: Winlein — https://t.me/Winlein

---

# Русский

Системная утилита для Windows 10/11: чистка кешей на всех дисках, удаление
программ с поиском остатков, управление автозагрузкой, обратимые твики,
установка программ и драйверов, карта диска.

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

## Что нового в 0.3.2

- **Окно донатов убрано.** Строки «Поддержать проект» и окна с крипто-адресами
  больше нет, зависимость для QR-кодов тоже удалена. Программа просто
  бесплатная, без каких-либо просьб о поддержке в интерфейсе.

## Осталось из 0.3.0

- **Текстовый отчёт** — кнопка «Отчёт» на вкладке «Чистка» сохраняет `.txt`
  с дисками, найденным мусором и изменениями настроек. Ничего не удаляет,
  только описывает состояние.
- **Английская документация** — README на английском, русская версия ссылкой.

## Требования

- Windows 10 или 11, 64-бит
- Права администратора — для системных кешей, служб и точки восстановления

## Контрольная сумма

```
SHA-256: 97F5534115F44F64CB35465B14DABE85B1EF88ABDBDE0A47752054BE0C4436E3
```

Проверить после скачивания:

```powershell
certutil -hashfile WinCleaner-Setup.exe SHA256
```

Автор: Winlein — https://t.me/Winlein

# WinCleaner 0.3.0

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

## What's new in 0.3.0

- **Plain-text report export** — the Report button on the Cleanup tab writes a
  `.txt` with disks, found junk and applied tweaks. Useful when someone else
  looks after the machine: nothing is deleted, the file just describes the state.
- **Donation dialog** — a "Support the project" row in About with the receiving
  address, a locally generated QR code and a copy button. The QR is rendered
  inside the app; no address ever travels through a third-party service.
- **English documentation** — the README is now English-first with a Russian
  version linked at the top.

## Fixed since 0.2.0

No functional fixes in this release; the safety work (delete-time path guards,
reversible deletion, startup backup collisions) shipped in 0.2.0.

## Requirements

- Windows 10 or 11, 64-bit
- Administrator rights for system caches, services and restore points

## Checksum

```
SHA-256: 958AEEC2F186EC089CDF83B7EF7D61A101A6E007BA5465DE37588D14A0444F44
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

## Что нового в 0.3.0

- **Текстовый отчёт** — кнопка «Отчёт» на вкладке «Чистка» сохраняет `.txt`
  с дисками, найденным мусором и изменениями настроек. Полезно, когда за
  компьютером смотрит кто-то другой: отчёт ничего не удаляет, только описывает
  состояние.
- **Окно донатов** — строка «Поддержать проект» в «О программе» с адресом,
  QR-кодом и кнопкой копирования. QR рисуется внутри приложения — адрес не
  уходит ни на какой сторонний сервис.
- **Английская документация** — README теперь на английском, русская версия
  ссылкой в шапке.

## Исправления с 0.2.0

Функциональных исправлений в этом выпуске нет — работа по безопасности
(проверка путей при удалении, обратимое удаление, коллизии резервных копий
автозагрузки) вошла в 0.2.0.

## Требования

- Windows 10 или 11, 64-бит
- Права администратора — для системных кешей, служб и точки восстановления

## Контрольная сумма

```
SHA-256: 958AEEC2F186EC089CDF83B7EF7D61A101A6E007BA5465DE37588D14A0444F44
```

Проверить после скачивания:

```powershell
certutil -hashfile WinCleaner-Setup.exe SHA256
```

Автор: Winlein — https://t.me/Winlein

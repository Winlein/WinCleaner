# WinCleaner 0.2.0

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

## What's new

- Settings tab: a list of paths that must never be deleted, with validation
- A Windows restore point in one click, before any tweak
- Selective rollback: revert only the tweaks you choose
- Update check against a manifest address you provide yourself
- Plain-text report export of the current system state
- Fixed: path protection bypass via `..`, irreversible deletes when the
  Recycle Bin refuses, backup collisions in the startup manager, install
  locations lost after the first scan

## Requirements

- Windows 10 or 11, 64-bit
- Administrator rights for system caches, services and restore points

## Checksum

```
SHA-256: F37AB20641FE3FB38ADDA6146724D7F7C5257BBCB4486B1C78D5DF2424A7ACFB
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

## Что нового

- Экран «Настройки»: список путей, которые нельзя удалять, с проверкой
- Точка восстановления Windows одной кнопкой перед твиками
- Выборочный откат: можно вернуть только нужные твики
- Проверка обновлений по адресу, который вы задаёте сами
- Экспорт текстового отчёта о состоянии компьютера
- Исправлено: обход защиты путей через `..`, невозвратные удаления при отказе
  корзины, коллизии резервных копий в автозагрузке, потерянные установщики
  после первого сканирования

## Требования

- Windows 10 или 11, 64-бит
- Права администратора — для системных кешей, служб и точки восстановления

## Контрольная сумма

```
SHA-256: F37AB20641FE3FB38ADDA6146724D7F7C5257BBCB4486B1C78D5DF2424A7ACFB
```

Проверить после скачивания:

```powershell
certutil -hashfile WinCleaner-Setup.exe SHA256
```

Автор: Winlein — https://t.me/Winlein

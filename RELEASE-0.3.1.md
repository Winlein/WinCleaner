# WinCleaner 0.3.1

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

## What's new in 0.3.1

- **USDT on TRON added** to the donation dialog. Two networks are now offered:
  BNB Smart Chain (BEP-20) and TRON (TRC-20). Each address is shown with its
  own QR code and a copy button.
- Both donation addresses are verified against their chain checksums at build
  time — a mistyped address cannot be published.

## What's new in 0.3.0

- **Plain-text report export** — the Report button on the Cleanup tab writes a
  `.txt` with disks, found junk and applied tweaks. Nothing is deleted; the file
  describes the current state.
- **Donation dialog** — a "Support the project" row in About. The QR is
  generated inside the app, so no address ever travels through a third-party
  service.
- **English documentation** — the README is English-first with a Russian
  version linked at the top.

## Requirements

- Windows 10 or 11, 64-bit
- Administrator rights for system caches, services and restore points

## Checksum

```
SHA-256: 48D7929EFF9942900914FF839E124DC0CD259E80ACAEC5BD8636A52104555553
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

## Что нового в 0.3.1

- **Добавлен USDT в сети TRON** в окно донатов. Теперь две сети: BNB Smart
  Chain (BEP-20) и TRON (TRC-20). У каждого адреса свой QR-код и кнопка
  копирования.
- Оба адреса сверены с контрольными суммами своих сетей — адрес с опечаткой
  не может попасть в релиз.

## Что нового в 0.3.0

- **Текстовый отчёт** — кнопка «Отчёт» на вкладке «Чистка» сохраняет `.txt`
  с дисками, найденным мусором и изменениями настроек. Ничего не удаляет,
  только описывает состояние.
- **Окно донатов** — строка «Поддержать проект» в «О программе». QR рисуется
  внутри приложения — адрес не уходит на сторонние сервисы.
- **Английская документация** — README на английском, русская версия ссылкой.

## Требования

- Windows 10 или 11, 64-бит
- Права администратора — для системных кешей, служб и точки восстановления

## Контрольная сумма

```
SHA-256: 48D7929EFF9942900914FF839E124DC0CD259E80ACAEC5BD8636A52104555553
```

Проверить после скачивания:

```powershell
certutil -hashfile WinCleaner-Setup.exe SHA256
```

Автор: Winlein — https://t.me/Winlein

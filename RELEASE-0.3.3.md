# WinCleaner 0.3.3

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
the source is open for you to read or build it yourself.

## Security fixes in 0.3.3

Three defects were found by an outside code review and confirmed against the
source. All are fixed here.

- **Reversible delete no longer falls back to permanent.** With "to Recycle Bin"
  selected, a volume without a bin (FAT32, exFAT, some removable media) used to
  be emptied for good with no warning. Such paths are now refused and reported
  separately, so the promise the UI makes actually holds.

- **Power tweaks are now undoable.** USB, PCIe and HDD power settings were
  written through `powercfg` without a journal entry, so "Revert" could not
  restore them — the button silently left those three changes in place. A new
  journal record type stores the previous value and restores it. Verified by
  applying the tweak, reverting, and reading the setting back from Windows.

- **Cleanup no longer grabs hidden items.** With a disk or search filter active,
  the cleanup used to submit every ticked item from every disk. It now acts only
  on what is on screen, and the counters above are computed from the same set.

## What could not be verified

The "no Recycle Bin" refusal was tested by calling the guard directly (a
drive letter and a network path both report no bin; a normal NTFS drive reports
one and deletes correctly). No FAT32 or exFAT volume was available, so the
full path — a real file on a bin-less volume being refused — has not been
exercised end to end. Behaviour is guarded by the same check, but this is
stated plainly rather than claimed as fully tested.

## What was already here

- Text report export (Cleanup tab → Report)
- Restore point in one click, before any tweak
- Selective rollback, per tweak
- Settings tab with a validated exception list
- English-first documentation with a Russian version

## Requirements

- Windows 10 or 11, 64-bit
- Administrator rights for system caches, services and restore points

## Checksum

```
SHA-256: 8A7DDE34E9A2AE3DBCEDE582290403A7ED8A6B61778619463CC6021DC77B1914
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

## Исправления безопасности в 0.3.3

Три дефекта нашлись при внешней проверке кода и подтвердились по исходникам.
Все исправлены здесь.

- **Обратимое удаление больше не превращается в безвозвратное.** При выбранной
  опции «В корзину» том без корзины (FAT32, exFAT, часть съёмных носителей)
  раньше очищался навсегда без предупреждения. Теперь такие пути отклоняются
  и показываются отдельной строкой — обещание интерфейса действительно
  выполняется.

- **Твики питания теперь откатываются.** Настройки USB, PCIe и сна HDD
  писались через `powercfg` без записи в журнал, поэтому откат не мог их
  вернуть — кнопка молча оставляла эти три изменения в силе. Добавлен новый
  тип записи журнала: он хранит прежнее значение и восстанавливает его.
  Проверено на живой системе: твик применён, откатан, значение перечитано
  из Windows и совпало с исходным.

- **Чистка больше не захватывает скрытое фильтром.** При активном фильтре по
  диску или поиске удалялись все отмеченные элементы со всех дисков. Теперь
  действие касается только того, что видно на экране, и счётчики сверху
  считаются по тому же набору.

## Что проверить не удалось

Отказ при отсутствии корзины проверен прямым вызовом проверки: буква диска и
сетевой путь дают «корзины нет», обычный том NTFS — «есть» и удаляет
корректно. Тома FAT32 или exFAT на машине не оказалось, поэтому весь путь
целиком — реальный файл на томе без корзины отклоняется — не прогонялся.
Поведение закрыто той же проверкой, но это сказано прямо, а не выдано за
полностью протестированное.

## Что было и раньше

- Текстовый отчёт (вкладка «Чистка» → «Отчёт»)
- Точка восстановления одной кнопкой перед твиками
- Выборочный откат, по одному твику
- «Настройки» с проверяемым списком исключений
- Документация: английская основная, русская отдельно

## Требования

- Windows 10 или 11, 64-бит
- Права администратора — для системных кешей, служб и точки восстановления

## Контрольная сумма

```
SHA-256: 8A7DDE34E9A2AE3DBCEDE582290403A7ED8A6B61778619463CC6021DC77B1914
```

Проверить после скачивания:

```powershell
certutil -hashfile WinCleaner-Setup.exe SHA256
```

Автор: Winlein — https://t.me/Winlein

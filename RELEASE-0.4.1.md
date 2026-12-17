# WinCleaner 0.4.1

**English** · [Русский](#русский)

## ⚠️ The installer is not code-signed

Windows will show "Windows protected your PC / Unknown publisher" on first run.
That appears for any unsigned installer. To continue: **More info** → **Run
anyway**. The source is here if you prefer to build it yourself.

## Fixed: the disk map hid most of the disk

Reported as "the disk map does not show what is really there". Measured against
a plain recursive walk before changing anything:

```
C:\Windows       map 32.72 GB   real 32.72 GB    100.0%
C:\Program Files map  8.71 GB   real  8.72 GB     99.9%
```

The sizes were right. The **list** was wrong:

- it showed the 60 largest entries per folder — `C:\Windows` has 116, so more
  than half were invisible;
- it pre-scanned exactly two levels and stopped. Opening a folder on the third
  level showed an empty list, while the folder really had dozens of items.
  `AppData\Local` showed nothing, though it holds 38 entries.

Now every folder is read when you open it, up to 200 entries per level, and the
header shows how many entries exist in total. Sizes are also no longer capped at
12 levels deep, which used to undercount deep profile folders.

## Fixed: "the files are still there after cleaning"

Deletion itself worked — verified on real paths from the scan:

```
Edge · Default · Code Cache           302 MB → removed, gone
Edge · Service Worker/CacheStorage    108 MB → removed, gone
```

The problem was the report. When a folder was **partly** deleted — some files
removed, others held open by a running browser — the code counted it as fully
removed and stayed silent. The rescan then brought the folder back with nearly
the same size, so it looked like nothing had happened.

Partly deleted folders are now counted separately and named in the result line:
how many were partially cleared and why the rest stays. They also stay in the
list, because they really are still there.

## What was not changed

- Deleting a path is still refused for protected locations, drive roots, paths
  containing `..`, and volumes without a Recycle Bin when that option is on.
- No third-party software is bundled (since 0.4.0).

## Requirements

- Windows 10 or 11, 64-bit
- Administrator rights for system caches, services and restore points

## Checksum

```
SHA-256: BFB13332B5F9DEFFF1582280E3C15EA2C510CA1348D49C4F5FD77ACE33083E24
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
продолжить: **Подробнее** → **Всё равно запустить**. Исходный код открыт, если
хотите собрать сами.

## Исправлено: карта диска скрывала большую часть диска

Жалоба была «карта диска не показывает то, что реально есть». Перед правкой
сравнил с обычным рекурсивным обходом:

```
C:\Windows       карта 32,72 ГБ   реально 32,72 ГБ    100,0%
C:\Program Files карта  8,71 ГБ   реально  8,72 ГБ     99,9%
```

Размеры считались верно. Неверен был **список**:

- показывались 60 самых крупных объектов на папку — в `C:\Windows` их 116,
  то есть больше половины было не видно;
- дерево просчитывалось ровно на два уровня и останавливалось. Папка на
  третьем уровне открывалась пустой, хотя в ней десятки объектов.
  `AppData\Local` показывался пустым, а в нём 38 записей.

Теперь содержимое каждой папки читается в момент открытия, до 200 объектов на
уровень, а в заголовке видно, сколько всего объектов в папке. Ограничение
глубины в 12 уровней при подсчёте размера тоже убрано — из-за него глубокие
папки профиля недосчитывались.

## Исправлено: «после очистки файлы остаются»

Само удаление работало — проверено на реальных путях из сканирования:

```
Edge · Default · Code Cache           302 МБ → удалено, исчезло
Edge · Service Worker/CacheStorage    108 МБ → удалено, исчезло
```

Проблема была в отчёте. Если папка удалялась **частично** — часть файлов
стерлась, а часть держит запущенный браузер — код считал её удалённой
полностью и молчал. При повторном сканировании папка возвращалась с почти тем
же размером, и выглядело это так, будто ничего не произошло.

Теперь частично удалённые папки считаются отдельно и называются в строке
результата: сколько очищено не полностью и почему остальное осталось. В списке
они тоже остаются — потому что действительно ещё есть.

## Что не менялось

- Удаление по-прежнему отклоняется для защищённых мест, корней дисков, путей
  с `..` и для томов без корзины, когда эта опция включена.
- Сторонние программы внутри не поставляются (с 0.4.0).

## Требования

- Windows 10 или 11, 64-бит
- Права администратора — для системных кешей, служб и точки восстановления

## Контрольная сумма

```
SHA-256: BFB13332B5F9DEFFF1582280E3C15EA2C510CA1348D49C4F5FD77ACE33083E24
```

```powershell
certutil -hashfile WinCleaner-Setup.exe SHA256
```

Автор: Winlein — https://t.me/Winlein

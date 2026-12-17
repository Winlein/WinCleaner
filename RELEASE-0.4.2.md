# WinCleaner 0.4.2

**English** · [Русский](#русский)

## ⚠️ The installer is not code-signed

Windows will show "Windows protected your PC / Unknown publisher" on first run.
That appears for any unsigned installer. To continue: **More info** → **Run
anyway**. The source is here if you prefer to build it yourself.

## Fixed: the disk map showed the wrong folder

Reported as "clicking a folder in the disk map opens Documents, and drive D is
not scanned — it only shows the WinCleaner folder". Both symptoms came from one
mistake.

In Windows, a bare drive letter is **not** the drive root. `D:` means "the
current directory on drive D", which for a GUI application is wherever the
process happens to start. Measured before the fix:

```
tree(D:)   path="D:"    children=6   first=["target","resources","icons","gen"]
tree(D:\)  path="D:\"   children=14  first=["Steam","games","pagefile.sys","Tools"]
```

So the disk map was listing the project's own source folder and calling it drive
D. The same ambiguity is why `explorer.exe D:` opens Documents instead of the
drive.

Drive letters are now expanded to a real root (`D:` → `D:\`) before scanning and
before opening Explorer. Verified after the change:

```
tree(C:)  -> C:\   21 entries  (Windows, Users, Program Files...)
tree(D:)  -> D:\   14 entries  (Steam, games, pagefile.sys, Tools...)
tree(E:)  -> E:\   14 entries
tree(F:)  -> F:\    8 entries
no project folders leak into any drive listing
```

## Also in this build

- The disk map header shows how many entries a folder really has (`60 of 116`)
  instead of silently hiding the rest.
- Partly deleted folders are counted separately: the result line says how many
  were only partly cleared because a running program held some files.

## Requirements

- Windows 10 or 11, 64-bit
- Administrator rights for system caches, services and restore points

## Checksum

```
SHA-256: <CHECKSUM>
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

## Исправлено: карта диска показывала не ту папку

Жалоба была: «при нажатии на папку в карте дисков открываются Документы, а диск
D не сканируется — там только папка WinCleaner». Оба симптома от одной ошибки.

В Windows одна буква диска — это **не** корень диска. `D:` означает «текущий
каталог на диске D», а для программы с окном это та папка, откуда она
запустилась. Замер до правки:

```
tree(D:)   path="D:"    children=6   first=["target","resources","icons","gen"]
tree(D:\)  path="D:\"   children=14  first=["Steam","games","pagefile.sys","Tools"]
```

То есть карта показывала исходники самого проекта и называла это диском D. По той
же причине `explorer.exe D:` открывал Документы вместо диска.

Теперь буква диска разворачивается в настоящий корень (`D:` → `D:\`) и перед
сканированием, и перед открытием в проводнике. Проверено после правки:

```
tree(C:)  -> C:\   21 запись  (Windows, Users, Program Files...)
tree(D:)  -> D:\   14 записей (Steam, games, pagefile.sys, Tools...)
tree(E:)  -> E:\   14 записей
tree(F:)  -> F:\    8 записей
папки проекта больше нигде не появляются
```

## Также в этой сборке

- В заголовке карты видно, сколько объектов в папке на самом деле (`60 из 116`),
  а не молча скрытая часть.
- Частично удалённые папки считаются отдельно: в строке результата написано,
  сколько очищено не полностью, потому что часть файлов держит запущенная
  программа.

## Требования

- Windows 10 или 11, 64-бит
- Права администратора — для системных кешей, служб и точки восстановления

## Контрольная сумма

```
SHA-256: <CHECKSUM>
```

```powershell
certutil -hashfile WinCleaner-Setup.exe SHA256
```

Автор: Winlein — https://t.me/Winlein

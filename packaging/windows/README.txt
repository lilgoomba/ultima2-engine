Ultima II engine - portable Windows build (x86-64)
==================================================

No installer and no administrator rights are needed.

1. Extract this ZIP anywhere you can write to (Desktop, Documents, a USB stick).
   Do not run it from inside the ZIP, and avoid C:\Program Files.
2. Copy the files of YOUR OWN copy of Ultima II (the MS-DOS release, from the
   Ultima 1-3 CD-ROM or GOG.com) into the ULTIMA2 folder here: ULTIMAII.EXE,
   EGATILES and CGATILES, the MAPX/MAPG, MON, TLK and PIC files, and the rest.
   No game files are included in this download.
3. Double-click ultima2-engine.exe.

What the engine writes stays in this folder:
  config.toml      options chosen in the F1 menu
  screenshots\     F12 pictures
  ULTIMA2\PLAYER.U2\  your character and worlds (Q saves outdoors), and the
                   F1 save slots beside it. As in the original, the game's own
                   files in ULTIMA2 are only ever read, never overwritten.
To move or back up your game, move or copy the whole folder.
Deleting portable.txt makes the program use the normal per-user folders instead
(a config file needs HOME or XDG_CONFIG_HOME to be set on Windows).

F1 opens the options; PLAYING.md explains the keys and every option.
If the game files are missing, a window lists the folders searched.

Windows may warn that the program is from an unknown publisher, because it is
not code-signed. Choose "More info" and "Run anyway" if you trust this copy.

Licence: GPL-3.0-or-later (LICENSE.txt). The enhanced art, sounds and music
are original works credited in CREDITS.txt; third-party notices are in
THIRD_PARTY.md. Ultima is a trademark of its owners; this project is not
affiliated with them.

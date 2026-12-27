# State of the rewrite

Rustly does everything that Lively Wallpaper 2.2.1.0 does, and is
[released](https://github.com/New-President/Rustly/releases/latest). [PARITY.md](PARITY.md) lists each behaviour with
its check. Only Windows 7 was dropped.

## Known limits

- Windows 10 version 1903 or later, 64-bit x86 only.
- Web wallpapers need Microsoft's WebView2. Setup installs it where it is missing.
- The gallery is empty, as in the original: the name of its server no longer exists (checked on 2026-12-22). The tests
  use a server of their own.
- Taskbar themes work only below Windows build 22621.1343, as in the original.
- Depth wallpapers are calculated on the processor. The graphics card gave results that differ too much from the original's.
- The two VLC players are offered only while a VLC is in the folder `plugins/vlc`, as in the original's releases.
- Only upstream's publisher can sign an MSIX package that updates the app of the Microsoft Store.
- Touch and pen were never tried on a real screen.

## Speed

The goal was to be at least 90 % better than the original in every measured value ([RESULTS.md](../bench/RESULTS.md)).

- **Reached:** processor, memory and wake-ups while idle (98–99 %) and with a picture wallpaper (93–99 %); processor
  and wake-ups while paused (96–98 %); start (98 %), opening the interface (92–94 %), commands (93 %); the size of the
  installer (93 %), installed files (90 %) and app data (94 %).
- **Nearly reached (89–90 %):** the memory of a playing video (89.6 %), commit of a paused video (89.7 %), and
  importing a picture (88.8 %).
- **Not reached:** a playing video (34 to 80 %, with GPU down from 31.5 % to 12.8 % — 59.3 % better) and switching to
  one (78.5 %); web wallpapers while they play (7 % less processor time, 47 % less memory), where WebView2 alone is above
  the limit; the numbers of threads, handles and processes.
- **Power:** with a paused web wallpaper the PC drew 24 W with the rewrite versus 43 W with the original. While a web
  wallpaper plays (41 W vs 41 W) or a video plays (43 W vs 44 W), the difference stays inside the run-to-run noise of
  the whole PC.

## Ideas for later

- Start more carefully after the graphics driver has crashed several times
- A fade between wallpapers that can be turned off
- A gallery of its own

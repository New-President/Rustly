Rustly Wallpaper is a fork of Lively Wallpaper, rewritten in Rust. It does everything that version 2.2.1.0 of the original does, starts in
0.04 seconds instead of 2.5, and takes up less than 1 MiB of memory while idle.

**Install:** download `rustly_installer.exe` below and run it. You need Windows 10 version 1903 or later, 64-bit.
The installer is not signed, so Windows may warn you: choose *More info*, then *Run anyway*.

- An installed original from GitHub is replaced. Your wallpapers and settings stay.
- The Microsoft Store version is a separate app. Close it and turn off its start with Windows before you use this one.

**New in 3.1.5**

- **Restored high-quality video scaling:** restored Lanczos/Keys scaling filters in `lively-player-media` whenever video frames are resized, keeping the single-pass fast path only for 1:1 unscaled frames so visual quality is never traded for speed.
- **Multi-monitor shared player & screenshot fixes:** fixed partial-close routing in `lively-core` so closing one duplicated wallpaper or disconnecting a display forwards the per-output close command instead of terminating the shared native player; fixed secondary-monitor CLI screenshot reply routing to key on the active actor ID.
- **Update & channel-switch reliability:** coalesced overlapping identical release-channel switches to prevent duplicate installer launches, cancelled superseded switches to another channel, wired cancellation directly into active HTTP downloads, and fixed the update-cleanup test directory check.
- **Thumbnail cache & benchmark verification:** added bounded LRU/mtime eviction (256 files / 64 MiB) to the UI thumbnail disk cache, tightened steady-state video working-set and picture-benchmark visibility checks, and regenerated the 6-sandbox benchmark results on the actual 3.1.5 build.

**New in 3.1.4**

- **Faster video playback and lower GPU usage:** switched unadjusted video scaling to a single-pass bilinear filter path in `lively-player-media`, skipping redundant colour/filter buffer uploads and RNG updates when defaults are unchanged. Playing video GPU dropped from 16.6% to 12.8% (59.3% less than original), video memory dropped to 55.3 MiB (71.7% better), playing video CPU dropped to 0.204% (67.0% better), and committed memory dropped to 43.9 MiB (70.5% better).
- **Lower idle and background overhead:** reduced steady-state threads, handles, wake-ups, and working set across core, desktop, and UI workers. Idle CPU is now 0.001% (99.1% better), idle memory is 0.5 MiB (98.2% better), idle wake-ups are 0.1/s (98.6% better), and idle threads/handles dropped to 7 and 192.
- **Faster picture import and UI startup:** skipped redundant WIC scaling when images already fit thumbnail bounds, encoded directly from BGRA with buffered flushing, and bypassed random-wallpaper shuffling on direct `set_path` lookups. Opening the interface dropped to 0.09 s (94.3% better) and importing a picture dropped to 0.029 s (88.8% better).
- **Video startup and clock robustness:** cached QPC frequency once, eliminated per-wait heap allocations in `clock.rs`, guarded empty handle waits and `WAIT_FAILED` / timeout clamping, trimmed swapchain sync calls when unchanged, and returned unused memory after video startup.

**New in 3.1.3**

- Fixed switching the Updates page release channel to Beta: opt-in beta channel state now persists across restarts and reflects immediately in the UI, version badge, and changelog, without redundantly reinstalling when both channels share the current release.
- Redesigned the Updates page changelog with generous padding, Fluent release cards, Latest/Beta badges, refined typography, and custom scrollbars in both dark and light themes.
- Clicking **Check for update** now transitions the button into a loading spinner while checking, then switches to **Install update** if an update is available or returns to **Check for update** if up to date.
- Updated the About page to credit New-President for Rustly Wallpaper alongside Dani John (rocksdanister) as the original creator of Lively Wallpaper.

**New compared to the original**

- A redesigned interface with a search box in the top bar and all settings in one place
- All twelve official wallpapers. Nine of them are downloaded only when you want them.
- In the duplicate layout, only the screen that is covered pauses
- 14 MiB to download instead of 208

**Good to know**

- The online gallery is empty, because the server of the original no longer answers.
- Taskbar themes work only below Windows build 22621.1343, as in the original.
- Touch and pen were not tested on a real screen.

All measurements, also the ones that are not better, are in
[RESULTS.md](https://github.com/New-President/Rustly/blob/lively-rs/bench/RESULTS.md).

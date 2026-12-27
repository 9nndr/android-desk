# android-desk, OpenGL fix — state at 2026-12-27 15:55 EET

## Delivered to main
Two zips on the owner's Google Drive (private, unshared), their v0.10.0 Windows portable
plus Mesa llvmpipe so it opens on Intel HD Graphics 2000:
- AndroidDesk-part1.zip (12.9 MB) https://drive.google.com/file/d/1qD3Y1jz0tTFQMJVO-5vV5v1yZed_xk4k/view
- AndroidDesk-part2-gallium.zip (22.9 MB) https://drive.google.com/file/d/18WehU3PTAE-yQLBt-dIC--j3_NLzMcLZ/view
Contents: their exe + scrcpy 3.3.4 + adb + companion APK, Mesa x64 opengl32.dll and
libgallium_wgl.dll, empty android-desk.exe.local, start.bat (GALLIUM_DRIVER=llvmpipe),
Arabic readme. Split only because Drive refuses files over 26.2 MB.
NOT verified on Windows: no Windows machine or emulator in this environment.

## Source fix ready to build (this tree)
- vendor/eframe-0.36.0: eframe 0.36 with the third context attempt eframe 0.38 added
  (compatibility profile, no minimum version) -> opens on an OpenGL 3.1 driver with no
  software OpenGL at all. Root Cargo.toml patches crates-io to it.
- src/main.rs: preloads a bundled opengl32.dll by absolute path; on startup failure writes
  android-desk-error.txt beside the exe and shows an Arabic message box instead of exiting
  silently (the original died with no window, no dialog, no console).
- .github/workflows/win-fix.yml: builds on windows-latest, bundles scrcpy + Mesa, then runs
  the app with MESA_GL_VERSION_OVERRIDE=3.1 and fails unless the process is alive with a
  window after 20s; uploads the zip and a screenshot.
Not compiled anywhere yet: no Rust toolchain here and no Windows. Needs one CI run.

## Blocker
Cannot push or create repos: the GitHub tools in this task are read-only, the tools-box git
has no HTTPS remote, and probing for a credential is blocked by policy. Publishing needs a
repo from main.

## Root cause (evidence)
eframe 0.36 tries OpenGL 3.3 core, then GLES; no compatibility-profile attempt. Intel HD
Graphics 2000 (i5-2400) tops out at OpenGL 3.1. Context creation fails, eframe returns an
error, the program is a Windows GUI binary with no dialog, so it exits with nothing on
screen. eframe 0.38 added the third attempt with a comment naming exactly this case.

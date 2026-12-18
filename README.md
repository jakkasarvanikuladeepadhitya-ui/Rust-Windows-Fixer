<div align="center">

# ⚡🛠️ Rust Windows Fixer

**A fast, standalone, single-file Windows 10/11 system repair, optimization & app-update GUI built in pure Rust.**

[![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011-0078D6?style=for-the-badge&logo=windows&logoColor=white)](https://www.microsoft.com/windows)
[![Language](https://img.shields.io/badge/Built%20with-Rust-DEA584?style=for-the-badge&logo=rust&logoColor=black)](https://www.rust-lang.org/)
[![Dependencies](https://img.shields.io/badge/External%20Crates-0-2EE66B?style=for-the-badge)](Cargo.toml)
[![Version](https://img.shields.io/badge/Version-9.0.0-19E3E3?style=for-the-badge)](#)
[![License](https://img.shields.io/badge/License-MIT-FFD23F?style=for-the-badge)](#-license)

No Python • No PowerShell script drops • No external DLLs • Just one standalone `RustWindowsFixer.exe`

</div>

---

## ✨ Key Features

| Icon | Feature | Description |
| :---: | :--- | :--- |
| 🖥️ | **Colorful Live Console** | Built-in syntax-colored terminal output: timestamps (`#5b6570`), headers & info (`aqua`), steps (`blue`), success (`green`), warnings (`yellow`), errors (`red`), and dimmed tool logs. |
| 📊 | **Animated Progress Bar** | 3-stop gradient fill (blue → aqua → green), moving diagonal stripes, glossy highlight, leading-edge glow, indeterminate scanner sweep, pipeline step ticks, elapsed time & live ETA. |
| 📈 | **7 Live Telemetry Tiles** | Real-time OS Version, System Uptime, CPU sparkline, RAM sparkline, Drive `C:` Free bar, Disk SMART status, and Temp Junk size. |
| 🛡️ | **Plain-English Prompts** | Every action explains what will happen, why it is safe, and offers an optional **System Restore point** checkbox before running. |
| 🧰 | **26 Safe Repair Tools** | Organized across 6 clear categories with risk badges (`LOW RISK`, `ASK FIRST`, `READ-ONLY`). |
| ⚡ | **2 One-Click Pipelines** | Run **Quick Tune-Up** or **Deep Repair** behind a single permission dialog. |
| 📦 | **Built-in Winget Pro** | Scans outdated apps and lets you update selectively (`1, 3, 5`, `1-4`, `all`, `all -2`). |
| 🚀 | **Fully Standalone `.exe`** | Links only built-in Windows DLLs (`kernel32`, `user32`, `gdi32`, `shell32`, `comdlg32`, `dwmapi`, `gdiplus`). Move the `.exe` anywhere and delete the build folder safely. |

---

## 🎨 Color-Coded Terminal Legend

| Tag | Color | Meaning |
| :--- | :---: | :--- |
| `HEAD` / `INFO` | ![#19e3e3](https://img.shields.io/badge/-%2319e3e3-19e3e3?style=flat-square) Aqua | Section headers & general status |
| `STEP` | ![#6db0ff](https://img.shields.io/badge/-%236db0ff-6db0ff?style=flat-square) Blue | Active step currently executing (`➤`) |
| `OK` | ![#2ee66b](https://img.shields.io/badge/-%232ee66b-2ee66b?style=flat-square) Green | Completed successfully (`✔`) |
| `WARN` | ![#ffd23f](https://img.shields.io/badge/-%23ffd23f-ffd23f?style=flat-square) Yellow | Caution, skipped items, or reboot reminder (`⚠`) |
| `ERR` | ![#ff4d4d](https://img.shields.io/badge/-%23ff4d4d-ff4d4d?style=flat-square) Red | Failed command or missing admin rights (`✖`) |
| `DIM` | ![#9aa5b1](https://img.shields.io/badge/-%239aa5b1-9aa5b1?style=flat-square) Gray | Raw command output details |

---

## 🧰 Included Tools (26 Total)

### ⚡ One-Click Pipelines
| Pipeline | Included Steps | Risk |
| :--- | :--- | :---: |
| **⚡ Quick Tune-Up** | Deep Temp Cleaner + Quick Internet Fix + Clock Sync | ![Low](https://img.shields.io/badge/-LOW%20RISK-2ee66b?style=flat-square) |
| **⚙️ Deep Repair** | DISM + SFC + Disk SMART/CHKDSK + Component Store Cleanup | ![Ask](https://img.shields.io/badge/-ASK%20FIRST-ffd23f?style=flat-square) |

### 🧹 Cleanup & Speed
| # | Tool | What It Does | Risk |
| :-: | :--- | :--- | :---: |
| 1 | **Deep Temp, Cache & Lag Cleaner** | Clears whitelisted Temp folders (files < 1 hr skipped), WER dumps & flushes DNS | `LOW RISK` |
| 2 | **Component Store Cleanup (WinSxS)** | Runs `DISM /AnalyzeComponentStore` + `/StartComponentCleanup` | `LOW RISK` |
| 3 | **Font Cache Rebuild** | Stops `FontCache` services, clears `*.dat` caches & restarts | `LOW RISK` |
| 4 | **Explorer, Icon & Thumbnail Cache Fixer** | Clears icon/thumbnail caches and restarts `explorer.exe` | `LOW RISK` |
| 5 | **Windows Search Index Rebuild** | Rebuilds the Windows Search lookup database | `ASK FIRST` |

### 🔧 System Repair
| # | Tool | What It Does | Risk |
| :-: | :--- | :--- | :---: |
| 6 | **Full System File Repair (DISM + SFC)** | Recommended 2-step `RestoreHealth` + `sfc /scannow` | `LOW RISK` |
| 7 | **DISM Image Repair only** | Repairs the Windows component store | `LOW RISK` |
| 8 | **SFC System File Check only** | Scans and repairs protected system files | `LOW RISK` |
| 9 | **Disk Health (SMART) + Online Disk Scan** | Queries drive health and runs read-only `chkdsk C: /scan` | `LOW RISK` |
| 10 | **WMI Repository Check** | Read-only `winmgmt /verifyrepository` | `READ-ONLY` |
| 11 | **Fix Start Menu, Search & Settings App** | Re-registers core Windows shell AppX manifests | `ASK FIRST` |

### 🌐 Network & Internet
| # | Tool | What It Does | Risk |
| :-: | :--- | :--- | :---: |
| 12 | **Quick Internet Fix** | DNS flush, re-register, ping test (`1.1.1.1`, `8.8.8.8`) & DNS lookup | `LOW RISK` |
| 13 | **Full Network Reset** | DNS, Winsock, TCP/IP stack, ARP cache reset & ping test | `ASK FIRST` |
| 14 | **Proxy Check & Reset (WinHTTP)** | Shows current proxy and resets WinHTTP proxy | `ASK FIRST` |
| 15 | **Fix Windows Clock / Time Sync** | Starts `w32time` and forces clock sync | `LOW RISK` |

### 🔄 Windows Update & Apps
| # | Tool | What It Does | Risk |
| :-: | :--- | :--- | :---: |
| 16 | **Windows Update Stuck / Error Fixer** | Stops update services, clears `SoftwareDistribution\Download` & restarts | `LOW RISK` |
| 17 | **Microsoft Store & UWP App Repair** | Runs `wsreset.exe -i` and re-registers Store packages | `ASK FIRST` |
| 18 | **Winget Pro** | Interactive outdated app update manager | `LOW RISK` |

### 🖨️ Devices & Services
| # | Tool | What It Does | Risk |
| :-: | :--- | :--- | :---: |
| 19 | **Printer Spooler & Stuck Queue Fixer** | Stops `Spooler`, deletes jammed `*.SHD` / `*.SPL` jobs & restarts | `LOW RISK` |
| 20 | **Fix No Sound** | Restarts `Audiosrv` and `AudioEndpointBuilder` | `LOW RISK` |
| 21 | **Fix Bluetooth** | Restarts `bthserv` | `LOW RISK` |
| 22 | **Security: Defender Update + Quick Scan** | Updates Defender signatures and runs a Quick Scan | `LOW RISK` |
| 23 | **Restore Default Power Plans** | Exports `.pow` backups to Desktop, then restores defaults | `ASK FIRST` |

### 🔍 Diagnostics & Safety
| # | Tool | What It Does | Risk |
| :-: | :--- | :--- | :---: |
| 24 | **Recent Critical Errors Report** | Read-only summary of Critical/Error events (last 3 days) | `READ-ONLY` |
| 25 | **Windows Memory Diagnostic** | Launches `mdsched.exe` | `READ-ONLY` |
| 26 | **Create System Restore Point** | Creates a rollback point named `RustWindowsFixer` | `LOW RISK` |

---

## 🛡️ Safety Model

- ✅ **Never deletes personal files** (`Documents`, `Pictures`, `Desktop`, `Downloads`, etc.)
- ✅ **Never formats drives** or **edits the Windows Registry**
- ✅ **Strict folder whitelist (`SafeCleaner`)** — only touches temp/cache paths, skips symlinks/junctions, and skips Temp files newer than 1 hour
- ✅ **Non-blocking cancellation** — **CANCEL RUNNING TASK** safely stops the active child process tree via `taskkill /F /T`
- ✅ **No forced restarts** — always asks first (`shutdown /a` cancels any scheduled reboot)

---

## 🚀 Quick Start (Build & Run)

### Option 1: Build with Cargo *(Recommended)*
Place `rust_windows_fixer.rs` and `Cargo.toml` in the same folder, open PowerShell there, and run:

```powershell
cargo build --release
.\target\release\RustWindowsFixer.exe
```

### Option 2: Direct `rustc` Build *(Single File)*
```powershell
rustc --edition=2021 -C opt-level=3 -C lto=thin rust_windows_fixer.rs -o RustWindowsFixer.exe
.\RustWindowsFixer.exe
```

> 💡 **Portable `.exe`:** After building, you can move `RustWindowsFixer.exe` anywhere and safely delete the source/`target` folder with no errors.

---

## ⌨️ Useful Commands & Shortcuts

| Action | Command / Shortcut |
| :--- | :--- |
| Build release binary | `cargo build --release` |
| Run app | `.\target\release\RustWindowsFixer.exe` |
| Refresh telemetry | `F5` *(or click **⟳ Refresh**)* |
| Close overlay / cancel prompt | `Esc` |
| Cancel scheduled 60s reboot | `shutdown /a` |
| Winget selection examples | `1, 3, 5` · `1-4` · `all` · `all -2` |

---

## 🩹 Common Fixes & Troubleshooting

| Issue | Cause | Solution |
| :--- | :--- | :--- |
| ⚠️ `dangling_pointers_from_temporaries` (`lpstrDefExt`) | Inline `to_wide("txt").as_ptr()` dropped early inside `OPENFILENAMEW` | **Fixed** — bound `let ext = to_wide("txt");` before constructing `OPENFILENAMEW` |
| ❌ `error[E0502]` in `paint_winget()` | Immutable borrow of `self.wg_items` while calling mutable `self.fill(...)` | **Fixed** — switched to index-based loop (`for vi in si..end_i`) |
| ⚠️ `warning: unused import: OpenOptions` | Unused import from an earlier revision | **Fixed** — removed (`use std::fs::{self, File};`) |
| 🔒 App opens in `VIEW-ONLY` mode | Windows UAC Administrator prompt was declined | Close app, relaunch, and click **Yes** on the UAC prompt |
| 📦 `winget not found` | Microsoft **App Installer** is missing/outdated | Install/update **App Installer** from the Microsoft Store, then click **Refresh** |
| ⏳ DISM appears stuck at `20%` or `62%` | Normal Windows servicing behavior | Stay online and wait, or click **■ CANCEL RUNNING TASK** |

---

## 💻 Requirements

- **OS:** Windows 10 or Windows 11 (64-bit)
- **To run `.exe`:** Nothing extra required
- **To compile from source:** Rust toolchain (`rustc` / `cargo`)

---

## 📄 License

Distributed under the **MIT License**.

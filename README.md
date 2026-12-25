# ⚒ LocalForge Toolbox (v1.0.0)

**LocalForge Toolbox** is a fast, **100% local**, open-source desktop application written in Rust (embedded SQLite database, zero mandatory cloud, zero subscriptions). It bundles **10 everyday productivity tools** accessible through both a modern **graphical user interface (`eframe`/`egui`)** and a **command-line interface (`clap`)**.

---

## Included Tools

1. **Trial Guard** — Track free trials and subscriptions (monthly/yearly cost totals, 7-day expiration alerts, one-click cancellation URL copy).
2. **Zero-Fluff Recipe Extractor** — Extract recipes via JSON-LD (`@type: Recipe`) with HTML/plain-text paste fallback, search by ingredient, and export clean Markdown (`.md`).
3. **Bank Statement CSV Cleaner & Categorizer** — Smart auto-detection of delimiters (`;`, `,`, `\t`), UTF-8/Windows-1252 encodings, decimal commas, and single `Amount` or split `Debit`/`Credit` columns, with customizable rules and cleaned CSV export.
4. **AI Chat Vault** — Archive AI conversations (paste Markdown or import ChatGPT/Claude JSON exports) with instant full-text search powered by **SQLite FTS5**.
5. **Any-Site Price Watcher** — Track product prices by URL (CSS selector, metadata, or currency regex `€`/`$`), background threaded checks, manual HTML/price paste fallback, price history, and target-price alerts.
6. **Anti-Time-Blindness Planner** — Automatic daily time-blocking respecting task dependencies, an incompressible buffer (20% default), and a built-in Focus timer.
7. **Home / Car / Gear Maintenance Logbook** — Manage assets, log service history, automatically compute next due dates, and track total maintenance costs.
8. **CV Version & Job Application Tracker** — Track applications and response/interview conversion rates per resume version.
9. **Personal Mini-CRM & Social Memory** — Lightweight contact cards, follow-up reminders, Debts/Loans tracking, and "Already Told" notes.
10. **Text Cleaner & Quick Utilities** — Fix broken PDF line breaks, deduplicate lines, extract emails/URLs, Base64 encode/decode, generate strong passwords & passphrases, clipboard integration, and saved snippets.

---

## Portable Mode vs Installed Mode

| Mode | Trigger | Data Directory (`localforge.db`, `config.json`, `exports/`, `logs/`) |
| :--- | :--- | :--- |
| **Portable** | A `portable.flag` (or `.portable`) file exists next to `localforge.exe` | `./data/` next to the executable |
| **Installed** | No `portable.flag` (default for `LocalForge-Setup.exe`) | `%APPDATA%\LocalForge\` (Windows) / `~/.config/LocalForge/` (Linux) |

---

## Usage

### Graphical Interface (GUI)
Double-click `localforge.exe` (or run `localforge` with no arguments).
- Toggle **Dark / Light** theme from the status bar or **Settings**.
- Load realistic **demo data** in one click from the Dashboard or Settings.

### Command-Line Interface (CLI)
```bash
localforge --help
localforge info
localforge demo --seed
localforge trials list
localforge trials expiring --days 7
localforge recipe list --ingredient garlic
localforge bank import statement.csv
localforge bank summary
localforge vault list --query rust
localforge prices check
localforge planner schedule --start-hour 9 --buffer 20
localforge maintenance upcoming --days 30
localforge jobs stats
localforge crm debts
localforge text password --length 24
localforge backup --output backup.db
localforge backup --output backup.json --json
```

---

## Build & Packaging from Source

```bash
# Run all unit tests
cargo test --workspace

# Run lint checks
cargo clippy --workspace --all-targets

# Full Windows release build (on Windows with PowerShell + Inno Setup)
powershell -ExecutionPolicy Bypass -File .\packaging\build_release.ps1
```

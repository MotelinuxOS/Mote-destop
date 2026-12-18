---
name: mote-config
description: Safely inspect, change, preview and apply Mote Linux desktop preferences through the fixed `mote-config` CLI — appearance (light/dark, accent color, reduced motion), launcher program, bar provider (default mote-shell with ironbar fallback), wallpaper (image, scaling mode, color), idle screensaver (on/off, timeout, lock timeout), and the Plymouth boot splash on/off switch — with isolated one-shot previews via `mote-preview`, systemd-owned live apply/recovery via `mote-session-control`, and locale-safe Chinese input/user-directory migration via `mote-userdirs`. Use when a user asks to configure Mote desktop look/behavior, switch the bar provider, change wallpaper, preview a desktop change without touching the live session, apply or recover the desktop session, toggle or time the screensaver, adjust the idle lock delay, turn off boot animation, pick a launcher, fix Chinese locale/input/folder names, or asks an AI to adjust Mote settings instead of editing config files.
---

# Mote Config CLI

Use the installed `mote-config` command to read and change Mote desktop settings. The CLI is a typed adapter over the real XDG/system config files: it validates values, keeps unknown lines, writes atomically with a `.bak` backup, and never requires you to guess file formats.

## Workflow

1. Discover the environment and allowed keys before changing anything:

   ```bash
   mote-config info --json
   mote-config schema --json
   ```

   Only use keys and values returned by `schema`. Never invent keys or edit config files directly.

2. For every change, preview first and show the user the planned keys and reload hint:

   ```bash
   mote-config set appearance.mode=dark appearance.accent=ocean --dry-run --json
   mote-config set screensaver.enabled=off --dry-run --json
   ```

   When the user wants to see the effect, use the isolated one-shot preview instead of launching a second bar/panel in the live session:

   ```bash
   mote-preview --out "${XDG_RUNTIME_DIR:-/tmp}/mote-preview.png"
   mote-preview --out "${XDG_RUNTIME_DIR:-/tmp}/mote-preview.png" --set wallpaper.mode=fit --set wallpaper.image=/path/to/image.png
   ```

   `mote-preview` runs a private headless labwc session with a temporary copy of `mote`/`ironbar` config, starts one wallpaper client and one Ironbar, writes a PNG, then cleans everything up and exits. `--set` accepts only `appearance.*`, `wallpaper.*`, and `launcher.program` in the temporary copy and rejects `boot.splash`; it never modifies the live session, user config, or system files. Its screenshot shows wallpaper plus the Mote Grid top bar; CPUI appearance and the lock screensaver still use `mote-settings --preview` / `mote-screensaver --preview FILE`.

3. Apply only after the user agrees. For `scope: system` keys (`boot.splash`), the CLI runs `pkexec` and the user must complete the polkit password dialog; do not wrap it in `sudo` or try to bypass authorization:

   ```bash
   mote-config set appearance.mode=dark appearance.accent=ocean --json
   mote-config set screensaver.timeout=120 screensaver.lock_timeout=240 --json
   mote-config set boot.splash=off --json
   ```

   After user-scope config writes, apply the current session through the controlled session command rather than starting/restarting a bar yourself:

   ```bash
   mote-session-control apply --json
   mote-session-control status --json
   ```

   `apply` validates the config whitelist (`mote-config`, user `ironbar` via `ironbar --validate-config`, user `foot`/`fuzzel` via `--check-config` when installed), stops legacy/duplicate bars in this Wayland session, start/restarts the systemd-owned `mote-bar.service`, re-applies wallpaper, restarts `mote-idle.service`, and saves a last-good snapshot. If the bar fails it automatically rolls back to the previous last-good config. Never run `ironbar`, `mote-bar`, `ironbar.service`, or `mote-idle` directly from the terminal.

4. Report the result using the command's exit status and the `reload` field. Only say a change succeeded when the command exits 0; do not hide authorization failures or non-zero exits.

   - `relogin`: new Mote components/next login pick it up; `mote-session-control apply` can apply user-scope wallpaper/bar/idle changes to the current session when run inside it; `screensaver.*` takes effect when `mote-idle.service` is restarted.
   - `next-launch`: next launcher open.
   - `wallpaper`: config saved; use `mote-session-control apply --json` (or `mote-wallpaper apply`) to switch the current session.
   - `reboot`: boot splash changes take effect only after reboot; `mote-session-control` never touches `/boot`.
   - `none`: no change was needed.

5. To revert a key to its default, use `unset` (also supports `--dry-run`), then apply through `mote-session-control`:

   ```bash
   mote-config unset appearance.accent --json
   mote-session-control apply --json
   ```

   To recover the last-good desktop config after a broken change, preview then restore:

   ```bash
   mote-session-control recover --dry-run
   mote-session-control recover --json
   ```

   `recover` backs up the current whitelist (`mote`, `ironbar`, `labwc`, `fuzzel`, `foot`, `mako`, `fcitx5`), restores the last-good snapshot (removing whitelist directories absent from the snapshot; they remain in the backup), restarts the bar/wallpaper/idle units, and reports the backup path. Do not run it blindly; confirm the user wants the last-good snapshot restored.

## Supported keys

| Key | Values | Scope / reload | Notes |
| --- | --- | --- | --- |
| `appearance.mode` | `light`, `dark` | user / `relogin` | Mote CPUI components; not a global GTK/Labwc theme |
| `appearance.accent` | `iris`, `ocean`, `mono`, `amber`, `rose`, `mint` | user / `relogin` | |
| `appearance.motion` | `normal`, `reduced` | user / `relogin` | `reduced` turns off Mote animations |
| `launcher.program` | `auto`, `fuzzel`, `mote-launcher` | user / `next-launch` | Choosing `fuzzel` or `mote-launcher` requires it on `PATH` |
| `bar.provider` | `mote-shell`, `ironbar` | user / `relogin` | Default `mote-shell`; setting `mote-shell` requires it on `PATH`; restart the current bar through `mote-session-control apply`; use `ironbar` to switch back or as automatic fallback when `mote-shell` is missing or crashes |
| `wallpaper.image` | absolute path to a readable PNG/JPEG | user / `wallpaper` | Default `/usr/share/mote/wallpapers/mote-grid.png`; bundled images are in `/usr/share/mote/wallpapers/`; after `set`, run `mote-wallpaper apply` for the current session |
| `wallpaper.mode` | `fill`, `fit`, `stretch`, `center`, `tile` | user / `wallpaper` | Default `fill` |
| `wallpaper.color` | six hex digits `RRGGBB` | user / `wallpaper` | Fallback color behind transparent images or when no image is shown; default `101015` |
| `boot.splash` | `on`, `off` | system / `reboot` | Disables Plymouth splash/animation by removing `splash` and adding `plymouth.enable=0` in `/boot/loader/entries/mote-linux*.conf`; keeps `quiet`, rescue and other OS entries untouched |
| `screensaver.enabled` | `on`, `off` | user / `relogin` | Default `on`; `off` disables only the visual Mote Grid idle screensaver — the `swaylock` idle lock still runs at `screensaver.lock_timeout` |
| `screensaver.timeout` | integer seconds, `30`–`86400` | user / `relogin` | Default `300`; must be smaller than `screensaver.lock_timeout` |
| `screensaver.lock_timeout` | integer seconds, `60`–`86400` | user / `relogin` | Default `600`; must be greater than `screensaver.timeout`; `mote-idle` stops the visual screensaver and hands off to `swaylock` |

Other commands: `mote-config list [--json]`, `mote-config get <key> [--json]`, `mote-config validate`, `mote-config diff`.

## Guardrails

- Do not invoke arbitrary shell commands, `sudo`, package managers, or config editors for these settings.
- Do not install, remove, or switch desktop shells/compositors/packages through raw commands — those are package transactions and session changes, not config values. Explain that and point the user to Mote Settings / the software center. If the user explicitly asks for the Ironbar or native panel, use `mote-config set bar.provider=mote-shell|ironbar` (and `mote-session-control apply`); Ironbar remains the automatic fallback when `mote-shell` is missing or crashes.
- Do not modify `/boot`, `/etc`, or `~/.config` files by hand; use `mote-config` so validation, backups and permissions stay consistent.
- If `mote-config` is missing, say so instead of falling back to raw file edits.
- `boot.splash` needs the user's explicit confirmation and their authorization dialog; never claim it changed if the command failed or was cancelled.
- For wallpaper changes, preview with `--dry-run` first; after a successful `set`/`unset`, run `mote-wallpaper apply` only when the user wants the current session changed, and report whether it succeeded. Wallpaper switching uses `swaybg` with one short-lived helper process and does not need root.
- Do not launch `ironbar`, `mote-shell --panel`, `labwc`, or another compositor/bar directly in the current Wayland session to show a preview; use `mote-preview`, which isolates the display and exits after the screenshot. Never leave a foreground preview tied to the terminal.
- Never call `systemctl --user start/stop/restart ironbar.service|mote-bar.service|mote-idle.service`, `killall ironbar`, or start `mote-bar` directly; use `mote-session-control apply|recover|status` so single-owner cleanup, rollback and state reporting stay consistent.
- `mote-session-control` only touches the current user's XDG config whitelist (`mote`, `ironbar`, `labwc`, `fuzzel`, `foot`, `mako`, `fcitx5`) plus the known `mote-bar.service`/`mote-idle.service` units; it never needs root, never changes `/boot`, packages, compositor, login or authentication. `mote-session-startup` skips duplicate mako/polkit-gnome/fcitx5 providers when one is already running; do not kill or start those manually. Only one active Mote session per user is allowed (D3 option A); a second concurrent Mote session is refused and logged in `$XDG_RUNTIME_DIR/mote-session/refused.log`, and `mote-session-control status` reports the active owner.
- For screensaver changes, preview with `--dry-run` first. Validate the paired delays together (`screensaver.timeout` must be less than `screensaver.lock_timeout`); use `mote-session-control apply --json` to restart `mote-idle.service` in the current session, or tell the user the change takes effect at the next login when not in the session. The screensaver is visual-only and never authenticates or replaces `swaylock`; do not fake a lock screen or disable the idle lock unless the user explicitly asks. For a lock-screen visual, use `mote-screensaver --preview FILE` when available.
- For system language / Chinese setup, never edit `/etc/locale.conf`, `~/Downloads` or `~/.config/user-dirs.dirs` manually and never move directories with `mv`. Mote sessions load `/etc/locale.conf` at login; after a language change, check with `mote-userdirs status --json`. `mote-userdirs init --quiet` only initializes missing user directories and never renames existing paths. If the user explicitly wants localized directory names, run `mote-userdirs migrate --to zh_CN.UTF-8 --dry-run --json` first, explain conflicts and symlink compatibility, then run it only after confirmation; use `mote-userdirs rollback` to undo. Never auto-run `xdg-user-dirs-update --force` against an existing home, and never delete a non-empty old directory.
- For Chinese input, the packaged fcitx5 profile uses `keyboard-us` + `pinyin`; `mote-session-startup` seeds missing profiles and upgrades only a minimal auto-generated keyboard-only profile for Chinese locale (backup `profile.before-mote`). Do not overwrite a custom `~/.config/fcitx5/profile`; tell the user to add Pinyin in `fcitx5-configtool` if their custom profile lacks it.
- Config files for reference only: `$XDG_CONFIG_HOME/mote/appearance`, `$XDG_CONFIG_HOME/mote/launcher`, `$XDG_CONFIG_HOME/mote/bar`, `$XDG_CONFIG_HOME/mote/wallpaper`, `$XDG_CONFIG_HOME/mote/screensaver`, `/boot/loader/entries/mote-linux*.conf`. Backups are `*.bak`.

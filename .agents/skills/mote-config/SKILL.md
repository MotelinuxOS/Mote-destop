---
name: mote-config
description: Safely inspect and change Mote Linux desktop preferences through the fixed `mote-config` CLI — appearance (light/dark, accent color, reduced motion), launcher program, wallpaper (image, scaling mode, color), idle screensaver (on/off, timeout, lock timeout), and the Plymouth boot splash on/off switch. Use when a user asks to configure Mote desktop look/behavior, change wallpaper, toggle or time the screensaver, adjust the idle lock delay, turn off boot animation, pick a launcher, or asks an AI to adjust Mote settings instead of editing config files.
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

3. Apply only after the user agrees. For `scope: system` keys (`boot.splash`), the CLI runs `pkexec` and the user must complete the polkit password dialog; do not wrap it in `sudo` or try to bypass authorization:

   ```bash
   mote-config set appearance.mode=dark appearance.accent=ocean --json
   mote-config set screensaver.timeout=120 screensaver.lock_timeout=240 --json
   mote-config set boot.splash=off --json
   ```

4. Report the result using the command's exit status and the `reload` field. Only say a change succeeded when the command exits 0; do not hide authorization failures or non-zero exits.

   - `relogin`: new Mote components/next login pick it up; this includes all `screensaver.*` keys, which `mote-idle` reads when the session starts.
   - `next-launch`: next launcher open.
   - `wallpaper`: config saved; run `mote-wallpaper apply` (or tell the user to save in Mote Settings) to switch the current session.
   - `reboot`: boot splash changes take effect only after reboot.
   - `none`: no change was needed.

5. To revert a key to its default, use `unset` (also supports `--dry-run`):

   ```bash
   mote-config unset appearance.accent --json
   ```

## Supported keys

| Key | Values | Scope / reload | Notes |
| --- | --- | --- | --- |
| `appearance.mode` | `light`, `dark` | user / `relogin` | Mote CPUI components; not a global GTK/Labwc theme |
| `appearance.accent` | `iris`, `ocean`, `mono`, `amber`, `rose`, `mint` | user / `relogin` | |
| `appearance.motion` | `normal`, `reduced` | user / `relogin` | `reduced` turns off Mote animations |
| `launcher.program` | `auto`, `fuzzel`, `mote-launcher` | user / `next-launch` | Choosing `fuzzel` or `mote-launcher` requires it on `PATH` |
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
- Do not install, remove, or switch desktop shells/panels/compositors — those are package transactions and session changes, not config values. Explain that and point the user to Mote Settings / the software center.
- Do not modify `/boot`, `/etc`, or `~/.config` files by hand; use `mote-config` so validation, backups and permissions stay consistent.
- If `mote-config` is missing, say so instead of falling back to raw file edits.
- `boot.splash` needs the user's explicit confirmation and their authorization dialog; never claim it changed if the command failed or was cancelled.
- For wallpaper changes, preview with `--dry-run` first; after a successful `set`/`unset`, run `mote-wallpaper apply` only when the user wants the current session changed, and report whether it succeeded. Wallpaper switching uses `swaybg` with one short-lived helper process and does not need root.
- For screensaver changes, preview with `--dry-run` first. Validate the paired delays together (`screensaver.timeout` must be less than `screensaver.lock_timeout`) and tell the user the change takes effect at the next login; do not claim it changed the running `swayidle` schedule. The screensaver is visual-only and never authenticates or replaces `swaylock`; do not fake a lock screen or disable the idle lock unless the user explicitly asks.
- Config files for reference only: `$XDG_CONFIG_HOME/mote/appearance`, `$XDG_CONFIG_HOME/mote/launcher`, `$XDG_CONFIG_HOME/mote/wallpaper`, `$XDG_CONFIG_HOME/mote/screensaver`, `/boot/loader/entries/mote-linux*.conf`. Backups are `*.bak`.

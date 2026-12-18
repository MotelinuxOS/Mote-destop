---
name: mote-config
description: Safely inspect and change Mote Linux desktop preferences through the fixed `mote-config` CLI — appearance (light/dark, accent color, reduced motion), launcher program, and the Plymouth boot splash on/off switch. Use when a user asks to configure Mote desktop look/behavior, turn off boot animation, pick a launcher, or asks an AI to adjust Mote settings instead of editing config files.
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
   ```

3. Apply only after the user agrees. For `scope: system` keys (`boot.splash`), the CLI runs `pkexec` and the user must complete the polkit password dialog; do not wrap it in `sudo` or try to bypass authorization:

   ```bash
   mote-config set appearance.mode=dark appearance.accent=ocean --json
   mote-config set boot.splash=off --json
   ```

4. Report the result using the command's exit status and the `reload` field. Only say a change succeeded when the command exits 0; do not hide authorization failures or non-zero exits.

   - `relogin`: new Mote components/next login pick it up.
   - `next-launch`: next launcher open.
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
| `boot.splash` | `on`, `off` | system / `reboot` | Disables Plymouth splash/animation by removing `splash` and adding `plymouth.enable=0` in `/boot/loader/entries/mote-linux*.conf`; keeps `quiet`, rescue and other OS entries untouched |

Other commands: `mote-config list [--json]`, `mote-config get <key> [--json]`, `mote-config validate`, `mote-config diff`.

## Guardrails

- Do not invoke arbitrary shell commands, `sudo`, package managers, or config editors for these settings.
- Do not install, remove, or switch desktop shells/panels/compositors — those are package transactions and session changes, not config values. Explain that and point the user to Mote Settings / the software center.
- Do not modify `/boot`, `/etc`, or `~/.config` files by hand; use `mote-config` so validation, backups and permissions stay consistent.
- If `mote-config` is missing, say so instead of falling back to raw file edits.
- `boot.splash` needs the user's explicit confirmation and their authorization dialog; never claim it changed if the command failed or was cancelled.
- Config files for reference only: `$XDG_CONFIG_HOME/mote/appearance`, `$XDG_CONFIG_HOME/mote/launcher`, `/boot/loader/entries/mote-linux*.conf`. Backups are `*.bak`.

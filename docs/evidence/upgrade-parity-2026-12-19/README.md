# Upgrade parity VM evidence (2026-12-19)

## Candidate and artifacts

- Desktop candidate: `667d8714352bb36b33f9d034b103c197b6300af9`
- Catalog lock: `87b5cd0f9fd183b68f9a2023a7080e0d05bbf585`
- Signed repository workflow: `50471252496` (success); final packages include `mote-desktop 0.1.0-9`, `mote-session 0.1.0-12`, `mote-settings 0.1.0-6`, `mote-keyring 1-2`, `mote-motectl 0.1.0-1`.
- Final ISO workflow: `50471255642` (success); ISO `mote-2026.12.19-x86_64.iso` SHA-256 `651cb9edec970bde16484eabb19da923e88c16c14eef8c9770032b028279baf9`.

## A side (upgrade old installed Mote)

- Base: old installed Mote disk created from supported ISO `dcbb7f9` (`dist/rolling-update-v2/vm/disk.qcow2`), packages before update: `mote-desktop 0.1.0-2`, `mote-session 0.1.0-3`, `mote-keyring 1-1`, no `mote-shell`/`mote-motectl`.
- Real `sudo pacman -Syu --noconfirm` succeeded (`UPGRADE_RC=0`), including `mote-keyring 1-2` keyring populate and `mote-session 0.1.0-11` migration (greetd template, mkinitcpio hooks/preset, boot entry splash, initramfs default+fallback).
- Upgraded candidate on A was `8aa7c6a` (the previous candidate), not final `667d871`; see limitation below.
- `installed-system-check.sh` passed (`CHECK_RC=0`) after upgrade and after reboot. The new Mote Grid greeter and desktop login were captured (`A/login.png`, `A/desktop.png`).
- Legacy live-only `/usr/share/mote/offline-keyring.gpg` and old `/usr/share/mote/mirror-candidates/` were removed; package-owned `/usr/share/mote/config/mirror-candidates/arch.mirrorlist` is present.

## B side (fresh install from final ISO)

- Fresh 32 GiB UEFI QEMU VM, offline install via Live rescue serial `mote-installer-exec --plan` from the final ISO; `EXEC_RC:0`, install time 302.8 s.
- Cold boot to the themed greeter, login, desktop, terminal and snapshot capture succeeded (`B/login.png`, `B/desktop.png`).
- `installed-system-check.sh` passed (`CHECK_RC=0`); no `/usr/share/mote/offline-keyring.gpg` or old mirror-candidate directory; package-owned candidate list present.
- Final packages installed: `mote-desktop 0.1.0-9`, `mote-session 0.1.0-12`, `mote-settings 0.1.0-6`, `mote-keyring 1-2`, `mote-motectl 0.1.0-1`.

## A/B comparison

`compare.txt` shows:

- `managed.files`: identical (empty diff).
- `core-units.list`: identical.
- `repo-block.list`: identical.
- `packages.list` / `mote.versions`: A is one candidate behind B: `mote-desktop 0.1.0-7` vs `0.1.0-9`, `mote-session 0.1.0-11` vs `0.1.0-12`, and A lacks `mote-motectl 0.1.0-1`.
- The A baseline overlay's backing file was removed by concurrent workspace cleanup before A could be re-upgraded from the final signed repository, so an exact-same-candidate A run remains required before claiming full closure.

## Failure found and fixed during this round

The first rebuilt ISO (candidate `8aa7c6a`) failed fresh install at preflight: `gpgv: keyblock resource '/usr/share/mote/offline-keyring.gpg': No such file or directory`. Root cause: the legacy live-keyring cleanup ran during Live package installation and deleted the staged Live keyring. Fixed in `mote-session 0.1.0-12` by skipping cleanup when `/usr/local/share/mote-live` exists; regression tests in `tests/desktop/session-scripts` and `tests/installer/upgrade-parity.sh`. The final ISO contains the Live keyring and the fresh B install passed.

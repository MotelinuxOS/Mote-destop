# U5 variant checks (2026-12-19)

Target: final candidate `667d871` upgraded VM (`mote-session 0.1.0-12`). Commands were run inside the installed VM through a real `pacman -S --noconfirm mote-session` reinstall, exercising `post_upgrade` and package file handling.

Results from `summary.log` (0 = pass):

- legacy greetd template migrated to `/usr/share/mote/config/greetd.toml` (`greetd_migrated=0`);
- pre-existing `.mote-bak` preserved (`original_backup_preserved=0`) and legacy backup rotated to `.mote-bak.*` matching legacy content (`rotated_backup_matches=0`);
- user-edited `/etc/xdg/labwc/rc.xml` retained its marker (`user_rc_preserved=0`); no `.pacnew` was produced by same-version reinstall (`rc_pacnew_present=1`, expected for a same-version reinstall rather than a real version upgrade);
- repeated reinstall with already-migrated config created no new backups (`repeat_backups_unchanged=0`);
- custom greetd config was not overwritten (`custom_config_preserved=0`);
- symlink greetd config was refused with the expected message (`symlink_refusal_reported=0`), symlink and target remained intact (`symlink_intact=0`, `symlink_target_untouched=0`).

This covers the U5 V05 repeated-migration/backup-rotation/failure-recovery subset at VM level and the V02 user-configuration preservation subset. It does not cover V02 new-account coexistence, V03 uninstall/service-disable/provider replacement, fallback entry selection, or V06 performance measurements.

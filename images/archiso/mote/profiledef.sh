#!/usr/bin/env bash
# shellcheck disable=SC2034

iso_name="mote"
iso_label="MOTE_$(date --date="@${SOURCE_DATE_EPOCH:-$(date +%s)}" +%Y%m)"
iso_publisher="Mote Linux"
iso_application="Mote Linux Live/Installer"
iso_version="$(date --date="@${SOURCE_DATE_EPOCH:-$(date +%s)}" +%Y.%m.%d)"
install_dir="arch"
buildmodes=('iso')
bootmodes=('uefi.systemd-boot')
arch="x86_64"
pacman_conf="pacman.conf"
airootfs_image_type="squashfs"
airootfs_image_tool_options=('-comp' 'zstd' '-b' '1M')
file_permissions=(
  ["/usr/local/bin/mote-live-session"]="0:0:755"
  ["/usr/local/bin/mote-live-startup"]="0:0:755"
  ["/usr/local/bin/mote-rescue-repo"]="0:0:755"
)

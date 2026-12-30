#!/usr/bin/env bash
# ROADMAP 4 (2026-12-26): a Windows 11 installer ISO of our own from Microsoft's ISO: the answer file at its root,
# optionally another install image (a trimmed WIM from `rs-vhd capture`), and the UEFI boot image that starts setup
# without "Press any key" (efisys_noprompt.bin, Microsoft's own, in the ISO). An image over 4 GB is split into .swm
# parts, which Windows Setup reads. Runs on Linux (7z, xorriso, wimlib); nothing of Microsoft's is changed or signed.
# Usage: make-iso.sh <in.iso> <out.iso> [--answer autounattend.xml] [--wim install.wim] [--label NAME] [--disk]
# --disk (12-30): a raw GPT disk with one FAT32 partition instead of an ISO, for the test VM to read as an NVMe disk:
# the installer CD on USB took over an hour to read. UEFI boots its \efi\boot\bootx64.efi; the answer file goes in
# \sources too, where Setup looks for it on a fixed disk.
set -euo pipefail
in=$1; out=$2; shift 2
answer=; wim=; label=WINRUST_GAME; disk=
while [ $# -gt 0 ]; do
  case $1 in
    --answer) answer=$2; shift 2 ;;
    --wim) wim=$2; shift 2 ;;
    --label) label=$2; shift 2 ;;
    --disk) disk=1; shift ;;
    *) echo "unknown option $1"; exit 2 ;;
  esac
done
tree=$(mktemp -d)
7z x -y -bso0 -bsp0 -o"$tree" "$in"
for f in boot/etfsboot.com efi/microsoft/boot/efisys_noprompt.bin; do
  [ -f "$tree/$f" ] || { echo "$in has no $f: not a Windows installer ISO"; exit 1; }
done
[ -n "$answer" ] && cp "$answer" "$tree/autounattend.xml"
[ -n "$answer" ] && [ -n "$disk" ] && cp "$answer" "$tree/sources/autounattend.xml"
if [ -n "$wim" ]; then
  rm -f "$tree"/sources/install.wim "$tree"/sources/install.esd "$tree"/sources/install*.swm
  cp "$wim" "$tree/sources/install.wim"
fi
if [ -f "$tree/sources/install.wim" ] && [ "$(stat -c %s "$tree/sources/install.wim")" -gt 4000000000 ]; then
  wimlib-imagex split "$tree/sources/install.wim" "$tree/sources/install.swm" 3800
  rm "$tree/sources/install.wim"
  echo "install.wim split into $(ls "$tree"/sources/install*.swm | wc -l) parts (ISO 9660 keeps files under 4 GB)"
fi
if [ -n "$disk" ]; then
  mb=$(( $(du -sm "$tree" | cut -f1) + 300 ))
  rm -f "$out"; truncate -s "${mb}M" "$out"
  printf 'label: gpt\nstart=2048, type=EBD0A0A2-B9E5-4433-87C0-68B6B72699C7\n' | sfdisk -q "$out"
  mkfs.vfat -F 32 -n "${label:0:11}" --offset 2048 "$out" $(( (mb * 2048 - 2048 - 40) / 2 )) >/dev/null
  mcopy -s -i "$out@@1M" "$tree"/* ::/
  rm -rf "$tree"
  echo "made disk $out ($mb MB, FAT32)$([ -n "$answer" ] && echo ', answer file at the root and in sources')"
  exit 0
fi
xorriso -as mkisofs -quiet -iso-level 3 -full-iso9660-filenames -joliet -joliet-long -volid "$label" \
  -eltorito-boot boot/etfsboot.com -eltorito-catalog boot/boot.cat -no-emul-boot -boot-load-size 8 \
  -eltorito-alt-boot -e efi/microsoft/boot/efisys_noprompt.bin -no-emul-boot \
  -o "$out" "$tree"
rm -rf "$tree"
echo "made $out ($(( $(stat -c %s "$out") / 1048576 )) MB)$([ -n "$answer" ] && echo ', answer file at the root')$([ -n "$wim" ] && echo ", install image $(basename "$wim")")"

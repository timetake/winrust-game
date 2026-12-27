#!/usr/bin/env bash
# P0 (2026-12-25): install Windows 11 from an ISO in the CI test VM, unattended, then let .github/vm/run.ps1 do
# install -> sign in -> restart -> restore -> restart inside it, and read the results folder off its disk afterwards.
# Usage: vm-install.sh <windows.iso> <kit dir> <out dir> [max minutes]
set -euo pipefail
iso=$1; kit=$2; out=$3; max=${4:-300}
work=$(mktemp -d)
mkdir -p "$out" "$work/cfg/winrust-vm/kit" "$work/tpm"
# our own installer ISO (ROADMAP 4): the answer file inside, setup starting with no key press
.github/ci/make-iso.sh "$iso" "$work/win.iso" --answer .github/vm/autounattend.xml
iso="$work/win.iso"
cp .github/vm/run.ps1 "$work/cfg/winrust-vm/"
cp -r "$kit"/. "$work/cfg/winrust-vm/kit/"
genisoimage -quiet -J -r -V WRCFG -o "$work/cfg.iso" "$work/cfg"
qemu-img create -q -f qcow2 "$work/disk.qcow2" 100G
cp /usr/share/OVMF/OVMF_VARS_4M.ms.fd "$work/vars.fd"
swtpm socket --tpm2 --tpmstate dir="$work/tpm" --ctrl type=unixio,path="$work/tpm.sock" --daemon
qemu-system-x86_64 -machine q35,smm=on,accel=kvm -cpu host -smp 4 -m 8192 \
  -global driver=cfi.pflash01,property=secure,value=on \
  -drive if=pflash,format=raw,unit=0,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.ms.fd \
  -drive if=pflash,format=raw,unit=1,file="$work/vars.fd" \
  -chardev socket,id=chrtpm,path="$work/tpm.sock" -tpmdev emulator,id=tpm0,chardev=chrtpm -device tpm-tis,tpmdev=tpm0 \
  -drive file="$work/disk.qcow2",if=none,id=d0 -device nvme,drive=d0,serial=winrust,bootindex=1 \
  -drive file="$iso",media=cdrom,if=none,id=cd0 -device ide-cd,drive=cd0,bus=ide.0,bootindex=0 \
  -drive file="$work/cfg.iso",media=cdrom,if=none,id=cd1 -device ide-cd,drive=cd1,bus=ide.1 \
  -nic none -display none -vga std -qmp unix:"$work/qmp.sock",server,nowait &
qpid=$!
sleep 3
start=$(date +%s)
while kill -0 "$qpid" 2>/dev/null; do
  if (( $(date +%s) - start > max * 60 )); then
    printf '{"execute":"qmp_capabilities"}\n{"execute":"screendump","arguments":{"filename":"%s"}}\n' "$out/stuck.ppm" | socat - UNIX-CONNECT:"$work/qmp.sock" >/dev/null 2>&1 || true
    kill "$qpid"; echo "VM still running after $max minutes (screen in stuck.ppm)"; break
  fi
  # a picture of the screen every 15 minutes, to see afterwards where a run stood (shot-<minutes>.ppm)
  m=$(( ($(date +%s) - start) / 60 ))
  if (( m % 15 == 0 )) && [ ! -f "$out/shot-$m.ppm" ]; then
    printf '{"execute":"qmp_capabilities"}\n{"execute":"screendump","arguments":{"filename":"%s"}}\n' "$out/shot-$m.ppm" | socat - UNIX-CONNECT:"$work/qmp.sock" >/dev/null 2>&1 || true
  fi
  sleep 30
done
echo "VM ran $(( ($(date +%s) - start) / 60 )) minutes"
# the results folder from the VM's own disk (read-only), the largest NTFS partition
sudo modprobe nbd max_part=8
sudo qemu-nbd -r -c /dev/nbd0 "$work/disk.qcow2" && sleep 2
part=$(lsblk -bnro NAME,SIZE,FSTYPE /dev/nbd0 | awk '$3=="ntfs"{print $2, $1}' | sort -n | tail -1 | cut -d' ' -f2)
mkdir -p "$work/mnt"
if [ -n "$part" ] && sudo mount -t ntfs3 -o ro "/dev/$part" "$work/mnt" 2>/dev/null || sudo ntfs-3g -o ro "/dev/$part" "$work/mnt"; then
  sudo cp -r "$work/mnt/winrust-vm-results/." "$out/" 2>/dev/null || echo 'no winrust-vm-results folder on the VM disk'
  sudo umount "$work/mnt"
fi
sudo qemu-nbd -d /dev/nbd0 >/dev/null
sudo chown -R "$(id -u)" "$out"
ls -la "$out"

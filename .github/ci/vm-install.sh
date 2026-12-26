#!/usr/bin/env bash
# P0 (2026-12-25): install Windows 11 from an ISO in the CI test VM, unattended, then let .github/vm/run.ps1 do
# install -> sign in -> restart -> restore -> restart inside it, and read its RESULTS disk afterwards.
# Usage: vm-install.sh <windows.iso> <kit dir> <out dir> [max minutes]
set -euo pipefail
iso=$1; kit=$2; out=$3; max=${4:-300}
work=$(mktemp -d)
mkdir -p "$out" "$work/cfg/winrust-vm/kit" "$work/tpm"
cp .github/vm/autounattend.xml "$work/cfg/"
cp .github/vm/run.ps1 "$work/cfg/winrust-vm/"
cp -r "$kit"/. "$work/cfg/winrust-vm/kit/"
genisoimage -quiet -J -r -V WRCFG -o "$work/cfg.iso" "$work/cfg"
qemu-img create -q -f qcow2 "$work/disk.qcow2" 100G
truncate -s 512M "$work/results.img" && mkfs.vfat -n RESULTS "$work/results.img" >/dev/null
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
  -device qemu-xhci -drive file="$work/results.img",format=raw,if=none,id=r0 -device usb-storage,drive=r0 \
  -nic none -display none -vga std -qmp unix:"$work/qmp.sock",server,nowait &
qpid=$!
sleep 3
# the firmware asks "Press any key to boot from CD or DVD" for a few seconds: press keys through QMP meanwhile
for _ in $(seq 1 15); do
  printf '{"execute":"qmp_capabilities"}\n{"execute":"send-key","arguments":{"keys":[{"type":"qcode","data":"ret"}]}}\n' | socat - UNIX-CONNECT:"$work/qmp.sock" >/dev/null 2>&1 || true
  sleep 1
done
start=$(date +%s)
while kill -0 "$qpid" 2>/dev/null; do
  if (( $(date +%s) - start > max * 60 )); then
    printf '{"execute":"qmp_capabilities"}\n{"execute":"screendump","arguments":{"filename":"%s"}}\n' "$out/stuck.ppm" | socat - UNIX-CONNECT:"$work/qmp.sock" >/dev/null 2>&1 || true
    kill "$qpid"; echo "VM still running after $max minutes (screen in stuck.ppm)"; break
  fi
  sleep 30
done
echo "VM ran $(( ($(date +%s) - start) / 60 )) minutes"
mcopy -s -n -i "$work/results.img" ::/ "$out/" || true
ls -la "$out"

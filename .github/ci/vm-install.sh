#!/usr/bin/env bash
# P0 (2026-12-25): install Windows 11 from an ISO in the CI test VM, unattended, then let .github/vm/run.ps1 do
# install -> sign in -> restart -> restore -> restart inside it, and read the results folder off its disk afterwards.
# Usage: vm-install.sh <windows.iso> <kit dir> <out dir> [max minutes]
set -euo pipefail
iso=$1; kit=$2; out=$3; max=${4:-300}
work=$(mktemp -d)
mkdir -p "$out" "$work/cfg/winrust-vm/kit" "$work/tpm"
out=$(realpath "$out") # live() runs from another folder
# our own installer ISO (ROADMAP 4): the answer file inside, setup starting with no key press
.github/ci/make-iso.sh "$iso" "$work/win.iso" --answer .github/vm/autounattend.xml
iso="$work/win.iso"
cp .github/vm/run.ps1 "$work/cfg/winrust-vm/"
cp -r "$kit"/. "$work/cfg/winrust-vm/kit/"
genisoimage -quiet -J -r -V WRCFG -o "$work/cfg.iso" "$work/cfg"
qemu-img create -q -f qcow2 "$work/disk.qcow2" 100G
cp /usr/share/OVMF/OVMF_VARS_4M.ms.fd "$work/vars.fd"
tpm() { pgrep -f "swtpm socket.*$work/tpm.sock" >/dev/null || swtpm socket --tpm2 --tpmstate dir="$work/tpm" --ctrl type=unixio,path="$work/tpm.sock" --daemon; }
# boot order: the disk first, then the CD. The empty disk falls through to the CD once; after setup's first restart
# the disk boots (12-28: with the CD first, the no-key-press CD started setup again: "you started an upgrade")
vm() {
  tpm
  # 12-28: with plain -cpu host Windows crashed during setup (SYSTEM_SERVICE_EXCEPTION, 0x3B). The runner is itself a
  # Hyper-V VM, so the guest gets no virtualization extensions (no third level of nesting; VBS cannot start in this
  # test VM) and Hyper-V enlightenments, the usual setup for Windows guests on KVM
  qemu-system-x86_64 -machine q35,smm=on,accel=kvm -cpu host,-vmx,-svm,hv_relaxed,hv_vapic,hv_spinlocks=0x1fff,hv_time,hv_vpindex,hv_synic,hv_stimer -smp 4 -m 8192 \
    -global driver=cfi.pflash01,property=secure,value=on \
    -drive if=pflash,format=raw,unit=0,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.ms.fd \
    -drive if=pflash,format=raw,unit=1,file="$work/vars.fd" \
    -chardev socket,id=chrtpm,path="$work/tpm.sock" -tpmdev emulator,id=tpm0,chardev=chrtpm -device tpm-tis,tpmdev=tpm0 \
    -drive file="$work/disk.qcow2",if=none,id=d0 -device nvme,drive=d0,serial=winrust,bootindex=0 \
    -drive file="$iso",media=cdrom,if=none,id=cd0 -device ide-cd,drive=cd0,bus=ide.0,bootindex=1 \
    -drive file="$work/cfg.iso",media=cdrom,if=none,id=cd1 -device ide-cd,drive=cd1,bus=ide.1 \
    -nic none -display none -vga std -qmp unix:"$work/qmp.sock",server,nowait 2>>"$out/qemu.log" &
  qpid=$!
  sleep 3
}
shot() { printf '{"execute":"qmp_capabilities"}\n{"execute":"screendump","arguments":{"filename":"%s"}}\n' "$1" | socat - UNIX-CONNECT:"$work/qmp.sock" >/dev/null 2>&1 || true; }
# the newest picture on the vm-live branch while the VM runs (needs GH_TOKEN and GITHUB_REPOSITORY; skipped without)
live() {
  [ -n "${GH_TOKEN:-}" ] || return 0
  sleep 3 # the screen dump is written after QMP answers
  ( d=$(mktemp -d) && cd "$d" && pnmtopng "$out/shot-$1.ppm" > screen.png 2>/dev/null && echo "minute $1, crashes $crashes" > state.txt &&
    tail -n 20 "$out/qemu.log" > qemu-tail.txt 2>/dev/null; git init -q -b vm-live && git add . &&
    git -c user.name=ci -c user.email=ci@users.noreply.github.com commit -qm "minute $1" &&
    git push -q -f "https://x-access-token:$GH_TOKEN@github.com/$GITHUB_REPOSITORY.git" vm-live; rm -rf "$d" ) >/dev/null 2>&1 || true
}
start=$(date +%s)
crashes=0
vm
while true; do
  if ! kill -0 "$qpid" 2>/dev/null; then
    code=0; wait "$qpid" || code=$?
    # 12-27: QEMU itself crashed once (segfault, exit 139) 6 minutes in; the disk keeps what was done, so start it again
    if (( code > 128 && crashes < 3 )); then
      crashes=$((crashes + 1)); echo "QEMU ended with $code at minute $(( ($(date +%s) - start) / 60 )); starting it again ($crashes)"; vm; continue
    fi
    echo "QEMU ended with $code"; break
  fi
  if (( $(date +%s) - start > max * 60 )); then
    shot "$out/stuck.ppm"; kill "$qpid"; echo "VM still running after $max minutes (screen in stuck.ppm)"; break
  fi
  # a picture of the screen every 5 minutes for the first hour, then every 15 (shot-<minutes>.ppm)
  m=$(( ($(date +%s) - start) / 60 ))
  if (( (m < 60 && m % 5 == 0) || m % 15 == 0 )) && [ ! -f "$out/shot-$m.ppm" ]; then shot "$out/shot-$m.ppm"; live "$m"; fi
  sleep 30
done
echo "VM ran $(( ($(date +%s) - start) / 60 )) minutes"
# the results folder from the VM's own disk (read-only), the largest NTFS partition
sudo modprobe nbd max_part=8
sudo qemu-nbd -r -c /dev/nbd0 "$work/disk.qcow2" && sleep 2
part=$(lsblk -bnro NAME,SIZE,FSTYPE /dev/nbd0 | awk '$3=="ntfs"{print $2, $1}' | sort -n | tail -1 | cut -d' ' -f2)
mkdir -p "$work/mnt"
if [ -n "$part" ] && { sudo mount -t ntfs3 -o ro "/dev/$part" "$work/mnt" 2>/dev/null || sudo ntfs-3g -o ro "/dev/$part" "$work/mnt"; }; then
  sudo cp -r "$work/mnt/winrust-vm-results/." "$out/" 2>/dev/null || echo 'no winrust-vm-results folder on the VM disk'
  sudo umount "$work/mnt"
fi
sudo qemu-nbd -d /dev/nbd0 >/dev/null
sudo chown -R "$(id -u)" "$out"
ls -la "$out"

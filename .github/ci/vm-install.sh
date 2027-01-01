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
# 12-30: as a disk, not a CD (see the NVMe line below)
# 12-31 (v2.0 redeploy check): REDEPLOY_WIM installs from the WIM that rs-vhd capture made in an earlier VM instead of
# Microsoft's own install image; run.ps1 then starts at the minimal image's phases (redeploy.txt)
.github/ci/make-iso.sh "$iso" "$work/win.img" --answer .github/vm/autounattend.xml --disk ${REDEPLOY_WIM:+--wim "$REDEPLOY_WIM"}
iso="$work/win.img"
cp .github/vm/run.ps1 .github/vm/vhd-unattend.xml "$work/cfg/winrust-vm/"  # 12-29: vhd-unattend.xml was missing before
[ -n "${REDEPLOY_WIM:-}" ] && echo yes > "$work/cfg/winrust-vm/redeploy.txt"
# "none" is a plain image: GitHub puts the default back in place of an empty input
a=${VHD_ARGS---minimal}; [ "$a" = none ] && a=
printf '%s' "$a" > "$work/cfg/winrust-vm/vhd-args.txt"  # what rs-vhd create adds (vm-test input vhd_args)
cp -r "$kit"/. "$work/cfg/winrust-vm/kit/"
genisoimage -quiet -J -r -V WRCFG -o "$work/cfg.iso" "$work/cfg"
qemu-img create -q -f qcow2 "$work/disk.qcow2" 100G
cp /usr/share/OVMF/OVMF_VARS_4M.ms.fd "$work/vars.fd"
# a fresh swtpm for every start (12-28: after a restart Windows Setup said "the PC must support TPM 2.0"); its state
# folder keeps the TPM's contents
tpm() {
  pkill -f "swtpm socket.*$work/tpm.sock" 2>/dev/null || true; sleep 1; rm -f "$work/tpm.sock"
  swtpm socket --tpm2 --tpmstate dir="$work/tpm" --ctrl type=unixio,path="$work/tpm.sock" --daemon
}
# boot order: the disk first, then the CD. The empty disk falls through to the CD once; after setup's first restart
# the disk boots (12-28: with the CD first, the no-key-press CD started setup again: "you started an upgrade")
vm() {
  tpm
  # 12-29: QEMU segfaults at the same instruction several times a run (a write near address 0): keep a core file without the
  # guest's memory (dump-guest-core=off), so gdb can name the function after a crash
  ulimit -c unlimited; sudo sysctl -qw kernel.core_pattern="$work/core.%p" || true
  # 12-28: with plain -cpu host Windows crashed during setup (SYSTEM_SERVICE_EXCEPTION, 0x3B). The runner is itself a
  # Hyper-V VM, so the guest gets no virtualization extensions (no third level of nesting; VBS cannot start in this
  # test VM) and Hyper-V enlightenments, the usual setup for Windows guests on KVM
  qemu-system-x86_64 -machine q35,smm=on,accel=kvm,dump-guest-core=off -cpu host,-vmx,-svm,hv_relaxed,hv_vapic,hv_spinlocks=0x1fff,hv_time,hv_vpindex,hv_synic,hv_stimer -smp 4 -m 8192 \
    -global driver=cfi.pflash01,property=secure,value=on \
    -drive if=pflash,format=raw,unit=0,readonly=on,file=/usr/share/OVMF/OVMF_CODE_4M.ms.fd \
    -drive if=pflash,format=raw,unit=1,file="$work/vars.fd" \
    -chardev socket,id=chrtpm,path="$work/tpm.sock" -tpmdev emulator,id=tpm0,chardev=chrtpm -device tpm-tis,tpmdev=tpm0 \
    -drive file="$work/disk.qcow2",if=none,id=d0 -device nvme,drive=d0,serial=winrust,bootindex=0 \
    -device qemu-xhci,id=xhci \
    -drive file="$iso",format=raw,snapshot=on,if=none,id=inst -device nvme,drive=inst,serial=wininst,bootindex=1 \
    -drive file="$work/cfg.iso",media=cdrom,readonly=on,if=none,id=cd1 -device usb-storage,bus=xhci.0,drive=cd1 \
    -nic none -display none -vga none -device virtio-vga -qmp unix:"$work/qmp.sock",server,nowait -qmp unix:"$work/qmpev.sock",server,nowait 2>>"$out/qemu.log" &
  qpid=$!
  sleep 3
  # 12-30: QEMU's own events (SHUTDOWN with its reason, RESET, ...) into qmp-events.txt: the VM went off at minute 11 twice
  # with nothing in qemu.log
  ( (printf '{"execute":"qmp_capabilities"}\n'; sleep 30000) | socat - UNIX-CONNECT:"$work/qmpev.sock" |
    while IFS= read -r l; do echo "minute $(( ($(date +%s) - start) / 60 )) $l"; done >> "$out/qmp-events.txt" ) 2>/dev/null &
}
# 12-30: the installer as a second NVMe disk (FAT32, after the system disk so Setup sees the empty one as disk 0) instead
# of a USB CD, which Windows read so slowly that a run took 2.5 hours; snapshot=on so nothing is ever written to it.
# 12-29 (later still): with the CDs on USB it still crashed at the same instruction, the disk then being SATA: so nothing
# is on the built-in AHCI controller any more, the disk is on NVMe again.
# 12-29 (later): gdb on a core file put the segfault in QEMU's IDE CD code (ide_atapi_cmd_reply_end ->
# ide_transfer_start_norecurse), so both CDs are USB storage on an xHCI controller now; Windows and OVMF read those in-box.
# 12-29: QEMU still segfaulted (exit 139) twice in a run, once during setup's file copy, after which the disk never
# got past "starting Windows Boot Manager"; the disk is on the built-in SATA controller now instead of emulated NVMe.
# 12-28: QEMU segfaulted a minute after a screen dump three times (minutes 6 and 11, with -vga std): the display is
# virtio-vga now (Windows drives it as a basic display), and the pictures are taken less often
# 12-30: Ctrl, not Shift: Shift pressed five times brought up the Sticky Keys question
# 12-29: a Shift press first, so a screen that Windows turned off after 10 idle minutes shows what is on it
# 12-31: a key press only when the picture is (nearly) all black, to wake a blanked display: a key on the boot
# manager's text menu stops its countdown, and the VM then waited there for good (run 52907451323)
dump() {
  printf '{"execute":"qmp_capabilities"}\n{"execute":"screendump","arguments":{"filename":"%s"}}\n' "$1" | socat - UNIX-CONNECT:"$work/qmp.sock" >/dev/null 2>&1 || true
  sleep 3
}
shot() {
  dump "$1"
  if python3 -c 'import sys; d=open(sys.argv[1],"rb").read()[20:]; sys.exit(0 if sum(b > 40 for b in d[::97]) * 97 < len(d) // 500 else 1)' "$1" 2>/dev/null; then
    printf '{"execute":"qmp_capabilities"}\n{"execute":"send-key","arguments":{"keys":[{"type":"qcode","data":"ctrl"}]}}\n' | socat - UNIX-CONNECT:"$work/qmp.sock" >/dev/null 2>&1 || true
    sleep 3
    dump "$1"
  fi
}
# the newest picture on the vm-live branch while the VM runs (needs GH_TOKEN and GITHUB_REPOSITORY; skipped without)
live() {
  [ -n "${GH_TOKEN:-}" ] || return 0
  sleep 3 # the screen dump is written after QMP answers
  ( d=$(mktemp -d) && cd "$d" && pnmtopng "$out/shot-$1.ppm" > screen.png 2>/dev/null && echo "minute $1, crashes $crashes" > state.txt &&
    tail -n 20 "$out/qemu.log" > qemu-tail.txt 2>/dev/null; cp "$out/capture-copy.txt" . 2>/dev/null; git init -q -b vm-live && git add . &&
    git -c user.name=ci -c user.email=ci@users.noreply.github.com commit -qm "minute $1" &&
    git push -q -f "https://x-access-token:$GH_TOKEN@github.com/$GITHUB_REPOSITORY.git" vm-live; rm -rf "$d" ) >/dev/null 2>&1 || true
}
# whether run.ps1 wrote "done" to its log on the VM's disk (read-only look while the VM is off)
vm_done() {
  sudo modprobe nbd max_part=8
  sudo qemu-nbd -r -c /dev/nbd1 "$work/disk.qcow2" >/dev/null 2>&1 || return 1
  sleep 2
  local ok=1 p
  mkdir -p "$work/peek"
  for p in $(lsblk -nro NAME,FSTYPE /dev/nbd1 | awk '$2=="ntfs"{print $1}'); do
    if sudo ntfs-3g -o ro "/dev/$p" "$work/peek" 2>/dev/null; then
      sudo umount "$work/peek"
    fi
  done
  # the results are on the EFI system partition (FAT)
  for p in $(lsblk -nro NAME,FSTYPE /dev/nbd1 | awk '$2=="vfat"{print $1}'); do
    if sudo mount -o ro "/dev/$p" "$work/peek" 2>/dev/null; then
      sudo grep -qh ' done' "$work/peek/winrust-vm-results/log.txt" 2>/dev/null && ok=0
      sudo tail -n 3 "$work/peek/winrust-vm-results/log.txt" 2>/dev/null
      sudo umount "$work/peek"
    fi
  done
  sudo qemu-nbd -d /dev/nbd1 >/dev/null
  return $ok
}
# 12-30: whether setup's first (Windows PE) part finished: the system disk's EFI partition has Windows' boot files
setup_copied() {
  sudo modprobe nbd max_part=8
  sudo qemu-nbd -r -c /dev/nbd1 "$work/disk.qcow2" >/dev/null 2>&1 || return 1
  sleep 2
  local ok=1 p
  mkdir -p "$work/peek"
  for p in $(lsblk -nro NAME,FSTYPE /dev/nbd1 | awk '$2=="vfat"{print $1}'); do
    if sudo mount -o ro "/dev/$p" "$work/peek" 2>/dev/null; then
      sudo test -f "$work/peek/EFI/Microsoft/Boot/BCD" && ok=0
      sudo umount "$work/peek"
    fi
  done
  sudo qemu-nbd -d /dev/nbd1 >/dev/null
  return $ok
}
powerons=0
fresh=0
start=$(date +%s)
crashes=0; same=0
vm
while true; do
  if ! kill -0 "$qpid" 2>/dev/null; then
    code=0; wait "$qpid" || code=$?
    # 12-27: QEMU itself crashed once (segfault, exit 139) 6 minutes in; the disk keeps what was done, so start it again
    # 12-29: which library QEMU crashed in (the kernel's segfault line names it)
    (( code > 128 )) && { sudo dmesg | grep -iE 'qemu|segfault' | tail -n 4 >> "$out/qemu.log" || true; }
    for c in "$work"/core.*; do
      [ -f "$c" ] || continue
      DEBUGINFOD_URLS=https://debuginfod.ubuntu.com timeout 300 gdb -batch -ex 'set debuginfod enabled on' -ex bt -ex 'info registers rip' \
        "$(command -v qemu-system-x86_64)" "$c" >> "$out/qemu-crash.txt" 2>&1 || true
      sudo rm -f "$c"
    done
    if (( code > 128 && crashes < 6 )); then
      crashes=$((crashes + 1)); echo "QEMU ended with $code at minute $(( ($(date +%s) - start) / 60 )); starting it again ($crashes)"; vm; continue
    fi
    # 12-30: stopped in the first 40 minutes (setup still copying Windows from the CD), the disk can hold half an install
    # that later boots back into setup ("you started an upgrade"): start over with an empty disk, once
    # (12-30, installer on NVMe: setup's copy is over by minute 4, so only the first 5 minutes count; at minute 11 this
    # once wiped a finished install)
    # 12-30 (later): Windows PE turned the VM off (QMP: guest-shutdown) at minute 4 in one run and reset it in another; so
    # the disk is only wiped when setup's first part did not finish (no boot files on its EFI partition), twice at most
    if (( $(date +%s) - start < 1200 && fresh < 2 )) && ! setup_copied; then
      fresh=$((fresh + 1)); echo "QEMU ended with $code at minute $(( ($(date +%s) - start) / 60 )), during setup's copy: starting over with an empty disk"
      qemu-img create -q -f qcow2 "$work/disk.qcow2" 100G; cp /usr/share/OVMF/OVMF_VARS_4M.ms.fd "$work/vars.fd"; vm; continue
    fi
    # the VM turned itself off. run.ps1 ends with a shutdown once it is done; any other shutdown (12-28: the
    # evaluation copy says its licence has expired, and Microsoft's page says such a PC shuts down every hour) is
    # followed by turning it on again, as a person would, until run.ps1 says done (6 times at most)
    if (( code == 0 && powerons < 6 )) && ! vm_done; then
      powerons=$((powerons + 1)); echo "VM turned off at minute $(( ($(date +%s) - start) / 60 )) before run.ps1 was done; turning it on again ($powerons)"; vm; continue
    fi
    echo "QEMU ended with $code"; break
  fi
  if (( $(date +%s) - start > max * 60 )); then
    shot "$out/stuck.ppm"; kill "$qpid"; echo "VM still running after $max minutes (screen in stuck.ppm)"; break
  fi
  # a picture of the screen every 5 minutes for the first hour, then every 15 (shot-<minutes>.ppm)
  m=$(( ($(date +%s) - start) / 60 ))
  # 12-29: QEMU segfaulted at minute 10 in each of the last four runs, right at the picture; a crash then, while setup
  # copies Windows, can leave a disk that never gets past the boot manager. So no pictures in the first 30 minutes.
  # 12-30: nothing is on IDE/AHCI any more, so pictures again before minute 30: every 3 minutes, then every 10
  # 01-01: every minute from minute 30, to catch what the minimal image shows before an unexpected restart
  if (( (m < 30 && m % 3 == 0) || m >= 30 )) && [ ! -f "$out/shot-$m.ppm" ]; then
    shot "$out/shot-$m.ppm"; live "$m"
    # the same picture four times in a row (30 minutes) means the VM is stuck: stop it and read what it left
    # 12-30: "the same" allows 0.5% of the pixels to differ: an error box over a spinning circle never matched byte for byte
    sleep 3
    # (only the 10-minute pictures count, from minute 30)
    if (( m >= 30 && m % 10 == 0 )); then
      if [ -n "${last_shot:-}" ] && python3 .github/ci/same-picture.py "$last_shot" "$out/shot-$m.ppm"; then same=$((same + 1)); else same=0; fi
      last_shot="$out/shot-$m.ppm"
    fi
    # 12-29: 50 minutes, not 30: with no pictures before minute 30, the host's long phase 3 (rs-vhd create, about 20
    # minutes, one PowerShell window) looked stuck at minute 60
    if (( same >= 4 )); then echo "screen unchanged for 40 minutes at minute $m: stopping the VM"; kill "$qpid"; wait "$qpid" 2>/dev/null; break; fi
  fi
  sleep 30
done
echo "VM ran $(( ($(date +%s) - start) / 60 )) minutes"
df -h / | tail -1
# the results folder from the VM's own disk (read-only), the largest NTFS partition
sudo modprobe nbd max_part=8
sudo qemu-nbd -r -c /dev/nbd0 "$work/disk.qcow2" && sleep 2
lsblk -bno NAME,SIZE,FSTYPE,LABEL /dev/nbd0 | tee "$out/partitions.txt"
mkdir -p "$work/mnt"
# every NTFS partition: the results folder, the phase file and the top of the volume, so a failed run says where it was
for part in $(lsblk -nro NAME,FSTYPE /dev/nbd0 | awk '$2=="ntfs"{print $1}'); do
  if sudo mount -t ntfs3 -o ro "/dev/$part" "$work/mnt" 2>/dev/null || sudo ntfs-3g -o ro "/dev/$part" "$work/mnt"; then
    ls "$work/mnt" > "$out/root-$part.txt" 2>&1
    [ -d "$work/mnt/winrust-vm-results" ] && sudo cp -r "$work/mnt/winrust-vm-results/." "$out/"
    [ -f "$work/mnt/winrust-vm-phase.txt" ] && sudo cp "$work/mnt/winrust-vm-phase.txt" "$out/phase-$part.txt"
    for l in System Application; do [ -f "$work/mnt/Windows/System32/winevt/Logs/$l.evtx" ] && sudo cp "$work/mnt/Windows/System32/winevt/Logs/$l.evtx" "$out/$l-$part.evtx"; done
    # 12-31: the WIM rs-vhd capture made (vhd_args redeploy), for the second VM
    if [ -f "$work/mnt/capture.wim" ] && [ -n "${CAPTURE_TO:-}" ]; then
      df -h "$(dirname "$CAPTURE_TO")" | tail -1
      sudo cp "$work/mnt/capture.wim" "$CAPTURE_TO" && sudo chown "$(id -u)" "$CAPTURE_TO" || echo "capture.wim copy failed"
      echo "capture.wim on the VM $(sudo stat -c %s "$work/mnt/capture.wim") bytes, copied $(stat -c %s "$CAPTURE_TO" 2>/dev/null) bytes" | tee "$out/capture-copy.txt"
      wimlib-imagex info "$CAPTURE_TO" 2>&1 | head -40 >> "$out/capture-copy.txt" || true
    fi
    # 12-28: the minimal VHDX stopped at the region page, as if its unattend.xml was not read: its own setup logs say why
    if [ -f "$work/mnt/WinRustGame/game.vhdx" ]; then
      mkdir -p "$work/vmnt" "$out/vhdx"
      sudo qemu-nbd -r -f vhdx -c /dev/nbd2 "$work/mnt/WinRustGame/game.vhdx" && sleep 2
      for q in $(lsblk -nro NAME,FSTYPE /dev/nbd2 | awk '$2=="ntfs"{print $1}'); do
        sudo ntfs-3g -o ro "/dev/$q" "$work/vmnt" 2>/dev/null || continue
        ls -la "$work/vmnt/Windows/Panther" "$work/vmnt/Windows/Panther/UnattendGC" > "$out/vhdx/panther-$q.txt" 2>&1 || true  # 12-31: missing in a never-started image, and ls then ended the script
        # 12-29: oobeSystem ended with 0x80070005 and the screen stayed black: its own event logs say what failed
        for l in System Application Setup; do [ -f "$work/vmnt/Windows/System32/winevt/Logs/$l.evtx" ] && sudo cp "$work/vmnt/Windows/System32/winevt/Logs/$l.evtx" "$out/vhdx/$q-$l.evtx" || true; done
        for f in setupact.log setuperr.log unattend.xml UnattendGC/setupact.log UnattendGC/diagerr.xml diagerr.xml; do
          [ -f "$work/vmnt/Windows/Panther/$f" ] && sudo cp "$work/vmnt/Windows/Panther/$f" "$out/vhdx/$q-${f//\//-}" || true
        done
        sudo umount "$work/vmnt"
      done
      sudo qemu-nbd -d /dev/nbd2 >/dev/null
    fi
    sudo umount "$work/mnt"
  else
    echo "$part: could not mount" >> "$out/partitions.txt"
  fi
done
for part in $(lsblk -nro NAME,FSTYPE /dev/nbd0 | awk '$2=="vfat"{print $1}'); do
  if sudo mount -o ro "/dev/$part" "$work/mnt"; then
    [ -d "$work/mnt/winrust-vm-results" ] && sudo cp -r "$work/mnt/winrust-vm-results/." "$out/"
    sudo umount "$work/mnt"
  fi
done
[ -f "$out/log.txt" ] || echo 'no winrust-vm-results folder on the VM disk'
sudo qemu-nbd -d /dev/nbd0 >/dev/null
sudo chown -R "$(id -u)" "$out"
ls -la "$out"
# 12-31: the VM's disk and the installer go (several GB each), so a second VM fits on the runner
pkill -f "swtpm socket.*$work/tpm.sock" 2>/dev/null || true
[ -d "$work" ] && { sudo rm -rf -- "$work" || echo "could not remove all of $work"; }

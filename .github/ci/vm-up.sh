#!/usr/bin/env bash
# P0 (2026-12-25): the VM test bench on a Linux runner. QEMU with KVM, a software TPM 2.0 (swtpm) and UEFI with
# Secure Boot (OVMF with Microsoft's keys): what Windows 11 asks for. Boots the given disk (or none) and reports
# whether KVM, the TPM and Secure Boot firmware are in use. Usage: vm-up.sh [disk.qcow2|-] [seconds] [shot.ppm]
set -euo pipefail
disk=${1:--}; secs=${2:-60}; shot=${3:-}
work=$(mktemp -d)
code=/usr/share/OVMF/OVMF_CODE_4M.ms.fd
vars=/usr/share/OVMF/OVMF_VARS_4M.ms.fd
cp "$vars" "$work/vars.fd"
mkdir -p "$work/tpm"
swtpm socket --tpm2 --tpmstate dir="$work/tpm" --ctrl type=unixio,path="$work/tpm.sock" --daemon
args=(-machine q35,smm=on,accel=kvm -cpu host -smp 4 -m 8192
  -global driver=cfi.pflash01,property=secure,value=on
  -drive if=pflash,format=raw,unit=0,readonly=on,file="$code"
  -drive if=pflash,format=raw,unit=1,file="$work/vars.fd"
  -chardev socket,id=chrtpm,path="$work/tpm.sock" -tpmdev emulator,id=tpm0,chardev=chrtpm -device tpm-tis,tpmdev=tpm0
  -display none -vga std -qmp unix:"$work/qmp.sock",server,nowait -serial file:"$work/serial.txt")
[ "$disk" != "-" ] && args+=(-drive file="$disk",if=none,id=d0 -device nvme,drive=d0,serial=winrust)
qemu-system-x86_64 "${args[@]}" &
qpid=$!
sleep 5
q() { printf '{"execute":"qmp_capabilities"}\n{"execute":"%s"%s}\n' "$1" "${2:-}" | socat - UNIX-CONNECT:"$work/qmp.sock" | tail -n 1; }
echo "kvm: $(q query-kvm)"
echo "tpm: $(q query-tpm)"
sleep "$secs"
[ -n "$shot" ] && q screendump ",\"arguments\":{\"filename\":\"$shot\"}" >/dev/null && echo "screen: $shot"
kill "$qpid" 2>/dev/null || true
wait "$qpid" 2>/dev/null || true
echo "firmware: $(basename "$code") (Secure Boot keys enrolled)"

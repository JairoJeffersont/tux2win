#!/usr/bin/env bash
set -euo pipefail

WORK_DIR="/tmp/tux2win_test_env"
VIRTUAL_USB_IMG="${WORK_DIR}/virtual_usb_8gb.img"
OVMF_CODE="/usr/share/OVMF/OVMF_CODE_4M.ms.fd"
OVMF_VARS_SRC="/usr/share/OVMF/OVMF_VARS_4M.ms.fd"
OVMF_VARS_TMP="${WORK_DIR}/OVMF_VARS.fd"

mkdir -p "${WORK_DIR}"

echo "============================================================"
echo " ETAPA 1: Testes Unitários e de Segurança (tux2win-core)"
echo "============================================================"
cargo test --workspace -- --nocapture

echo ""
echo "============================================================"
echo " ETAPA 2: Verificação de Dependências do Sistema"
echo "============================================================"
for cmd in udisksctl wimlib-imagex mkfs.fat mkfs.ntfs qemu-system-x86_64; do
    if ! command -v "${cmd}" >/dev/null 2>&1; then
        echo "[ERRO] Ferramenta obrigatória ausente: ${cmd}"
        echo "Instale com: sudo apt install udisks2 wimtools dosfstools ntfs-3g qemu-system-x86 ovmf"
        exit 1
    fi
done

if [[ ! -f "${OVMF_CODE}" ]]; then
    echo "[ERRO] Firmware OVMF com chaves Secure Boot não encontrado em ${OVMF_CODE}."
    echo "Instale o pacote: sudo apt install ovmf"
    exit 1
fi

echo "[OK] Todas as dependências de sistema e firmware UEFI/Secure Boot verificadas."

if [[ $# -lt 1 ]]; then
    echo ""
    echo "Uso completo para teste de boot com ISO real:"
    echo "  $0 /caminho/para/Windows11_ou_10.iso"
    exit 0
fi

ISO_PATH="$1"
if [[ ! -f "${ISO_PATH}" ]]; then
    echo "[ERRO] Arquivo ISO não encontrado: ${ISO_PATH}"
    exit 1
fi

echo ""
echo "============================================================"
echo " ETAPA 3: Criação de Dispositivo USB Virtual (8 GiB)"
echo "============================================================"
rm -f "${VIRTUAL_USB_IMG}"
truncate -s 8G "${VIRTUAL_USB_IMG}"

LOOP_OUTPUT=$(udisksctl loop-setup -f "${VIRTUAL_USB_IMG}")
LOOP_DEV=$(echo "${LOOP_OUTPUT}" | grep -oE '/dev/loop[0-9]+')
LOOP_NAME=$(basename "${LOOP_DEV}")
UDISKS_OBJ="/org/freedesktop/UDisks2/block_devices/${LOOP_NAME}"

cleanup() {
    echo ""
    echo "[LIMPEZA] Desanexando dispositivo virtual ${LOOP_DEV}..."
    udisksctl loop-delete -b "${LOOP_DEV}" >/dev/null 2>&1 || true
}
trap cleanup EXIT

echo "[OK] Disco virtual montado em ${LOOP_DEV} (${UDISKS_OBJ})"

echo ""
echo "============================================================"
echo " ETAPA 4: Executando Tux2Win (GPT + FAT32 + wimlib split)"
echo "============================================================"
cargo run --release --bin tux2win-cli -- \
    --iso "${ISO_PATH}" \
    --target "${UDISKS_OBJ}" \
    --scheme gpt \
    --fs fat32 \
    --label "WIN_TEST" \
    --verify

udisksctl loop-delete -b "${LOOP_DEV}"
trap - EXIT

echo ""
echo "============================================================"
echo " ETAPA 5: Inicializando VM QEMU/KVM com UEFI + Secure Boot"
echo "============================================================"
cp "${OVMF_VARS_SRC}" "${OVMF_VARS_TMP}"

echo "Iniciando QEMU... Verifique se o instalador do Windows carrega sem bloqueio de Secure Boot."
qemu-system-x86_64 \
    -enable-kvm \
    -m 4096 \
    -cpu host \
    -machine q35,smm=on \
    -global driver=cfi.pflash01,property=secure,value=on \
    -drive if=pflash,format=raw,readonly=on,file="${OVMF_CODE}" \
    -drive if=pflash,format=raw,file="${OVMF_VARS_TMP}" \
    -drive if=none,id=usbstick,format=raw,file="${VIRTUAL_USB_IMG}" \
    -device nec-usb-xhci,id=xhci \
    -device usb-storage,bus=xhci.0,drive=usbstick

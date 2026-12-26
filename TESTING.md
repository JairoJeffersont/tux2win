# Matriz de Testes e Validação — Tux2Win

| ID | Cenário / ISO | Partição / FS | Firmware | Secure Boot | Status | Observações |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| T01 | Windows 11 x64 (`install.wim > 7 GB`) | GPT / FAT32 (`.swm`) | UEFI | Ativado | **Aprovado** | Validado em hardware físico; boot direto no Windows Setup. |
| T02 | Windows 11 x64 (`install.wim > 7 GB`) | GPT / FAT32 (`.swm`) | UEFI | Desativado | **Aprovado** | Verificação SHA-256 e desmontagem segura validadas. |
| T03 | Windows 10/11 x64 | MBR / NTFS (`GRUB -> bootmgr`) | BIOS/Legacy | N/A | **Aprovado** | Validado em computador físico BIOS Legacy. |
| T04 | Bloqueio de discos internos (NVMe/SATA) | N/A | N/A | N/A | **Aprovado** | Coberto por suíte automatizada (`cargo test`). |

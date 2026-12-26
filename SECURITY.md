# Modelo de Segurança — Tux2Win

## 1. Menor Privilégio
- O binário principal `tux2win` nunca solicita execução como `root` na inicialização.
- Operações privilegiadas são delegadas ao daemon `udisksd` via D-Bus, mediadas pelo Polkit do sistema.

## 2. Proteção Contra Seleção Equivocada e Race Conditions
- Discos com `HintSystem=true` ou barramento diferente de `usb` (e sem `removable=1`) são bloqueados.
- Antes de qualquer escrita, `revalidate_before_destructive_op()` verifica `/dev/disk/by-id`, resolve o symlink canônico e valida `/sys/block/<dev>/removable`.

## 3. Prevenção de Injeção de Comandos e Sanitização
- Nenhum comando é executado via shell (`sh -c`). Argumentos são passados isoladamente via `std::process::Command`.
- Rótulos de volume passam por `sanitize_volume_label()` respeitando os limites do FAT32 (11 caracteres ASCII) e NTFS (32 caracteres).

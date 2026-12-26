# Arquitetura do Sistema — Tux2Win

## Visão Geral em Camadas

1. **Camada de Interface (`tux2win-gui`):**
   - Implementada em Rust com `gtk4-rs` e `libadwaita-rs`.
   - Executa inteiramente com o UID do usuário logado.
   - Comunica-se com o backend por canais assíncronos (`async-channel` e `tokio`).

2. **Camada de Núcleo (`tux2win-core`):**
   - `device.rs`: Descoberta via `org.freedesktop.UDisks2` (D-Bus `zbus`), monitoramento *hotplug* e revalidação atômica pré-gravação.
   - `iso_inspector.rs`: Validação de imagens ISO do Windows (`bootx64.efi`, `bootmgr`, `sources/install.wim`, `sources/install.esd`).
   - `writer.rs`: Cópia em blocos de 1 MiB com cálculo de hash SHA-256 em tempo real, cancelamento atômico (`AtomicBool`) e divisão automática de `install.wim` via `wimlib-imagex split`.
   - `verifier.rs`: Leitura pós-gravação para comprovação de integridade byte a byte.

3. **Camada de Sistema (`UDisks2` + `Polkit`):**
   - Montagem *loopback* read-only da ISO via `UDisks2.Manager.LoopSetup`.
   - Particionamento GPT/MBR e formatação FAT32/NTFS via `UDisks2.Block.Format` e `UDisks2.PartitionTable.CreatePartitionAndFormat`.
   - Elimina necessidade de `pkexec` dentro de montagens FUSE do AppImage.

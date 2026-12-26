# Tux2Win — Criador Nativo de Pendrives Inicializáveis do Windows no Linux

**Tux2Win** é um aplicativo desktop nativo desenvolvido em **Rust** com **GTK4 + Libadwaita**, projetado especificamente para criar mídias de instalação USB do **Windows 10** e **Windows 11** no Linux com compatibilidade plena para **UEFI + Secure Boot** e **BIOS/Legacy**.

## Principais Recursos
- **Compatibilidade Nativa com UEFI e Secure Boot:** Utiliza tabela de partições GPT, sistema de arquivos FAT32 e divisão automática do arquivo `install.wim` (> 4 GiB) em partes `.swm` via `wimlib`, preservando 100% os binários EFI assinados pela Microsoft.
- **Suporte a Hardware Legado (BIOS/CSM):** Opção de particionamento MBR com formatação NTFS.
- **Segurança Máxima contra Apagamento Acidental:** Filtra discos internos (`HintSystem=true`, NVMe, SATA), revalida o dispositivo no momento exato anterior à formatação via `/dev/disk/by-id` + `/sys/block/*/removable`, e exige confirmação modal explícita.
- **Princípio do Menor Privilégio:** A interface gráfica executa sem permissões de `root`; toda elevação ocorre sob demanda via D-Bus (`UDisks2`) e Polkit.
- **Verificação de Integridade:** Cálculo e validação pós-gravação de checksums SHA-256 para todos os arquivos extraídos.

## Compilação e Empacotamento
Consulte `BUILD.md` para instruções de instalação de dependências, compilação e geração dos pacotes `.deb` e `.AppImage`.

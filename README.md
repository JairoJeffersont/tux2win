<div align="center">

# 🐧 Tux2Win

### Crie pendrives de instalação do Windows 10 e Windows 11 no Linux — sem dor de cabeça, sem terminal e com suporte total a UEFI, Secure Boot e BIOS Legacy.

[![Release](https://img.shields.io/github/v/release/JairoJeffersont/tux2win?style=for-the-badge&color=1c71d8)](https://github.com/JairoJeffersont/tux2win/releases)
[![License](https://img.shields.io/badge/Licen%C3%A7a-MIT-2ea043?style=for-the-badge)](LICENSE)
[![Built with Rust](https://img.shields.io/badge/Rust-GTK4_%2F_libadwaita-orange?style=for-the-badge&logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Linux-x86__64-blue?style=for-the-badge&logo=linux)](https://github.com/JairoJeffersont/tux2win)

**🇧🇷 Português** | **🇺🇸 English** *(alternância instantânea direto na interface)*

</div>

---

## ✨ Por que usar o Tux2Win?

Quem usa Linux sabe que gravar uma ISO moderna do Windows 10 ou Windows 11 com `dd`, Etcher ou ferramentas genéricas **não funciona**: o arquivo `sources/install.wim` ultrapassa os **4 GiB** suportados pelo FAT32, e formatar em NTFS quebra o boot nativo em placas-mãe UEFI com **Secure Boot** ativado.

O **Tux2Win** resolve todo esse processo automaticamente em uma interface nativa moderna (**GTK4 + libadwaita**), projetada com a mesma filosofia de simplicidade e confiabilidade do Rufus:

- 🛡️ **Compatível com UEFI + Secure Boot (Modo Moderno):** Formata em **GPT + FAT32** e divide automaticamente o `install.wim` em partes `.swm` (`wimlib`), mantendo a assinatura original da Microsoft intacta — funciona sem precisar desativar o Secure Boot na BIOS.
- 🖥️ **Compatível com BIOS / MBR Legacy (Modo Clássico):** Suporte completo a computadores antigos sem UEFI, criando tabela **MBR + NTFS** com inicialização encadeada via GRUB (`i386-pc` → `/bootmgr`).
- 🔒 **Proteção contra acidentes em discos internos:** Filtra automaticamente SSDs NVMe, discos SATA e partições do sistema operacional — apenas pendrives e mídias removíveis USB externas são exibidos, com revalidação atômica antes da escrita.
- ✅ **Verificação de Integridade SHA-256:** Confere os checksums de todos os arquivos gravados no pendrive antes de desmontar com segurança, evitando falhas no meio da instalação do Windows.
- ⚡ **Zero `root` na interface gráfica:** A interface roda como usuário comum e solicita permissão pontual apenas via Polkit / `UDisks2` para formatar e gravar.
- 🌐 **Bilíngue e Adaptativo:** Interface em **Português** e **Inglês** com troca em tempo real e suporte automático a tema **Claro e Escuro**.

---

## 📥 Instalação Rápida

### Debian, Ubuntu, Linux Mint e derivados (via repositório APT — Recomendado)

Adicione o repositório oficial assinado para instalar o **Tux2Win** e receber atualizações automáticas pelo sistema (`sudo apt update && sudo apt upgrade`):

```bash
sudo mkdir -p /usr/share/keyrings
curl -fsSL https://jairojeffersont.github.io/tux2win/tux2win-archive-keyring.gpg | sudo gpg --dearmor -o /usr/share/keyrings/tux2win.gpg
echo "deb [arch=amd64 signed-by=/usr/share/keyrings/tux2win.gpg] https://jairojeffersont.github.io/tux2win ./" | sudo tee /etc/apt/sources.list.d/tux2win.list
sudo apt update && sudo apt install -y tux2win
```

> **Dica:** Caso queira criar pendrives para computadores antigos no modo **BIOS Legacy / MBR**, instale também os módulos do GRUB:
> ```bash
> sudo apt install -y grub-pc-bin
> ```

Depois, basta abrir o **Tux2Win** pelo menu de aplicativos do sistema ou executar `tux2win` no terminal.

### Instalação manual (`.deb`)

Se preferir baixar o pacote diretamente da página de [**Releases**](https://github.com/JairoJeffersont/tux2win/releases):

```bash
sudo apt install ./tux2win_0.1.1_amd64.deb
```

### Qualquer distribuição Linux (`.AppImage`)

Baixe o `.AppImage` na página de [**Releases**](https://github.com/JairoJeffersont/tux2win/releases):

```bash
chmod +x Tux2Win-0.1.1-x86_64.AppImage
./Tux2Win-0.1.1-x86_64.AppImage
```

> **Nota para usuários de AppImage:** Certifique-se de ter os utilitários de sistema instalados na sua distribuição (`udisks2`, `dosfstools`, `ntfs-3g`, `wimtools` e `grub-pc-bin`). No Debian/Ubuntu:
> ```bash
> sudo apt install -y udisks2 dosfstools ntfs-3g wimtools grub2-common grub-pc-bin
> ```

---

## 🚀 Como Usar (em 3 passos)

1. **Selecione a ISO oficial do Windows 10 ou Windows 11** baixada diretamente do site da Microsoft.
2. **Escolha o pendrive USB** (recomendado 8 GB ou superior) e o modo de inicialização:
   - **GPT (UEFI / Secure Boot):** Recomendado para praticamente todos os PCs e notebooks fabricados nos últimos 10 anos.
   - **MBR (BIOS / CSM):** Indicado para máquinas antigas sem suporte a UEFI.
3. Clique em **INICIAR**, confirme o apagamento da mídia e aguarde a barra de progresso concluir a cópia, divisão `.swm` e verificação SHA-256.

---

## 🛠️ Compilando a partir do Código-Fonte

Caso queira compilar manualmente no Debian/Ubuntu:

```bash
# 1. Instale as dependências de desenvolvimento e sistema
sudo apt install -y cargo rustc pkg-config libgtk-4-dev libadwaita-1-dev \
  udisks2 dosfstools ntfs-3g wimtools grub2-common grub-pc-bin

# 2. Clone o repositório e compile em modo release
git clone https://github.com/JairoJeffersont/tux2win.git
cd tux2win
cargo build --release

# 3. Execute
./target/release/tux2win
```

---

## 🏗️ Arquitetura do Projeto

O projeto é organizado como um *workspace* Rust modular separando regras de baixo nível da interface gráfica:

- **`crates/tux2win-core`**: Descoberta segura de dispositivos via `UDisks2` D-Bus, inspeção de ISO (`install.wim` / `install.esd`), particionamento GPT/MBR, divisão `.swm` em tempo real via `wimlib-imagex`, instalação de bootloader Legacy e verificação SHA-256.
- **`crates/tux2win-gui`**: Interface nativa construída com `gtk4-rs` e `libadwaita`, com atualização reativa de progresso e internacionalização `PT-BR` / `EN-US`.

---

## 📄 Licença

Distribuído sob a licença **MIT**. Veja o arquivo [`LICENSE`](LICENSE) para mais detalhes.

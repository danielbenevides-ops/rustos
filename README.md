# NULAOS

**Engenharia reversa, mapeamento e reconstrução progressiva do Void Linux em Rust**

## Visão Geral

Este projeto visa investigar profundamente o sistema operacional Void Linux e desenvolver uma reconstrução progressiva de seus componentes utilizando Rust, preservando compatibilidade com o ecossistema Linux e criando uma infraestrutura futura de compatibilidade com Windows.

## Estrutura do Projeto

```
nulaos/
├── research/
│   ├── inventory/         # Inventário de componentes
│   ├── architecture/      # Análise arquitetural
│   ├── dependencies/      # Grafos de dependências
│   ├── compatibility/     # Análise de compatibilidade
│   └── benchmarks/        # Benchmarks de referência
├── agents/
│   ├── kernel/            # Agente 1: Kernel
│   ├── memory/            # Agente 2: Memória
│   ├── process/           # Agente 3: Processos
│   ├── hardware/          # Agente 4: Hardware
│   ├── userspace/         # Agente 5: Userspace
│   └── security/          # Agente 6: Segurança & Compatibilidade
├── kernel/
│   ├── rust/              # Componentes kernel em Rust
│   └── patches/           # Patches para kernel Linux
├── userspace/             # Componentes userspace em Rust
├── drivers/               # Drivers em Rust
├── compatibility/
│   ├── linux/             # Camada de compatibilidade Linux
│   └── windows/           # Camada de compatibilidade Windows
├── benchmarks/            # Infraestrutura de benchmarks
├── tests/                 # Testes funcionais e de integração
├── documentation/         # Documentação técnica
└── build/                 # Sistema de build
```

## Fases de Execução

| Fase | Descrição | Status |
|------|-----------|--------|
| 0 | Descoberta do ambiente | 🔄 Em andamento |
| 1 | Inventário do Void Linux | ⏳ Pendente |
| 2 | Definição da arquitetura | ⏳ Pendente |
| 3 | Protótipos em Rust | ⏳ Pendente |
| 4 | Integração | ⏳ Pendente |
| 5 | Testes | ⏳ Pendente |
| 6 | Evolução | ⏳ Pendente |
| 7 | Distribuição | ⏳ Pendente |

## Documentação Obrigatória

- [README.md](README.md) - Este arquivo
- [ARCHITECTURE.md](ARCHITECTURE.md) - Arquitetura do sistema
- [INVENTORY.md](INVENTORY.md) - Inventário de componentes
- [DEPENDENCY_GRAPH.md](DEPENDENCY_GRAPH.md) - Grafo de dependências
- [RECONSTRUCTION_STATUS.md](RECONSTRUCTION_STATUS.md) - Status da reconstrução
- [BENCHMARKS.md](BENCHMARKS.md) - Benchmarks
- [SECURITY.md](SECURITY.md) - Análise de segurança
- [ROADMAP.md](ROADMAP.md) - Roteiro do projeto
- [DECISIONS.md](DECISIONS.md) - Decisões arquiteturais

## Recursos NVIDIA NIM

- 6 chaves NIM disponíveis via proxy local (http://127.0.0.1:8787/v1)
- Modelos disponíveis incluem:
  - `nvidia/nemotron-3-ultra-550b-a55b` (mais capaz)
  - `nvidia/nemotron-3.5-super-vl-120b-a12b` (muito forte)
  - `nvidia/nemotron-3.5-lightning-30b-a3b` (rápido, padrão)
  - `nvidia/nemotron-3-nano-omni-30b-a3b-reasoning` (raciocínio)
  - `bigcode/starcoder2-15b` (código)
  - `mistralai/mistral-large-4-1t-a52b` (grande contexto)
  - `moonshotai/kimi-k3.1-pro` (1M tokens de contexto)

## Ferramentas de Análise

- **REA** (Reverse Engineering Assistant): Para análise de binários, firmware, aplicações JavaScript/Electron, pacotes
- **NIM Delegation**: Para distribuição de tarefas entre 6 modelos especializados

## Ambiente Atual

- Host: Windows 10/11 (AMD64)
- ISO Void Linux: `void-live-x86_64-20250202-base.iso` (kernel 6.12.11_1)
- Bootloader: GRUB2 + ISOLINUX
- Init: runit (init=/sbin/init)
- Sistema de arquivos live: squashfs + overlayfs

## Próximos Passos Imediatos

1. [ ] Extrair e analisar o squashfs.img do Void Linux
2. [ ] Mapear componentes instalados (kernel, init, pacotes, serviços)
3. [ ] Identificar códigos-fonte correspondentes às versões instaladas
4. [ ] Construir primeiro grafo de dependências
5. [ ] Produzir relatório técnico de arquitetura
6. [ ] Distribuir modelos NIM entre os 6 agentes especializados

---

*Última atualização: 2026-12-06*# force push trigger

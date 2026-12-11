# NULAOS — regras para agentes (OpenCode)

Comece lendo `HANDOFF_OPENCODE.md` (estado atual, padrão de reconstrução, o que falta) e `RECONSTRUCTION_STATUS.md`.

## Escrita de arquivos (evita o loop "Vou escrever o arquivo completo agora")
- NUNCA anuncie que vai escrever um arquivo: chame a ferramenta direto, sem texto antes.
- Nenhuma chamada de write/edit com mais de ~250 linhas. Arquivo grande = criar um esqueleto curto e depois acrescentar em partes com edit, ou dividir em módulos (`mod foo;`).
- Se uma escrita falhar ou for cortada, NÃO repita a mesma chamada inteira: divida em pedaços menores.
- Se repetir a mesma frase duas vezes sem progresso, pare e escreva só um resumo do bloqueio em `analysis/BLOCKED.md`.

## Paralelismo / quota
- Todo tráfego NVIDIA passa pelo proxy local `http://127.0.0.1:8787/v1` (9 chaves, troca chave e modelo sozinho). Não configure chave direta.
- No máximo 4 subagentes simultâneos. Prefira `nemotron-3.5-lightning` / `kimi-k3.1-pro` para código; evite `nemotron-3-ultra-550b` e `mistral-large-4` em fan-out (lentos, seguram slots).

## Reconstrução
- Rust puro, sem `extern "C"`/openssl; libxbps reimplementada em `src/xbps_impl.rs` via `include!` (ver `reconstruction/xbps-uhelper`).
- Testar só com `--rootdir` de fixture em `analysis/fixture/`. Nunca tocar o host.
- Ao terminar um componente: `cargo build --release` verde + smoke + `analysis/NOTES.md` + atualizar a linha em `RECONSTRUCTION_STATUS.md`.

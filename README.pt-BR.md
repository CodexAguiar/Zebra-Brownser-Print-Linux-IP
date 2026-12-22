# zebra-browser-print-network

*[Read in English](README.md)*

Driver HTTP local que faz impressoras de etiqueta Zebra (ou compatíveis
com ZPL) conectadas via rede funcionarem com páginas web que dependem do
agente oficial **Zebra Browser Print** — no Linux, onde esse agente não
existe.

Muitos portais web de impressão de etiquetas não falam com o sistema de
impressão do navegador ou do sistema operacional. Em vez disso, o
JavaScript da página chama um pequeno agente local ("Zebra Browser
Print", só Windows/Mac) rodando em `localhost:9100`, que lista as
impressoras e envia ZPL cru. Esse agente não existe para Linux, então
essas páginas simplesmente não mostram nenhuma impressora disponível —
mesmo que o CUPS esteja configurado corretamente, porque a página nunca
fala com o CUPS.

Este projeto reimplementa esse mesmo contrato HTTP local
(`/default`, `/available`, `/write`) como um pequeno serviço em Rust,
para que qualquer página construída contra o agente real do Zebra
Browser Print funcione sem modificação também no Linux.

## Créditos — isto é um fork

Este é um fork do
[not-Ryan/zebra-browser-print-linux](https://github.com/not-Ryan/zebra-browser-print-linux)
por Ryan Saebu, que foi pioneiro em reimplementar a API do Browser Print
no Linux. O original funciona com impressoras Zebra conectadas via
**USB**. Este fork funciona com **impressoras de rede (endereço IP)**
em vez disso, já que esse é o cenário comum de uma impressora
compartilhada entre várias máquinas, e remove completamente a
dependência de USB (sem `nusb`/`zpl_toolchain_print_client`, sem
precisar de root).

Licenciado em GPLv3, herdado do projeto original — veja `LICENSE.md`.

## O que mudou em relação ao original

| | Original (not-Ryan) | Este fork |
|---|---|---|
| Conexão com a impressora | USB (vendor/product ID) | TCP, `ip:porta` (porta 9100 — a convenção "raw"/JetDirect que a maioria das impressoras de etiqueta de rede já aceita) |
| Lista de impressoras | Enumeração do barramento USB | Arquivo de configuração: `/etc/zebra-browser-print/printers.json` |
| Escuta em | `0.0.0.0:9100` (alcançável por toda a rede local) | `127.0.0.1:9100` (alcançável só por esta máquina) |
| Roda como | root (implícito) | usuário sem privilégios (`nobody`), com `ProtectSystem=strict` / `NoNewPrivileges` |
| Dependência de USB | `zpl_toolchain_print_client`, `nusb` | removida — só `std::net::TcpStream` |

O contrato HTTP (`/default`, `/available`, `/write`) continua o mesmo,
já que é isso que a página web precisa enxergar.

## Como funciona

1. O serviço inicia e lê `/etc/zebra-browser-print/printers.json` —
   uma lista simples de impressoras, cada uma com `name`, `ip` e uma
   `port` opcional (padrão `9100`).
2. O JavaScript da página, compatível com o Browser Print, chama
   `GET /available` em `127.0.0.1:9100` — o serviço responde com as
   impressoras desse arquivo, no mesmo formato JSON que o agente real
   usa.
3. Quando o usuário escolhe uma impressora e manda imprimir, a página
   chama `POST /write` com a impressora e o ZPL — o serviço abre uma
   conexão TCP curta com o `ip:porta` dessa impressora, escreve os
   bytes do ZPL, e fecha. Sem driver, sem CUPS, sem acesso a USB.

## Build e instalação

Requer Rust (`curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y && source "$HOME/.cargo/env"`)
e `build-essential` (ou o toolchain C da sua distro).

```bash
git clone <url-deste-repositorio>
cd zebra-browser-print-network
sudo apt install -y build-essential
make install
```

O `make install` vai:
1. Compilar o binário de release (`cargo build --release`).
2. Instalar em `/usr/sbin/zebra-browser-print-network`.
3. Criar `/etc/zebra-browser-print/printers.json` a partir do exemplo
   incluído, **só se ainda não existir um** (seguro rodar `make install`
   de novo depois sem perder sua lista de impressoras).
4. Instalar e iniciar o serviço systemd, rodando como `nobody`,
   escutando só em `127.0.0.1:9100`.

## Configurando sua(s) impressora(s)

Edite `/etc/zebra-browser-print/printers.json`:

```json
[
  { "name": "Impressora_Etiquetas", "ip": "192.168.1.50", "port": 9100 }
]
```

- `name`: como vai aparecer no dropdown de impressora da página.
- `ip`: o endereço de rede da impressora.
- `port`: opcional, padrão `9100` (a porta raw/JetDirect que a maioria
  das impressoras de etiqueta de rede já escuta — a mesma usada em
  filas `socket://ip:9100` do CUPS).

Depois, reinicie o serviço:

```bash
sudo systemctl restart zebra-browser-print
```

## Testando

Sem nem tocar na página web, direto da mesma máquina:

```bash
curl http://127.0.0.1:9100/available
curl http://127.0.0.1:9100/default
curl -X POST http://127.0.0.1:9100/write \
  -H "Content-Type: application/json" \
  -d '{"device":{"name":"Impressora_Etiquetas","uid":"NETPRN0000","connection":"tcp://192.168.1.50:9100","provider":"zebra-browser-print-network","manufacturer":"Zebra","device_type":"printer"},"data":"^XA^FO50,50^A0N,50,50^FDTeste^FS^XZ"}'
```

Se sair uma etiqueta, o caminho de rede está comprovado — abra a página
web em seguida e confirme que a impressora aparece no dropdown agora,
em vez de "No options".

### Um teste rápido, só de protocolo (sem precisar de um template de etiqueta)

`~WC` é um comando de sistema nativo do ZPL que pede pra impressora
imprimir sua própria etiqueta de configuração — útil pra confirmar que
o ZPL é reconhecido, independente de qualquer layout de etiqueta
específico:

```bash
printf '~WC' | nc -w 3 <ip-da-impressora> 9100
```

## Resolvendo uma impressora que sai em branco

Algumas impressoras de etiqueta suportam tanto o modo **térmica
direta** (papel sensível a calor, sem ribbon) quanto **transferência
térmica** (etiqueta comum + ribbon). Se a impressora estiver
configurada para transferência térmica mas não tiver ribbon instalado
— ou vice-versa — ela aceita o trabalho e avança a etiqueta sem
nenhum erro visível, o que parece exatamente um problema de
software/ZPL. Antes de investigar o serviço ou a página web, descarte
essa possibilidade primeiro: confira a configuração de tipo de mídia
da própria impressora contra o que está carregado de fato (consulte o
manual do seu modelo de impressora — isso geralmente é mudado pelo
utilitário de configuração do fabricante ou por um comando ZPL
`^MTD` / `^MTT`, não por uma chave física).

## Desinstalar

```bash
make uninstall
```

Para e remove o serviço e o binário.
`/etc/zebra-browser-print/printers.json` fica guardado caso você
reinstale depois; apague manualmente
(`sudo rm -rf /etc/zebra-browser-print`) se não precisar mais dele.

## Notas de segurança

- Escuta só em `127.0.0.1` — nada mais na rede consegue alcançar.
- Roda sem privilégios (`nobody`), sem precisar de permissão especial
  de dispositivo.
- O CORS está totalmente aberto (`Access-Control-Allow-Origin: *`),
  igual ao comportamento do agente real do Zebra Browser Print (ele
  precisa aceitar chamadas do JavaScript de qualquer site de cliente).
  Isso significa que **qualquer página aberta num navegador nesta
  máquina consegue mandar um trabalho de impressão** para a(s)
  impressora(s) configurada(s) — mantenha o acesso físico/remoto a
  essa máquina tão controlado quanto já é hoje.

## Licença

GPLv3, herdada do projeto original
([not-Ryan/zebra-browser-print-linux](https://github.com/not-Ryan/zebra-browser-print-linux)).
Veja `LICENSE.md`.

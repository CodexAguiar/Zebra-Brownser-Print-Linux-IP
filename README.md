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

---------------------------------------------------------------------------------------------------------

ENGLISH


# zebra-browser-print-network

Local HTTP driver that lets network-connected Zebra (or ZPL-compatible)
label printers work with web pages that depend on the official **Zebra
Browser Print** agent — on Linux, where that agent does not exist.

Many label-printing web portals don't talk to the browser's or OS's own
print system. Instead, their JavaScript calls a small local agent
("Zebra Browser Print", Windows/Mac only) running on `localhost:9100`,
which enumerates printers and sends them raw ZPL. No such agent exists
for Linux, so those pages simply show no printer available — even if
CUPS is configured correctly, because the page never talks to CUPS at
all.

This project reimplements that same local HTTP contract
(`/default`, `/available`, `/write`) as a small Rust service, so any
page built against the real Zebra Browser Print agent works unmodified
on Linux too.

## Credit — this is a fork

This is a fork of
[not-Ryan/zebra-browser-print-linux](https://github.com/not-Ryan/zebra-browser-print-linux)
by Ryan Saebu, which pioneered reimplementing the Browser Print API on
Linux. The original targets **USB-connected** Zebra printers. This fork
targets **network-connected printers (IP address)** instead, since
that's the common setup for a printer shared across multiple machines,
and removes the USB dependency entirely (no `nusb`/`zpl_toolchain_print_client`,
no root required).

Licensed GPLv3, inherited from the original project — see `LICENSE.md`.

## What's different from the original

| | Original (not-Ryan) | This fork |
|---|---|---|
| Printer connection | USB (vendor/product ID) | TCP, `ip:port` (port 9100 — the standard "raw"/JetDirect convention most network label printers accept) |
| Printer list | USB bus enumeration | Config file: `/etc/zebra-browser-print/printers.json` |
| Listens on | `0.0.0.0:9100` (reachable from the whole LAN) | `127.0.0.1:9100` (reachable only from this machine) |
| Runs as | root (implicit) | unprivileged user (`nobody`), with `ProtectSystem=strict` / `NoNewPrivileges` |
| USB dependency | `zpl_toolchain_print_client`, `nusb` | removed — plain `std::net::TcpStream` |

The HTTP contract (`/default`, `/available`, `/write`) is unchanged,
since that's what the web page needs to see.

## How it works

1. The service starts and reads `/etc/zebra-browser-print/printers.json`
   — a flat list of printers, each with a `name`, an `ip`, and an
   optional `port` (defaults to `9100`).
2. A web page's Browser-Print-compatible JavaScript calls
   `GET /available` on `127.0.0.1:9100` — the service answers with the
   printers from that file, in the same JSON shape the real agent uses.
3. When the user picks one and prints, the page calls `POST /write`
   with the printer and the ZPL payload — the service opens a short
   TCP connection to that printer's `ip:port`, writes the ZPL bytes,
   and closes it. No driver, no CUPS, no USB access needed.

## Build and install

Requires Rust (`curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y && source "$HOME/.cargo/env"`)
and `build-essential` (or your distro's C toolchain).

```bash
git clone <this-repo-url>
cd zebra-browser-print-network
sudo apt install -y build-essential
make install
```

`make install` will:
1. Compile the release binary (`cargo build --release`).
2. Install it to `/usr/sbin/zebra-browser-print-network`.
3. Create `/etc/zebra-browser-print/printers.json` from the bundled
   example, **only if one doesn't already exist** (safe to re-run
   `make install` later without losing your printer list).
4. Install and start the systemd service, running as `nobody`,
   listening only on `127.0.0.1:9100`.

## Configure your printer(s)

Edit `/etc/zebra-browser-print/printers.json`:

```json
[
  { "name": "Label_Printer", "ip": "192.168.1.50", "port": 9100 }
]
```

- `name`: shown in the web page's printer dropdown.
- `ip`: the printer's network address.
- `port`: optional, defaults to `9100` (the raw/JetDirect port most
  network label printers already listen on — the same one CUPS
  `socket://ip:9100` queues use).

Then restart the service:

```bash
sudo systemctl restart zebra-browser-print
```

## Testing

Without touching the web page at all, from the same machine:

```bash
curl http://127.0.0.1:9100/available
curl http://127.0.0.1:9100/default
curl -X POST http://127.0.0.1:9100/write \
  -H "Content-Type: application/json" \
  -d '{"device":{"name":"Label_Printer","uid":"NETPRN0000","connection":"tcp://192.168.1.50:9100","provider":"zebra-browser-print-network","manufacturer":"Zebra","device_type":"printer"},"data":"^XA^FO50,50^A0N,50,50^FDTest^FS^XZ"}'
```

If a label comes out, the network path is proven — open the web page
next and confirm the printer now appears in its dropdown instead of
"No options".

### A quick, protocol-only test (no label template needed)

`~WC` is a built-in ZPL system command that asks the printer to print
its own configuration label — useful to confirm ZPL is understood at
all, independent of any specific label layout:

```bash
printf '~WC' | nc -w 3 <printer-ip> 9100
```

## Troubleshooting a printer that prints blank

Some label printers support both **direct thermal** (heat-sensitive
paper, no ribbon) and **thermal transfer** (plain labels + ribbon)
modes. If the printer is configured for thermal transfer but no ribbon
is loaded — or vice versa — it will accept the job and feed the label
without any visible error, which looks identical to a software/ZPL
problem. Before debugging the service or the web page, rule this out:
check the printer's own media-type setting against what's actually
loaded (consult your printer model's manual — this is usually changed
via the vendor's configuration utility or a `^MTD` / `^MTT` ZPL
command, not a hardware switch).

## Uninstall

```bash
make uninstall
```

Stops and removes the service and binary.
`/etc/zebra-browser-print/printers.json` is left in place in case you
reinstall later; delete it manually (`sudo rm -rf /etc/zebra-browser-print`)
if you don't need it anymore.

## Security notes

- Listens on `127.0.0.1` only — nothing else on the network can reach it.
- Runs unprivileged (`nobody`), no special device permissions needed.
- CORS is wide open (`Access-Control-Allow-Origin: *`), matching how
  the real Zebra Browser Print agent behaves (it must accept calls
  from any customer site's JavaScript). This means **any page open in
  a browser on this machine can submit a print job** to the configured
  printer(s) — keep physical/remote access to this machine as
  controlled as you already do today.

## License

GPLv3, inherited from the original project
([not-Ryan/zebra-browser-print-linux](https://github.com/not-Ryan/zebra-browser-print-linux)).
See `LICENSE.md`.

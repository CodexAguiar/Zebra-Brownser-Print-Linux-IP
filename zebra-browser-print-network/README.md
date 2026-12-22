# zebra-browser-print-network

Fork de [not-Ryan/zebra-browser-print-linux](https://github.com/not-Ryan/zebra-browser-print-linux),
modificado para falar com **impressoras Zebra de rede (via IP)** em vez de
impressoras USB. Reimplementa localmente a mesma API HTTP que o agente
oficial "Zebra Browser Print" (Windows/Mac) expõe, para que sites como o
sysprep.app, que dependem desse agente para listar/imprimir, funcionem
também no Linux.

**Testado neste ambiente**: compila, sobe o servidor, lista a impressora
configurada em `/available`, aceita um job em `/write` e entrega os bytes
ZPL exatamente como recebidos via socket TCP cru na porta da impressora.
**Não testado**: contra o sysprep.app de verdade. O contrato de API
(`/default`, `/available`, `/write`, formato JSON do `Device`) foi herdado
do projeto original, que por sua vez foi construído observando o agente
real — mas isso não garante que bate 100% com o que o JavaScript do
sysprep.app espera. **O teste decisivo continua sendo abrir o sysprep.app
num Linux com este serviço rodando e ver se a impressora aparece no
dropdown.**

## O que mudou em relação ao original

| | Original (not-Ryan) | Este fork |
|---|---|---|
| Conexão com a impressora | USB (vendor/product ID) | TCP, `ip:porta` (porta 9100 padrão — convenção "JetDirect" que toda Zebra de rede aceita) |
| Lista de impressoras | Enumeração automática do barramento USB | Arquivo de config `/etc/zebra-browser-print/printers.json` (uma por loja, ou várias) |
| Bind do servidor | `0.0.0.0:9100` (qualquer host da rede alcança) | `127.0.0.1:9100` (só o navegador da própria máquina alcança) |
| Usuário do serviço | root (implícito) | `nobody`, com `ProtectSystem=strict` e `NoNewPrivileges` |
| Dependência `zpl_toolchain_print_client` (USB) | sim | removida — usa só `std::net::TcpStream` |

O contrato HTTP (`/default`, `/available`, `/write`) é o mesmo, porque é
isso que o site precisa enxergar.

## Build e instalação

```bash
sudo apt install -y cargo    # ou: curl https://sh.rustup.rs -sSf | sh
make install
```

Isso compila, instala o binário em `/usr/sbin/zebra-browser-print-network`,
cria `/etc/zebra-browser-print/printers.json` (a partir do exemplo, só na
primeira instalação — reinstalar não sobrescreve sua config), instala e
inicia o serviço systemd.

## Configurar a(s) impressora(s) da loja

Edite `/etc/zebra-browser-print/printers.json`:

```json
[
  { "name": "Zebra_Loja_Etiquetas", "ip": "192.168.1.50", "port": 9100 }
]
```

- `name`: como ela vai aparecer no dropdown do site.
- `ip`: IP da Zebra na rede da loja.
- `port`: opcional, padrão `9100` (porta raw/JetDirect — a mesma que você
  já usa hoje no CUPS com `socket://ip:9100`).

Depois de editar, reinicie o serviço:

```bash
sudo systemctl restart zebra-browser-print
```

Para múltiplas lojas com IPs diferentes, isso vira só mais um parâmetro no
script de configuração por loja (igual aos outros: domínio AD, IP do DC,
etc.) — gerar esse `printers.json` a partir da variável `ZEBRA_IP` que já
existe no script é uma linha de `cat > /etc/zebra-browser-print/printers.json <<EOF`.

## Teste manual (sem o site)

```bash
curl http://127.0.0.1:9100/available
curl http://127.0.0.1:9100/default
curl -X POST http://127.0.0.1:9100/write \
  -H "Content-Type: application/json" \
  -d '{"device":{"name":"Zebra_Loja_Etiquetas","uid":"NETPRN0000","connection":"tcp://192.168.1.50:9100","provider":"zebra-browser-print-network","manufacturer":"Zebra","device_type":"printer"},"data":"^XA^FO50,50^A0N,50,50^FDTeste^FS^XZ"}'
```

Se a etiqueta sair na impressora, o encanamento de rede está correto — o
que falta validar é só o navegador/site.

## O que ainda precisa ser validado antes de confiar nisso em produção

1. **Abrir o sysprep.app num Firefox/Linux com o serviço rodando** e ver se
   "Zebra_Loja_Etiquetas" aparece no dropdown "Impressora" (hoje mostra
   "No options"). Se aparecer mas o `/write` não disparar corretamente, o
   formato JSON provavelmente precisa de ajuste fino — não dá pra saber sem
   testar contra o site real.
2. Validar que a etiqueta sai com o mesmo tamanho/alinhamento de hoje
   (mesma ressalva que já vale para a rota "Visualizar Impressão").
3. Confirmar com a TINC Technology se existe algum outro header/campo que o
   front-end deles manda e que este serviço ainda não trata (CORS já está
   liberado para qualquer origem, então isso não deve travar uma eventual
   diferença de domínio).

## Rollback

Não mexe no Windows nem no fluxo atual — é só um serviço a mais rodando na
máquina de etiquetas Linux (se vocês decidirem migrar essa máquina também).
Para desfazer:

```bash
make uninstall
```

Isso para e remove o serviço e o binário; o `printers.json` fica guardado
em `/etc/zebra-browser-print/` caso você queira reinstalar depois.

## Segurança

- O serviço só escuta em `127.0.0.1` (localhost) — nenhuma outra máquina da
  rede da loja consegue falar com ele.
- Roda como usuário `nobody`, sem privilégios extras.
- CORS continua aberto para qualquer origem (`Access-Control-Allow-Origin: *`),
  porque é assim que o agente real da Zebra funciona (precisa aceitar
  chamadas de qualquer site de cliente) — isso é esperado e não é uma falha
  de configuração, mas significa que **qualquer aba aberta no navegador
  daquela máquina consegue mandar um job de impressão** para a(s)
  impressora(s) listadas em `printers.json`. Mantenha o acesso físico/remoto
  àquela máquina restrito como já é hoje.
- Diferente do projeto original, não precisa rodar como root nem ter acesso
  a dispositivos USB.

## Licença

GPLv3, herdada do projeto original (`not-Ryan/zebra-browser-print-linux`).
Veja `LICENSE.md`.

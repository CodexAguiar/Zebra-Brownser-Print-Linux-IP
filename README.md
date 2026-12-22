zebra-browser-print-network

Local HTTP driver that lets network-connected Zebra (or ZPL-compatible) label printers work with web pages that depend on the official Zebra Browser Print agent — on Linux, where that agent does not exist.

Many label-printing web portals don't talk to the browser's or OS's own print system. Instead, their JavaScript calls a small local agent ("Zebra Browser Print", Windows/Mac only) running on localhost:9100, which enumerates printers and sends them raw ZPL. No such agent exists for Linux, so those pages simply show no printer available — even if CUPS is configured correctly, because the page never talks to CUPS at all.

This project reimplements that same local HTTP contract (/default, /available, /write) as a small Rust service, so any page built against the real Zebra Browser Print agent works unmodified on Linux too.

Credit — this is a fork

This is a fork of not-Ryan/zebra-browser-print-linux by Ryan Saebu, which pioneered reimplementing the Browser Print API on Linux. The original targets USB-connected Zebra printers. This fork targets network-connected printers (IP address) instead, since that's the common setup for a printer shared across multiple machines, and removes the USB dependency entirely (no nusb/zpl_toolchain_print_client, no root required).

Licensed GPLv3, inherited from the original project — see LICENSE.md.

What's different from the original
	Original (not-Ryan)	This fork
Printer connection	USB (vendor/product ID)	TCP, ip:port (port 9100 — the standard "raw"/JetDirect convention most network label printers accept)
Printer list	USB bus enumeration	Config file: /etc/zebra-browser-print/printers.json
Listens on	0.0.0.0:9100 (reachable from the whole LAN)	127.0.0.1:9100 (reachable only from this machine)
Runs as	root (implicit)	unprivileged user (nobody), with ProtectSystem=strict / NoNewPrivileges
USB dependency	zpl_toolchain_print_client, nusb	removed — plain std::net::TcpStream

The HTTP contract (/default, /available, /write) is unchanged, since that's what the web page needs to see.

How it works
The service starts and reads /etc/zebra-browser-print/printers.json — a flat list of printers, each with a name, an ip, and an optional port (defaults to 9100).
A web page's Browser-Print-compatible JavaScript calls GET /available on 127.0.0.1:9100 — the service answers with the printers from that file, in the same JSON shape the real agent uses.
When the user picks one and prints, the page calls POST /write with the printer and the ZPL payload — the service opens a short TCP connection to that printer's ip:port, writes the ZPL bytes, and closes it. No driver, no CUPS, no USB access needed.
Build and install

Requires Rust (curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y && source "$HOME/.cargo/env") and build-essential (or your distro's C toolchain).

bash
git clone <this-repo-url>
cd zebra-browser-print-network
sudo apt install -y build-essential
make install

make install will:

Compile the release binary (cargo build --release).
Install it to /usr/sbin/zebra-browser-print-network.
Create /etc/zebra-browser-print/printers.json from the bundled example, only if one doesn't already exist (safe to re-run make install later without losing your printer list).
Install and start the systemd service, running as nobody, listening only on 127.0.0.1:9100.
Configure your printer(s)

Edit /etc/zebra-browser-print/printers.json:

json
[
  { "name": "Label_Printer", "ip": "192.168.1.50", "port": 9100 }
]
name: shown in the web page's printer dropdown.
ip: the printer's network address.
port: optional, defaults to 9100 (the raw/JetDirect port most network label printers already listen on — the same one CUPS socket://ip:9100 queues use).

Then restart the service:

bash
sudo systemctl restart zebra-browser-print
Testing

Without touching the web page at all, from the same machine:

bash
curl http://127.0.0.1:9100/available
curl http://127.0.0.1:9100/default
curl -X POST http://127.0.0.1:9100/write \
  -H "Content-Type: application/json" \
  -d '{"device":{"name":"Label_Printer","uid":"NETPRN0000","connection":"tcp://192.168.1.50:9100","provider":"zebra-browser-print-network","manufacturer":"Zebra","device_type":"printer"},"data":"^XA^FO50,50^A0N,50,50^FDTest^FS^XZ"}'

If a label comes out, the network path is proven — open the web page next and confirm the printer now appears in its dropdown instead of "No options".

A quick, protocol-only test (no label template needed)

~WC is a built-in ZPL system command that asks the printer to print its own configuration label — useful to confirm ZPL is understood at all, independent of any specific label layout:

bash
printf '~WC' | nc -w 3 <printer-ip> 9100
Troubleshooting a printer that prints blank

Some label printers support both direct thermal (heat-sensitive paper, no ribbon) and thermal transfer (plain labels + ribbon) modes. If the printer is configured for thermal transfer but no ribbon is loaded — or vice versa — it will accept the job and feed the label without any visible error, which looks identical to a software/ZPL problem. Before debugging the service or the web page, rule this out: check the printer's own media-type setting against what's actually loaded (consult your printer model's manual — this is usually changed via the vendor's configuration utility or a ^MTD / ^MTT ZPL command, not a hardware switch).

Uninstall
bash
make uninstall

Stops and removes the service and binary. /etc/zebra-browser-print/printers.json is left in place in case you reinstall later; delete it manually (sudo rm -rf /etc/zebra-browser-print) if you don't need it anymore.

Security notes
Listens on 127.0.0.1 only — nothing else on the network can reach it.
Runs unprivileged (nobody), no special device permissions needed.
CORS is wide open (Access-Control-Allow-Origin: *), matching how the real Zebra Browser Print agent behaves (it must accept calls from any customer site's JavaScript). This means any page open in a browser on this machine can submit a print job to the configured printer(s) — keep physical/remote access to this machine as controlled as you already do today.
License

GPLv3, inherited from the original project (not-Ryan/zebra-browser-print-linux). See LICENSE.md.

Português
Solução desenvolvida de forma independente para habilitar impressão em impressoras térmicas Zebra via IP a partir do navegador no Linux, contornando limitações de suporte oficial da Zebra Browser Print nesse ambiente.

Aviso: Este projeto não é afiliado, mantido ou endossado pela Zebra Technologies.

English
An independent solution to enable browser-based printing to Zebra thermal printers over IP on Linux, working around official Zebra Browser Print support limitations on this platform.

Disclaimer: This project is not affiliated with, maintained by, or endorsed by Zebra Technologies.

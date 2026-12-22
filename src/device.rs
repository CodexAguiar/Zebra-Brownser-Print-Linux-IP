use serde::{Deserialize, Serialize};
use std::io::Write as _;
use std::net::TcpStream;
use std::time::Duration;

/// A printer as advertised to the browser. Shape mirrors what the original
/// (USB-only) project used, since that shape is what the web page's
/// JavaScript (built against the real Zebra Browser Print agent) expects.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Device {
    pub name: String,
    pub uid: String,
    pub connection: Connect,
    pub provider: String,
    pub manufacturer: String,
    // Present when listing devices (/available), omitted when the browser
    // posts a device back to us (/write).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<u16>,
}

/// Replaces the original "usb://vendor:product/name" scheme with a plain
/// network address: "tcp://host:port". Zebra network printers accept raw
/// ZPL on a TCP socket (the de-facto "JetDirect" / port 9100 convention),
/// so no driver, CUPS, or USB access is needed.
#[derive(Debug, Clone)]
pub struct Connect {
    pub host: String,
    pub port: u16,
}

impl<'de> Deserialize<'de> for Connect {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let string = String::deserialize(deserializer)?;
        let rest = string
            .strip_prefix("tcp://")
            .ok_or_else(|| serde::de::Error::custom("connection must look like tcp://host:port"))?;
        let (host, port) = rest
            .rsplit_once(':')
            .ok_or_else(|| serde::de::Error::custom("connection must look like tcp://host:port"))?;
        let port: u16 = port
            .parse()
            .map_err(|_| serde::de::Error::custom("invalid port in connection string"))?;
        Ok(Connect {
            host: host.to_string(),
            port,
        })
    }
}

impl Serialize for Connect {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&format!("tcp://{}:{}", self.host, self.port))
    }
}

/// One entry of the printers config file.
#[derive(Deserialize, Debug, Clone)]
pub struct PrinterConfigEntry {
    pub name: String,
    pub ip: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default)]
    pub uid: Option<String>,
}

fn default_port() -> u16 {
    9100
}

/// Config path can be overridden with ZEBRA_PRINTERS_CONFIG; otherwise this
/// fixed, root-owned path is used (so a regular user's browser can read the
/// list via this daemon, but cannot edit which printers it trusts).
pub fn config_path() -> String {
    std::env::var("ZEBRA_PRINTERS_CONFIG")
        .unwrap_or_else(|_| "/etc/zebra-browser-print/printers.json".to_string())
}

pub fn load_config() -> Vec<PrinterConfigEntry> {
    let path = config_path();
    match std::fs::read_to_string(&path) {
        Ok(contents) => match serde_json::from_str(&contents) {
            Ok(entries) => entries,
            Err(e) => {
                eprintln!("zebra-browser-print-network: could not parse {path}: {e}");
                vec![]
            }
        },
        Err(e) => {
            eprintln!(
                "zebra-browser-print-network: could not read {path}: {e} (no printers configured yet)"
            );
            vec![]
        }
    }
}

impl Device {
    pub fn list() -> Vec<Self> {
        load_config()
            .into_iter()
            .enumerate()
            .map(|(i, p)| Device {
                connection: Connect {
                    host: p.ip.clone(),
                    port: p.port,
                },
                name: p.name,
                device_type: Some("printer".to_string()),
                uid: p.uid.unwrap_or_else(|| format!("NETPRN{i:04}")),
                provider: "zebra-browser-print-network".to_string(),
                manufacturer: "Zebra".to_string(),
                version: None,
            })
            .collect()
    }

    /// Opens a short-lived TCP connection to the printer. Zebra network
    /// printers want the ZPL and then the connection closed; they do not
    /// need to be "found" the way a USB device does.
    pub fn connect(&self) -> anyhow::Result<TcpStream> {
        let addr = format!("{}:{}", self.connection.host, self.connection.port);
        let stream = TcpStream::connect(&addr)
            .map_err(|e| anyhow::anyhow!("could not reach printer at {addr}: {e}"))?;
        stream.set_write_timeout(Some(Duration::from_secs(5)))?;
        Ok(stream)
    }
}

pub fn send_zpl(stream: &mut TcpStream, zpl: &str) -> anyhow::Result<()> {
    stream.write_all(zpl.as_bytes())?;
    stream.flush()?;
    Ok(())
}

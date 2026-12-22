install:
	cargo build --release
	sudo mv ./target/release/zebra-browser-print-network /usr/sbin/zebra-browser-print-network
	sudo mkdir -p /etc/zebra-browser-print
	sudo cp -n ./printers.json.example /etc/zebra-browser-print/printers.json
	sudo cp ./zebra-browser-print.service /etc/systemd/system/zebra-browser-print.service
	sudo systemctl daemon-reload
	sudo systemctl enable zebra-browser-print
	sudo systemctl start zebra-browser-print

uninstall:
	sudo systemctl stop zebra-browser-print
	sudo systemctl disable zebra-browser-print
	sudo rm -f /usr/sbin/zebra-browser-print-network
	sudo rm -f /etc/systemd/system/zebra-browser-print.service

# Does NOT remove /etc/zebra-browser-print/printers.json - your printer list
# is kept in case you reinstall.

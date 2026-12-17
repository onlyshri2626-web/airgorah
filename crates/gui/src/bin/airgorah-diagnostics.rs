use gtk4::prelude::*;
use gtk4::{Application, ApplicationWindow, Box, Button, Label, Orientation};
use std::process::Command;

fn read_diagnostics() -> Result<String, String> {
    let output = Command::new("iw")
        .arg("dev")
        .output()
        .map_err(|error| format!("Could not run iw: {error}"))?;

    if !output.status.success() {
        return Err(format!(
            "Could not list wireless interfaces: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let interfaces = parse_interfaces(&String::from_utf8_lossy(&output.stdout));

    if interfaces.is_empty() {
        return Ok("No wireless interfaces found.".to_owned());
    }

    interfaces
        .into_iter()
        .map(|interface| {
            let output = Command::new("iw")
                .args(["dev", &interface, "link"])
                .output()
                .map_err(|error| {
                    format!("{interface}: could not read connection status: {error}")
                })?;

            if !output.status.success() {
                return Err(format!(
                    "{interface}: could not read connection status: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ));
            }

            Ok(format_link_status(
                &interface,
                &String::from_utf8_lossy(&output.stdout),
            ))
        })
        .collect::<Result<Vec<_>, _>>()
        .map(|results| results.join("\n\n"))
}

fn parse_interfaces(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|line| line.trim().strip_prefix("Interface ").map(str::to_owned))
        .collect()
}

fn format_link_status(interface: &str, details: &str) -> String {
    let mut lines = vec![format!("Interface: {interface}")];

    if details.lines().any(|line| line.trim() == "Not connected.") {
        lines.push("Status: Not connected".to_owned());
    } else {
        lines.push("Status: Connected".to_owned());
        for line in details.lines().map(str::trim) {
            if let Some(ssid) = line.strip_prefix("SSID:") {
                let ssid = ssid.trim();
                lines.push(if ssid.is_empty() {
                    "Network name: hidden".to_owned()
                } else {
                    format!("Network name: {ssid}")
                });
            } else if line.starts_with("signal:") || line.starts_with("freq:") {
                lines.push(line.to_owned());
            }
        }
    }

    lines.join("\n")
}

fn main() {
    let application = Application::builder()
        .application_id("org.airgorah.Diagnostics")
        .build();

    application.connect_activate(|application| {
        let content = Box::new(Orientation::Vertical, 12);
        content.set_margin_top(18);
        content.set_margin_bottom(18);
        content.set_margin_start(18);
        content.set_margin_end(18);

        let heading = Label::new(Some("Local Wi-Fi connection diagnostics"));
        heading.set_xalign(0.0);

        let details = Label::new(None);
        details.set_xalign(0.0);
        details.set_yalign(0.0);
        details.set_selectable(true);
        details.set_wrap(true);

        let refresh = Button::with_label("Refresh");
        let refresh_details = details.clone();
        refresh.connect_clicked(move |_| {
            refresh_details.set_text(
                &read_diagnostics()
                    .unwrap_or_else(|error| format!("Diagnostics unavailable: {error}")),
            );
        });

        content.append(&heading);
        content.append(&details);
        content.append(&refresh);

        let window = ApplicationWindow::builder()
            .application(application)
            .title("Airgorah Diagnostics")
            .default_width(420)
            .default_height(240)
            .child(&content)
            .build();

        details.set_text(
            &read_diagnostics().unwrap_or_else(|error| format!("Diagnostics unavailable: {error}")),
        );
        window.present();
    });

    application.run();
}

#[cfg(test)]
mod tests {
    use super::{format_link_status, parse_interfaces};

    #[test]
    fn parses_wireless_interfaces_without_phy_entries() {
        let output = "phy#0\n\tInterface wlan0\n\t\ttype managed\n";
        assert_eq!(parse_interfaces(output), vec!["wlan0".to_owned()]);
    }

    #[test]
    fn formats_only_current_connection_details() {
        let details = "Connected to aa:bb:cc:dd:ee:ff (on wlan0)\n\tSSID: Home Wi-Fi\n\tfreq: 2437\n\tsignal: -47 dBm\n";
        let formatted = format_link_status("wlan0", details);

        assert!(formatted.contains("Network name: Home Wi-Fi"));
        assert!(formatted.contains("signal: -47 dBm"));
        assert!(!formatted.contains("aa:bb:cc:dd:ee:ff"));
    }

    #[test]
    fn reports_disconnected_interfaces() {
        assert_eq!(
            format_link_status("wlan0", "Not connected.\n"),
            "Interface: wlan0\nStatus: Not connected"
        );
    }
}

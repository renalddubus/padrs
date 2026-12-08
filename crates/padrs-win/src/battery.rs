//! Batterie des accessoires Bluetooth, via la propriété PnP « niveau de batterie ».
//! Selon l'appareil, la valeur peut être absente : le widget est alors vide.

#[derive(Debug, Clone, serde::Serialize)]
pub struct BatteryInfo {
    pub name: String,
    pub level: f64,
}

const SCRIPT: &str = r#"
$ErrorActionPreference='SilentlyContinue'
Get-PnpDevice -Class Bluetooth -PresentOnly | ForEach-Object {
  $p = Get-PnpDeviceProperty -InstanceId $_.InstanceId -KeyName '{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2'
  if ($p -and $p.Data -ne $null) { '{0}|{1}' -f $_.FriendlyName, $p.Data }
}
"#;

pub fn read() -> Vec<BatteryInfo> {
    let out = match crate::run_hidden("powershell.exe", &["-NoProfile", "-NonInteractive", "-Command", SCRIPT]) {
        Ok(o) => o,
        Err(_) => return vec![],
    };
    parse(&out)
}

fn parse(out: &str) -> Vec<BatteryInfo> {
    out.lines()
        .filter_map(|l| {
            let (name, lvl) = l.trim().rsplit_once('|')?;
            let level: f64 = lvl.trim().parse().ok()?;
            if (0.0..=100.0).contains(&level) && !name.is_empty() {
                Some(BatteryInfo { name: name.to_string(), level })
            } else {
                None
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn analyse_la_sortie() {
        let v = super::parse("Casque X|80\nvide|\nHors plage|400\n");
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].name, "Casque X");
    }
}

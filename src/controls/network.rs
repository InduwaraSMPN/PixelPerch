//! The Wi-Fi network's name, how the PC is online, and the mobile hotspot.

use windows::Networking::Connectivity::{ConnectionProfile, NetworkInformation, NetworkStatusChangedEventHandler};
use windows::Networking::NetworkOperators::{
    NetworkOperatorTetheringManager, TetheringCapability, TetheringOperationStatus, TetheringOperationalState,
};

fn internet() -> Option<ConnectionProfile> {
    NetworkInformation::GetInternetConnectionProfile().ok()
}

/// How this PC is online, as the dock's network button shows it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Link {
    /// On Wi-Fi, with Windows' signal bars (0 to 5).
    Wifi(u8),
    /// On a cable (or mobile broadband).
    Wired,
    Offline,
}

pub fn link() -> Link {
    let Some(p) = internet() else { return Link::Offline };
    if p.IsWlanConnectionProfile().unwrap_or(false) {
        let bars = p.GetSignalBars().ok().and_then(|b| b.Value().ok()).unwrap_or(5);
        return Link::Wifi(bars);
    }
    Link::Wired
}

/// Windows' signal bars (0 to 5) as one of the five Wi-Fi icons.
pub fn bars_index(bars: u8) -> usize {
    usize::from(bars.saturating_sub(1).min(4))
}

/// Calls `changed` (on a Windows thread) whenever the PC goes on or off
/// line or changes network; the token stops it (`unwatch`).
pub fn watch(changed: impl Fn() + Send + Sync + 'static) -> Option<i64> {
    let handler = NetworkStatusChangedEventHandler::new(move |_| {
        changed();
        Ok(())
    });
    NetworkInformation::NetworkStatusChanged(&handler).ok()
}

pub fn unwatch(token: i64) {
    let _ = NetworkInformation::RemoveNetworkStatusChanged(token);
}

/// The connected Wi-Fi network, shown under the Wi-Fi tile like Windows does.
pub fn wifi_name() -> Option<String> {
    let p = internet()?;
    if !p.IsWlanConnectionProfile().ok()? {
        return None;
    }
    p.ProfileName().ok().map(|s| s.to_string_lossy()).filter(|s| !s.is_empty())
}

fn tethering() -> Option<NetworkOperatorTetheringManager> {
    let p = internet()?;
    let cap = NetworkOperatorTetheringManager::GetTetheringCapabilityFromConnectionProfile(&p).ok()?;
    if cap != TetheringCapability::Enabled {
        return None;
    }
    NetworkOperatorTetheringManager::CreateFromConnectionProfile(&p).ok()
}

/// None when this PC (or its current connection) can't share a hotspot.
pub fn hotspot() -> Option<bool> {
    Some(tethering()?.TetheringOperationalState().ok()? == TetheringOperationalState::On)
}

pub fn set_hotspot(on: bool) -> Result<(), String> {
    let m = tethering().ok_or_else(|| "Mobile hotspot isn't available on this connection".to_string())?;
    let op = if on { m.StartTetheringAsync() } else { m.StopTetheringAsync() };
    let r = op.and_then(|op| op.join()).map_err(|e| e.message().to_string())?;
    match r.Status() {
        Ok(TetheringOperationStatus::Success) => Ok(()),
        _ => Err("Windows didn't change the mobile hotspot".into()),
    }
}

const MIRACAST_PROTOCOL: &str = "{0407d24e-53de-4c9a-9ba1-9ced54641188}";

/// Wireless displays Windows has found for casting.
pub fn cast_targets() -> Vec<String> {
    let aqs = format!("System.Devices.Aep.ProtocolId:=\"{MIRACAST_PROTOCOL}\"");
    let mut names: Vec<String> = super::bluetooth::aep_find(&aqs, &[])
        .iter()
        .filter_map(|d| d.Name().ok().map(|n| n.to_string_lossy()))
        .filter(|n| !n.is_empty())
        .collect();
    names.sort();
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_signal_bars_pick_one_of_five_wifi_icons() {
        assert_eq!([0, 1, 2, 3, 4, 5, 9].map(bars_index), [0, 0, 1, 2, 3, 4, 4]);
    }
}

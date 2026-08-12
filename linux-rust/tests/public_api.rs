use librepods::bluetooth::aacp::AACPManager as NestedAACPManager;
use librepods::{AACPManager, AirPodsNoiseControlMode, ControlCommandIdentifiers};

#[test]
fn public_api_is_available_without_application_feature() {
    let _root_manager = AACPManager::new();
    let _nested_manager = NestedAACPManager::new();
    let identifier = ControlCommandIdentifiers::ListeningMode;
    let mode = AirPodsNoiseControlMode::NoiseCancellation;

    assert_eq!(identifier as u8, 0x0D);
    assert_eq!(mode.to_byte(), 0x02);
}

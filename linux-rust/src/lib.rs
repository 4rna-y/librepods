//! Reusable Bluetooth and AACP support from LibrePods.
//!
//! The default build contains no GUI or tray initialization. Enable the
//! `application` feature only when building the LibrePods desktop executable.
//!
//! ```
//! use librepods::{AACPManager, ControlCommandIdentifiers};
//!
//! let _manager = AACPManager::new();
//! let _listening_mode = ControlCommandIdentifiers::ListeningMode;
//! ```

pub mod bluetooth;
pub mod devices;
pub mod utils;

#[cfg(feature = "application")]
#[doc(hidden)]
pub mod media_controller;
#[cfg(feature = "application")]
#[doc(hidden)]
pub mod ui;

pub use bluer::Address;
pub use bluetooth::aacp::{
    AACPEvent, AACPManager, AACPStateSnapshot, AirPodsLEKeys, AudioSource, AudioSourceType,
    BatteryComponent, BatteryInfo, BatteryStatus, ConnectedDevice, ControlCommandIdentifiers,
    ControlCommandStatus, EarDetectionStatus, ProximityKeyType, StemPressBudType, StemPressType,
};
pub use devices::enums::{AirPodsInformation, AirPodsNoiseControlMode};

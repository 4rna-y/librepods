# LibrePods Rust ライブラリ仕様

この文書は、`linux-rust` パッケージが外部 Rust crate に公開するライブラリ API の仕様を説明します。対象バージョンは `librepods 0.1.0` です。

LibrePods の Linux 向け Bluetooth / AACP 実装を、GUI、tray、PulseAudio 連携を起動せずに利用できます。既定 feature は headless library のみです。

## 1. パッケージ構成

| 項目 | 値 |
| --- | --- |
| Cargo package / crate 名 | `librepods` |
| Edition | Rust 2024 |
| library entry point | `src/lib.rs` |
| executable entry point | `src/main.rs` |
| 既定 feature | なし |
| desktop application feature | `application` |
| 主な非同期 runtime | Tokio |
| 対象 OS | Linux |
| ライセンス | リポジトリ既存の GPL ライセンス |

依存方向は次のとおりです。

```text
desktop application / UI（application feature）
                    ↓
          librepods library API
                    ↓
       Bluetooth Classic / AACP / ATT / LE
```

既定 feature では `iced`、tray、PulseAudio、GUI 初期化コードはコンパイルされず、アプリケーションも起動しません。

## 2. 依存関係への追加

隣接する checkout を利用する場合:

```toml
[dependencies]
librepods = { path = "../librepods/linux-rust" }
```

fork の `linux/rust` branch を Git dependency として利用する場合:

```toml
[dependencies]
librepods = {
    git = "https://github.com/4rna-y/librepods.git",
    branch = "linux/rust"
}
```

再現性が必要な場合は `branch` の代わりに、または `branch` とともに利用環境の lockfile で commit を固定してください。Git から取得する package はリポジトリ直下ではなく `linux-rust` にありますが、Cargo はリポジトリ内の package を検出します。

利用側が以下のように Tokio macro を使う場合は、利用側にも Tokio を追加します。

```toml
[dependencies]
librepods = { path = "../librepods/linux-rust" }
tokio = { version = "1", features = ["macros", "rt-multi-thread", "sync", "time"] }
```

desktop executable を依存側へ含める必要はありません。LibrePods 本体をビルドするときだけ次を使います。

```bash
cargo build --features application --bin librepods
```

## 3. 実行要件

- Linux の BlueZ と、Bluetooth adapter を操作できる権限が必要です。
- AirPods は事前に OS と pair 済みである必要があります。
- AACP は Bluetooth Classic L2CAP `SeqPacket`、PSM `0x1001` を使用します。
- ATT manager は Bluetooth Classic L2CAP、PSM `0x001F` を使用します。
- `connect` の接続 timeout は 10 秒です。
- 非同期 API は Tokio runtime 内で呼び出してください。
- `start_le_monitor` の auto-connect 経路は `bluetoothctl connect <MAC>` を子 process として実行する場合があります。

## 4. 公開 API の方針

通常のアプリケーションは crate root の re-export を使ってください。この経路は内部ディレクトリ構造に依存しない推奨 façade です。

```rust
use librepods::{
    AACPEvent,
    AACPManager,
    AACPStateSnapshot,
    Address,
    AirPodsNoiseControlMode,
    ControlCommandIdentifiers,
};
```

既存コードとの互換性と低レベル操作のため、module path も公開されています。

```rust
use librepods::bluetooth::aacp::AACPManager;
use librepods::bluetooth::att::{ATTHandles, ATTManager};
use librepods::bluetooth::le::{LEEvent, start_le_monitor};
```

crate root から re-export される型は次のとおりです。

- `Address`
- `AACPManager`, `AACPEvent`, `AACPStateSnapshot`
- `ControlCommandIdentifiers`, `ControlCommandStatus`
- `AirPodsNoiseControlMode`, `AirPodsInformation`, `AirPodsLEKeys`
- `BatteryInfo`, `BatteryComponent`, `BatteryStatus`
- `EarDetectionStatus`
- `AudioSource`, `AudioSourceType`
- `ConnectedDevice`
- `ProximityKeyType`
- `StemPressType`, `StemPressBudType`

`0.1.x` の pre-1.0 API であるため、将来の minor version で破壊的変更が起こらないことまでは保証しません。新規コードでは crate root の façade を優先してください。

## 5. AACPManager

`AACPManager` は AACP connection、送受信 task、受信済み状態、購読 channel を保持します。`Clone` と `Default` を実装しています。clone は独立した connection ではなく、内部状態と task 集合を共有します。

### 5.1 基本的な接続

```rust,no_run
use std::time::Duration;

use librepods::{AACPManager, Address};
use tokio::time::sleep;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let address: Address = "00:11:22:33:44:55".parse()?;
    let mut manager = AACPManager::new();

    manager.connect(address).await?;
    manager.send_handshake().await?;
    sleep(Duration::from_millis(300)).await;
    manager.send_set_feature_flags_packet().await?;
    sleep(Duration::from_millis(300)).await;
    manager.send_notification_request().await?;

    Ok(())
}
```

LibrePods application と同じ初期化順序は次のとおりです。

1. `connect`
2. `send_handshake`
3. `send_set_feature_flags_packet`
4. `send_notification_request`
5. 必要なら `send_proximity_keys_request`

現在の application は handshake と feature flags、feature flags と notification request の間にそれぞれ約 300 ms の待機を入れています。ライブラリはこの待機を自動挿入しないため、互換性を優先する利用側は同じ pacing を行ってください。

### 5.2 メソッド一覧

| メソッド | 概要 |
| --- | --- |
| `new() -> Self` | manager を生成し、保存済み device 情報を読み込みます。Bluetooth 接続は行いません。 |
| `connect(&mut self, Address) -> bluer::Result<()>` | AirPods の AACP L2CAP socket に接続し、送受信 task を開始します。 |
| `snapshot(&self) -> AACPStateSnapshot` | 現在の受信状態を非同期で clone して返します。 |
| `blocking_snapshot(&self) -> AACPStateSnapshot` | 同じ状態を同期的に返します。Tokio async context 内では `snapshot` を推奨します。 |
| `set_event_channel(&self, UnboundedSender<AACPEvent>)` | 全般イベントの送信先を設定します。再設定すると以前の送信先を置換します。 |
| `subscribe_to_control_command(...)` | identifier 単位の値更新を購読します。複数購読可。既知の現在値があれば登録直後に送信します。 |
| `send_handshake()` | AACP handshake packet を送信します。 |
| `send_set_feature_flags_packet()` | LibrePods が使用している固定 feature flags を送信します。flags 値を引数で変更する API ではありません。 |
| `send_notification_request()` | 全 notification を要求します。 |
| `send_proximity_keys_request(Vec<ProximityKeyType>)` | IRK / encryption key を要求します。 |
| `send_control_command(identifier, value)` | control command を送信します。 |
| `send_rename_packet(name)` | device rename packet を送信します。 |
| `send_media_information_new_device(self_mac, target_mac)` | 新規 device 向け Smart Routing media 情報を送信します。 |
| `send_media_information(self_mac, target_mac, streaming)` | streaming 状態を含む Smart Routing media 情報を送信します。 |
| `send_hijack_request(target_mac)` | Smart Routing ownership 要求を送信します。 |
| `send_smart_routing_show_ui(target_mac)` | nearby UI 表示用 Smart Routing packet を送信します。 |
| `send_hijack_reversed(target_mac)` | reverse ownership/UI packet を送信します。 |
| `send_add_tipi_device(self_mac, target_mac)` | TIPI device 追加 packet を送信します。 |

送信系メソッドは接続前、または送信 task 終了後には `NotConnected` 相当の `bluer::Error` を返します。

`send_control_command` は値の先頭 4 byte を使用し、4 byte 未満は `0x00` で padding します。5 byte 目以降は送信されません。

### 5.3 Listening Mode

```rust,no_run
use librepods::{
    AACPManager,
    AirPodsNoiseControlMode,
    ControlCommandIdentifiers,
};

async fn set_noise_cancellation(
    manager: &AACPManager,
) -> Result<(), Box<dyn std::error::Error>> {
    let mode = AirPodsNoiseControlMode::NoiseCancellation;
    manager
        .send_control_command(
            ControlCommandIdentifiers::ListeningMode,
            &[mode.to_byte()],
        )
        .await?;
    Ok(())
}
```

| `AirPodsNoiseControlMode` | byte |
| --- | --- |
| `Off` | `0x01` |
| `NoiseCancellation` | `0x02` |
| `Transparency` | `0x03` |
| `Adaptive` | `0x04` |

`from_byte` は未知値を `Off` として扱います。

### 5.4 Conversation Awareness

```rust,no_run
use librepods::{AACPManager, ControlCommandIdentifiers};

async fn set_conversation_awareness(
    manager: &AACPManager,
    enabled: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    manager
        .send_control_command(
            ControlCommandIdentifiers::ConversationDetectConfig,
            &[u8::from(enabled)],
        )
        .await?;
    Ok(())
}
```

既存実装では `0x01` を有効、`0x00` を無効として送信します。同じ方法で `AdaptiveVolumeConfig`、`AllowOffOption` など、既存 identifier の値を送信できます。値の意味は AirPods model / firmware に依存する場合があります。

### 5.5 Control command identifiers

| Variant | ID | Variant | ID |
| --- | ---: | --- | ---: |
| `MicMode` | `0x01` | `ButtonSendMode` | `0x05` |
| `OwnsConnection` | `0x06` | `EarDetectionConfig` | `0x0A` |
| `ListeningMode` | `0x0D` | `VoiceTrigger` | `0x12` |
| `SingleClickMode` | `0x14` | `DoubleClickMode` | `0x15` |
| `ClickHoldMode` | `0x16` | `DoubleClickInterval` | `0x17` |
| `ClickHoldInterval` | `0x18` | `ListeningModeConfigs` | `0x1A` |
| `OneBudAncMode` | `0x1B` | `CrownRotationDirection` | `0x1C` |
| `AutoAnswerMode` | `0x1E` | `ChimeVolume` | `0x1F` |
| `AutomaticConnectionConfig` | `0x20` | `VolumeSwipeInterval` | `0x23` |
| `CallManagementConfig` | `0x24` | `VolumeSwipeMode` | `0x25` |
| `AdaptiveVolumeConfig` | `0x26` | `SoftwareMuteConfig` | `0x27` |
| `ConversationDetectConfig` | `0x28` | `Ssl` | `0x29` |
| `HearingAid` | `0x2C` | `AutoAncStrength` | `0x2E` |
| `HpsGainSwipe` | `0x2F` | `HrmState` | `0x30` |
| `InCaseToneConfig` | `0x31` | `SiriMultitoneConfig` | `0x32` |
| `HearingAssistConfig` | `0x33` | `AllowOffOption` | `0x34` |
| `SleepDetectionConfig` | `0x35` | `AllowAutoConnect` | `0x36` |
| `StemConfig` | `0x39` |  |  |

プロトコル調査上の値表は [`../docs/control_commands.md`](../docs/control_commands.md) も参照してください。

## 6. イベントと状態取得

### 6.1 AACPEvent

```rust,no_run
use librepods::{AACPEvent, AACPManager};
use tokio::sync::mpsc;

async fn install_event_handler(manager: &AACPManager) {
    let (tx, mut rx) = mpsc::unbounded_channel();
    manager.set_event_channel(tx).await;

    tokio::spawn(async move {
        while let Some(event) = rx.recv().await {
            match event {
                AACPEvent::BatteryInfo(batteries) => {
                    println!("battery update: {batteries:?}");
                }
                AACPEvent::ControlCommand(status) => {
                    println!("{}: {:02x?}", status.identifier, status.value);
                }
                _ => {}
            }
        }
    });
}
```

| Variant | payload / 意味 |
| --- | --- |
| `BatteryInfo(Vec<BatteryInfo>)` | component ごとの battery 状態 |
| `ControlCommand(ControlCommandStatus)` | identifier と raw value |
| `EarDetection(old, new)` | 更新前後の装着状態 |
| `ConversationalAwareness(u8)` | Conversation Awareness の raw status |
| `AirPodsInformation(Box<AirPodsInformation>)` | model、serial、firmware、LE key 等の device 情報 |
| `ProximityKeys(Vec<(u8, Vec<u8>)>)` | key type byte と key data |
| `AudioSource(AudioSource)` | 現在の audio source |
| `ConnectedDevices(old, new)` | Smart Routing 接続 device の更新前後 |
| `OwnershipToFalseRequest` | ownership 解放要求 |
| `StemPress(StemPressType, StemPressBudType)` | stem 操作種別と左右 |

全般 event channel は manager あたり 1 個です。新しい `set_event_channel` 呼び出しは既存 channel を置換します。特定 control command は `subscribe_to_control_command` で複数 receiver へ個別配信できます。

### 6.2 AACPStateSnapshot

`snapshot().await` は次の field を持つ一貫した時点の clone を返します。

| Field | 型 | 意味 |
| --- | --- | --- |
| `control_command_statuses` | `Vec<ControlCommandStatus>` | 受信済み command 値 |
| `owns_connection` | `bool` | ownership 状態 |
| `connected_devices` | `Vec<ConnectedDevice>` | Smart Routing device 一覧 |
| `audio_source` | `Option<AudioSource>` | 現在の audio source |
| `battery_info` | `Vec<BatteryInfo>` | 最新 battery 情報 |
| `conversational_awareness_status` | `u8` | raw Conversation Awareness status |
| `ear_detection_status` | `Vec<EarDetectionStatus>` | 左右の最新装着状態 |
| `information` | `Option<AirPodsInformation>` | device 情報。保存済み情報または受信情報 |

### 6.3 値型

`BatteryInfo` は `component`, `level`, `status` を持ちます。`level` は受信した `u8` の percentage 値です。

| Enum | 値 |
| --- | --- |
| `BatteryComponent` | `Headphone = 1`, `Right = 2`, `Left = 4`, `Case = 8` |
| `BatteryStatus` | `Charging = 1`, `NotCharging = 2`, `Disconnected = 4` |
| `EarDetectionStatus` | `InEar = 0`, `OutOfEar = 1`, `InCase = 2`, `Disconnected = 3` |
| `AudioSourceType` | `None = 0`, `Call = 1`, `Media = 2` |
| `ProximityKeyType` | `Irk = 1`, `EncKey = 4` |
| `StemPressType` | `SinglePress = 5`, `DoublePress = 6`, `TriplePress = 7`, `LongPress = 8` |
| `StemPressBudType` | `Left = 1`, `Right = 2` |

## 7. 低レベル Bluetooth API

これらは crate root façade ではなく module path から利用します。

### 7.1 Discovery

```rust
use librepods::bluetooth::discovery::{
    find_connected_airpods,
    find_other_managed_devices,
};
```

- `find_connected_airpods(&bluer::Adapter)` は接続済み device の UUID を調べ、AirPods service UUID を持つ最初の device を返します。
- `find_other_managed_devices(&bluer::Adapter, Vec<String>)` は指定 MAC 一覧に含まれる接続済み device を返します。
- 対象がない場合はいずれも `NotFound` 相当の `bluer::Error` を返します。

### 7.2 ATTManager

```rust,no_run
use librepods::{Address, bluetooth::att::{ATTHandles, ATTManager}};

async fn read_transparency(
    address: Address,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut manager = ATTManager::new();
    manager.connect(address).await?;
    Ok(manager.read(ATTHandles::AirPodsTransparency).await?)
}
```

`ATTManager` は `new`, `connect`, `register_listener`, `enable_notifications`, `read`, `write` を公開します。既知の handle は次のとおりです。

| Handle | 値 |
| --- | ---: |
| `AirPodsTransparency` | `0x0018` |
| `AirPodsLoudSoundReduction` | `0x001B` |
| `AirPodsHearingAid` | `0x002A` |
| `NothingEverything` | `0x8002` |
| `NothingEverythingRead` | `0x8005` |

ATT response timeout は 5 秒です。`enable_notifications` は AirPods の 3 handle に対応します。Nothing 用 handle を渡すと CCCD が定義されていないため panic します。

### 7.3 LE monitor

```rust,no_run
use librepods::bluetooth::le::{LEEvent, start_le_monitor};
use tokio::sync::mpsc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (tx, mut rx) = mpsc::unbounded_channel();

    tokio::spawn(async move {
        while let Some(LEEvent::BatteryInfo { airpods_mac, batteries }) = rx.recv().await {
            println!("{airpods_mac}: {batteries:?}");
        }
    });

    start_le_monitor(tx).await?;
    Ok(())
}
```

`start_le_monitor` は Apple manufacturer data を監視し、保存済み IRK で resolvable private address を照合し、保存済み encryption key で battery payload を復号します。関数は monitor loop が終わるまで戻りません。別 task で実行するか、アプリケーションの主処理として await してください。

接続状態と preference によって `bluetoothctl connect` を実行する可能性があります。この API は純粋な packet parser ではなく、Bluetooth adapter の power 操作と外部 process 実行を含む Linux system API です。

### 7.4 DeviceManagers

`librepods::bluetooth::managers::DeviceManagers` は `AACPManager` と `ATTManager` を `Arc` でまとめる任意の container です。`with_aacp`, `with_att`, `with_both`, setter、getter を公開します。AACP の利用に必須ではありません。

## 8. 永続化と副作用

`AACPManager::new` は保存済み device 情報を次の JSON から同期的に読み込みます。ファイルがない、または JSON が不正な場合は空の一覧として扱います。

```text
$XDG_DATA_HOME/librepods/devices.json
```

`XDG_DATA_HOME` が未設定の場合:

```text
$HOME/.local/share/librepods/devices.json
```

AACP で device information / proximity keys を受信すると、この情報が更新されます。親 directory は必要に応じて作成されます。LE monitor はさらに以下を参照します。

```text
$XDG_CONFIG_HOME/librepods/preferences.json
```

`XDG_CONFIG_HOME` が未設定の場合は `$HOME/.config/librepods/preferences.json` です。`autoConnect` が未設定の場合は `true` として扱われます。

## 9. Error、並行性、lifecycle

- Bluetooth / AACP / ATT API の主な戻り値は `bluer::Result<T>` です。
- `AACPManager` / `ATTManager` の接続ごとに送信 task と受信 task が生成されます。
- manager clone は内部 `Arc<Mutex<_>>` を共有するため、複数 task から状態取得や送信ができます。
- 1 manager につき 1 接続として使用してください。現在は明示的な `disconnect` / reconnect lifecycle API を公開していません。
- remote disconnect、socket error、manager の drop で通信は終了します。
- `blocking_snapshot` は Tokio mutex の blocking lock を使います。非同期 task 内からは `snapshot().await` を利用してください。
- Smart Routing 系 API の MAC address 引数は `AA:BB:CC:DD:EE:FF` 形式を前提とします。現在の実装は不正な hex segment で panic するため、呼び出し側で検証してください。
- `send_rename_packet` の名前長は protocol 上 1 byte に格納されます。長い名前や device / firmware が受け付けない文字列を渡さないでください。
- protocol 値と対応機能は AirPods model / firmware によって異なる可能性があります。実 device を使う操作では、現在値を event または snapshot で確認してください。

## 10. 最小の完全例

```rust,no_run
use std::time::Duration;

use librepods::{
    AACPEvent,
    AACPManager,
    Address,
    AirPodsNoiseControlMode,
    ControlCommandIdentifiers,
    ProximityKeyType,
};
use tokio::{sync::mpsc, time::sleep};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let address: Address = "00:11:22:33:44:55".parse()?;
    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let mut manager = AACPManager::new();

    manager.set_event_channel(event_tx).await;
    tokio::spawn(async move {
        while let Some(event) = event_rx.recv().await {
            if let AACPEvent::BatteryInfo(battery) = event {
                println!("{battery:?}");
            }
        }
    });

    manager.connect(address).await?;
    manager.send_handshake().await?;
    sleep(Duration::from_millis(300)).await;
    manager.send_set_feature_flags_packet().await?;
    sleep(Duration::from_millis(300)).await;
    manager.send_notification_request().await?;
    manager
        .send_proximity_keys_request(vec![ProximityKeyType::Irk, ProximityKeyType::EncKey])
        .await?;

    manager
        .send_control_command(
            ControlCommandIdentifiers::ListeningMode,
            &[AirPodsNoiseControlMode::Transparency.to_byte()],
        )
        .await?;

    let state = manager.snapshot().await;
    println!("latest state: {state:?}");
    Ok(())
}
```

## 11. Build と確認

library の確認:

```bash
cargo check
cargo build
cargo test
cargo clippy --all-targets
```

desktop application を含む確認:

```bash
cargo check --features application --all-targets
cargo build --features application --bin librepods
cargo test --features application --all-targets
cargo clippy --features application --all-targets
```

Rust API の生成ドキュメント:

```bash
cargo doc --no-deps --open
```

## 12. 現在の制約

- Linux / BlueZ 専用です。
- AirPods への実接続には Bluetooth 権限と正しい system configuration が必要です。
- library API 自体は実機を所有せず、pairing UI や権限昇格を提供しません。
- 明示的な disconnect API はありません。
- feature flags packet は現在固定値です。
- control command の多くは raw byte 値を受け取ります。型付き wrapper があるのは Listening Mode です。
- Smart Routing API の一部 payload は既存 LibrePods の挙動をそのまま公開しており、汎用 builder ではありません。
- library を dependency として利用するだけでは GUI、tray、media controller は初期化されません。

元プロジェクトの著作権表示とライセンス条件は変更していません。利用・再配布時はリポジトリ直下の `LICENSE` と関連する表示を確認してください。

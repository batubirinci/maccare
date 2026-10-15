#[allow(dead_code)]
#[path = "../src/system_metrics.rs"]
mod system_metrics;

use system_metrics::{BatteryInfo, Recommendation, parse_battery_plist, recommendation_for_disk};

const SAMPLE_BATTERY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>AppleRawCurrentCapacity</key>
	<integer>4048</integer>
	<key>AppleRawMaxCapacity</key>
	<integer>4400</integer>
	<key>DesignCapacity</key>
	<integer>5103</integer>
	<key>MaxCapacity</key>
	<integer>4400</integer>
	<key>CycleCount</key>
	<integer>187</integer>
	<key>Temperature</key>
	<integer>3030</integer>
	<key>ExternalConnected</key>
	<true/>
</dict>
</plist>"#;

#[test]
fn battery_plist_sample_parses_health_cycles_and_temperature() {
    let battery = parse_battery_plist(SAMPLE_BATTERY).expect("sample parses");
    assert_eq!(battery.cycle_count, Some(187));
    assert_eq!(battery.health_percent, Some(86)); // 4400/5103
    assert_eq!(battery.level_percent, Some(92)); // 4048/4400
    let temperature = battery.temperature_c.expect("temperature present");
    assert!((temperature - 29.85).abs() < 0.2, "got {temperature}");
}

#[test]
fn partial_battery_plist_keeps_available_fields_only() {
    let partial = r#"<plist version="1.0"><dict>
        <key>CycleCount</key><integer>42</integer>
    </dict></plist>"#;
    let battery = parse_battery_plist(partial).expect("partial parses");
    assert_eq!(battery.cycle_count, Some(42));
    assert_eq!(battery.health_percent, None);
    assert_eq!(battery.level_percent, None);
    assert_eq!(battery.temperature_c, None);
    assert_eq!(
        battery,
        BatteryInfo {
            cycle_count: Some(42),
            ..Default::default()
        }
    );
}

#[test]
fn broken_battery_plist_returns_none() {
    assert!(parse_battery_plist("bu bir plist degil").is_none());
    assert!(parse_battery_plist("<plist version=\"1.0\"><dict></dict></plist>").is_none());
}

#[test]
fn disk_recommendations_trigger_above_threshold_only() {
    assert_eq!(
        recommendation_for_disk(90),
        Some(Recommendation::CleanClutter)
    );
    assert_eq!(recommendation_for_disk(84), None);
    assert_eq!(recommendation_for_disk(50), None);
}

use toastbar::updates;

#[test]
fn version_comparison_matches_csharp_expectations() {
    assert!(updates::is_newer_version("0.4.9", "0.4.8"));
    assert!(updates::is_newer_version("0.5.0", "0.4.8"));
    assert!(updates::is_newer_version("1.0.0", "0.4.8"));
    assert!(!updates::is_newer_version("0.4.8", "0.4.8"));
    assert!(!updates::is_newer_version("0.4.7", "0.4.8"));
    assert!(!updates::is_newer_version("garbage", "0.4.8"));
    assert!(!updates::is_newer_version("0.4.9", "garbage"));
    assert!(updates::is_newer_version("v0.4.9", "0.4.8"));
    assert_eq!(updates::tag_version("v0.4.9"), Some("0.4.9".into()));
    assert_eq!(updates::tag_version("v1.2"), None);
}

#[test]
fn setup_asset_selection() {
    let release: serde_json::Value = serde_json::from_str(
        r#"{"tag_name":"v0.4.9","assets":[
            {"name":"ToastBar-0.4.9-Setup.exe","browser_download_url":"urn:toastbar:setup"},
            {"name":"ToastBar-0.4.9-Portable.zip","browser_download_url":"urn:toastbar:portable"}
        ]}"#,
    )
    .unwrap();
    assert_eq!(
        updates::find_setup_asset_url(&release, "0.4.9"),
        Some("urn:toastbar:setup".into())
    );

    let empty: serde_json::Value = serde_json::from_str(r#"{"assets":[]}"#).unwrap();
    assert_eq!(updates::find_setup_asset_url(&empty, "0.4.9"), None);
}

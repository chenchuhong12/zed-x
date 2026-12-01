use settings_content::{InterfaceLanguage, UserSettingsContent};
use strum::VariantNames as _;

#[test]
fn interface_language_round_trips_in_user_settings() -> anyhow::Result<()> {
    assert_eq!(InterfaceLanguage::default(), InterfaceLanguage::English);
    assert_eq!(InterfaceLanguage::VARIANTS, ["English", "简体中文"]);

    for (code, language, label) in [
        ("en", InterfaceLanguage::English, "File"),
        ("zh-CN", InterfaceLanguage::SimplifiedChinese, "文件"),
    ] {
        let settings: UserSettingsContent =
            serde_json::from_value(serde_json::json!({"interface_language": code}))?;
        assert_eq!(settings.content.interface_language, Some(language));
        assert_eq!(language.text("File", "文件"), label);
        assert_eq!(serde_json::to_value(settings)?["interface_language"], code);
    }
    Ok(())
}

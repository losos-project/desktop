use super::*;

#[test]
fn endings_come_from_the_app_and_from_macos() {
    let text = br#"<?xml version="1.0"?><plist version="1.0"><dict>
        <key>CFBundleDocumentTypes</key><array>
            <dict><key>CFBundleTypeExtensions</key><array><string>TXT</string><string>*</string></array></dict>
            <dict><key>LSItemContentTypes</key><array>
                <string>org.openxmlformats.wordprocessingml.document</string>
                <string>org.example.note</string><string>public.folder</string>
            </array></dict>
        </array>
        <key>UTExportedTypeDeclarations</key><array><dict>
            <key>UTTypeIdentifier</key><string>org.example.note</string>
            <key>UTTypeTagSpecification</key>
            <dict><key>public.filename-extension</key><string>note</string></dict>
        </dict></array></dict></plist>"#;
    let app = std::env::temp_dir().join(format!("documents-{}.app", std::process::id()));
    std::fs::create_dir_all(app.join("Contents")).unwrap();
    std::fs::write(app.join("Contents/Info.plist"), text).unwrap();
    let opens = Documents::of(&app);
    std::fs::remove_dir_all(&app).unwrap();
    assert_eq!(opens, [".docx", ".note", ".txt"]);
}

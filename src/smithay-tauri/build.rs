fn main() {
    println!("cargo:rerun-if-changed=ui/dist");

    let result = tauri_build::try_build(
        tauri_build::Attributes::new().plugin(
            "smithay-tauri",
            tauri_build::InlinedPlugin::new()
                .commands(&["windows", "outputs", "focus", "close", "spawn", "screenshot"])
                .default_permission(tauri_build::DefaultPermissionRule::AllowAllCommands),
        ),
    );

    if let Err(error) = result {
        println!("cargo:warning=failed to run tauri-build: {error}");
        std::process::exit(1);
    }
}

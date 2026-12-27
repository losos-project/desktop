use super::*;

const HASH: &str = "0c0x1c0lyb5dh3dkw4mv1bmp8vd6gn8f";
const NAR: &str = "1w1fff338fvdw53sqgamddn1b2xgds473pv6y13gizdbqjv4i5p3.nar.xz";

#[test]
fn cache_info_is_static() {
    assert_eq!(
        plan("/nix-cache-info"),
        format!("static text/x-nix-cache-info\n{CACHE_INFO}")
    );
}

#[test]
fn a_narinfo_and_its_nar_map_to_one_artifact() {
    assert_eq!(
        plan(&format!("/{HASH}.narinfo")),
        format!("layer nix-cache {HASH} {HASH}.narinfo narinfo")
    );
    assert_eq!(
        plan(&format!("/nar/{HASH}/{NAR}")),
        format!("layer nix-cache {HASH} {NAR} redirect")
    );
}

#[test]
fn release_files_come_from_the_moving_tag() {
    assert_eq!(
        plan("/updates/nightly/x86_64/SHA256SUMS"),
        "layer images nightly-x86_64 SHA256SUMS inline"
    );
    assert_eq!(
        plan("/updates/stable/x86_64/losos-desktop_1.2_x86_64.efi"),
        "layer images stable-x86_64 losos-desktop_1.2_x86_64.efi redirect"
    );
}

#[test]
fn a_build_cache_part_is_a_layer_of_its_arch_tag() {
    assert_eq!(
        plan("/build-cache/losos/x86_64/ccache.tar.zst.part-00"),
        "layer losos-ccache x86_64 ccache.tar.zst.part-00 redirect"
    );
    assert_eq!(
        plan("/build-cache/losos/x86_64/ccache.tar.zst.part-07"),
        "layer losos-ccache x86_64 ccache.tar.zst.part-07 redirect"
    );
}

#[test]
fn the_flatpak_index_lists_both_packages() {
    let plan = plan("/flatpak/index/static");
    assert!(plan.starts_with("flatpak-index losos "), "{plan}");
    assert!(
        plan.contains("losos-project/losos-desktop/flatpak:platform-x86_64:amd64"),
        "{plan}"
    );
    assert!(
        plan.contains("losos-project/derisk/flatpak:derisk-files-x86_64:amd64"),
        "{plan}"
    );
    assert!(
        plan.contains("losos-project/losos-desktop/flatpak:losos-danube-x86_64:amd64"),
        "{plan}"
    );
}

#[test]
fn flatpak_objects_are_by_digest_in_either_package() {
    let digest = format!("sha256:{}", "a".repeat(64));
    for what in ["manifests", "blobs"] {
        assert_eq!(
            plan(&format!("/flatpak/v2/losos/{what}/{digest}")),
            format!(
                "registry {what} {digest} losos-project/losos-desktop/flatpak,losos-project/derisk/flatpak"
            )
        );
    }
}

#[test]
fn crafted_paths_find_nothing() {
    for path in [
        "/",
        "/v2/_catalog",
        "/../etc/passwd.narinfo",
        "/0c0x1c0lyb5dh3dkw4mv1bmp8vd6gn8e.narinfo", // 'e' is not base 32
        "/0c0x1c0lyb5dh3dkw4mv1bmp8vd6gn8.narinfo",  // 31 characters
        &format!("/nar/{HASH}/../x.nar"),
        &format!("/nar/{HASH}/{NAR}/more"),
        &format!("/nar/{HASH}/abc.tar"),
        "/updates/nightly/aarch64/SHA256SUMS",
        "/flasher/nightly/x86_64/SHA256SUMS",
        "/updates/Nightly/x86_64/SHA256SUMS",
        "/updates/nightly/x86_64/.hidden",
        "/updates/nightly/x86_64/a%2Fb",
        "/updates/nightly%20x/x86_64/SHA256SUMS",
        "/build-cache/other/x86_64/ccache.tar.zst.part-00",
        "/build-cache/losos/riscv64/ccache.tar.zst.part-00",
        "/build-cache/losos/x86_64/ccache.tar.zst.part-0",
        "/build-cache/losos/x86_64/ccache.tar.zst.part-000",
        "/build-cache/losos/x86_64/ccache.tar.zst.part-0a",
        "/build-cache/losos/x86_64/../x86_64/ccache.tar.zst.part-00",
        "/build-cache/losos/x86_64",
        "/build-cache/uranium/x86_64/ccache.tar.zst.part-00",
        &format!("/flatpak/v2/uranium/blobs/sha256:{}", "a".repeat(64)),
        &format!("/flatpak/v2/losos/blobs/sha256:{}", "g".repeat(64)),
        "/flatpak/v2/losos/manifests/latest",
        "/flatpak/v2/losos/tags/list",
        "/flatpak/index/other",
    ] {
        assert!(
            plan(path).starts_with("missing "),
            "{path} -> {}",
            plan(path)
        );
    }
}

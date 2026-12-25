//! The values the unit copies for the service, which has no capabilities and
//! may not read them itself (nixos/modules/services.nix).

use std::fs;

use losos_security::attr::{Attr, AttrResult};
use losos_security::checks::{self, Context};

fn bpf_jit(context: &Context) -> Attr {
    checks::run(context)
        .into_iter()
        .find(|attr| attr.appstream_id.ends_with("BpfJitHarden"))
        .unwrap()
}

#[test]
fn a_value_the_kernel_keeps_from_the_service_is_read_from_the_units_copy() {
    let root = std::env::temp_dir().join(format!("losos-security-copies-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    // There, and not readable: a folder is, whoever runs the test.
    fs::create_dir_all(root.join("proc/sys/net/core/bpf_jit_harden")).unwrap();
    let context = Context::new(&root);
    let without = bpf_jit(&context);
    assert!(!without.success);
    assert!(
        without.evidence.ends_with("cannot be read"),
        "{}",
        without.evidence
    );

    let copy = root.join("run/losos-security/net.core.bpf_jit_harden");
    fs::create_dir_all(copy.parent().unwrap()).unwrap();
    fs::write(&copy, "2\n").unwrap();
    let with = bpf_jit(&context);
    assert!(with.success, "{}", with.evidence);
    assert_eq!(with.result, AttrResult::Enabled);

    // Off is off in the copy too.
    fs::write(&copy, "0\n").unwrap();
    assert!(!bpf_jit(&context).success);
    fs::remove_dir_all(&root).unwrap();
}

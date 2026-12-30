# The bridge between a LosOS box's LosOS Login and systemd-homed: company
# accounts that log in with their LosOS Login password and become homed
# records here (nixos/modules/company.nix, docs/company.md). Beside it is
# `losos-account`, which changes everyone else's (docs/users.md).
#
# Built from two crates: src/losos-login-bridge is the command (join, leave,
# the join service) and what decides about a login, and src/losos-login-pam is
# the PAM module, a cdylib installed where PAM stacks name it. The workspace's
# Cargo.lock pins every crate (workspace.nix).
{
  lib,
  losos-workspace,
  rustPlatform,
  pam,
}:

losos-workspace.member {
  pname = "losos-login-bridge";
  version = "0.1.0";
  cargoExtraArgs = "--offline -p losos-login-bridge -p losos-login-pam";

  # losos-login-pam's build.rs generates its bindings from Linux-PAM's headers.
  nativeBuildInputs = [ rustPlatform.bindgenHook ];
  buildInputs = [ pam ];

  # The login's judgement with homed and LosOS Login stood in for, and
  # what LosOS Login's and userdb's answers mean; no box or homed needed.
  # The built module is loaded by the real libpam (tests/libpam.rs).
  # nixos/tests/company.nix logs in against a stand-in LosOS Login.
  doCheck = true;

  postInstall = ''
    # postInstall runs in the workspace root, not in the crate.
    install -Dm444 src/losos-login-bridge/org.losos.login-bridge.policy \
      $out/share/polkit-1/actions/org.losos.login-bridge.policy
    mkdir -p $out/lib/security
    mv $out/lib/liblosos_login_pam.so $out/lib/security/pam_losos_login.so
    # losos-admin-call's to run (nixos/modules/accounts.nix), not a person's.
    mkdir -p $out/libexec
    mv $out/bin/losos-account $out/libexec/
    # The rlib half is for the crate's own test alone.
    rm -f $out/lib/*.rlib
  '';

  meta = {
    description = "Log in with a LosOS box's LosOS Login account, kept as a systemd-homed record";
    license = lib.licenses.agpl3Plus;
    platforms = lib.platforms.linux;
    mainProgram = "losos-login-bridge";
  };
}

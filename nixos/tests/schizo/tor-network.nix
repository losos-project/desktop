# The Tor network of the schizo mode test (../schizo.nix): its authority's keys,
# and the configuration of the authority and the two relays.
{
  lib,
  hostPkgs,
  internetIp,
}:

let
  authOrPort = 5000;
  dirPort = 7000;

  # The test network's authority keys, made once at build time, and the
  # line every Tor here is told about it with.
  network =
    hostPkgs.runCommand "tor-test-network"
      {
        nativeBuildInputs = [
          hostPkgs.tor
          hostPkgs.gawk
        ];
      }
      ''
        export HOME=$TMPDIR
        mkdir -p $out/auth/keys
        cd $out/auth/keys
        echo "" | tor-gencert --create-identity-key -m 12 -a ${internetIp}:${toString dirPort} --passphrase-fd 0
        v3=$(awk '/^fingerprint/ { print $2 }' authority_certificate)
        cd $out
        tor --list-fingerprint --DataDirectory $out/auth --ORPort ${toString authOrPort} \
          --Nickname auth --Log 'notice stderr' >/dev/null
        relay=$(awk '{ print $2 }' $out/auth/fingerprint)
        cat > $out/network.conf <<EOF
        TestingTorNetwork 1
        DirAuthority auth orport=${toString authOrPort} no-v2 v3ident=$v3 ${internetIp}:${toString dirPort} $relay
        EOF
      '';

  relay = name: port: authority: ''
    %include ${network}/network.conf
    DataDirectory /var/lib/tor-test/${name}
    Nickname ${name}
    Address ${internetIp}
    ORPort ${internetIp}:${toString port}
    SocksPort 0
    ExitRelay 1
    ExitPolicy accept *:*
    ContactInfo test
    AssumeReachable 1
    Log notice stdout
    ${lib.optionalString authority ''
      DirPort ${internetIp}:${toString dirPort}
      AuthoritativeDirectory 1
      V3AuthoritativeDirectory 1
      TestingDirAuthVoteExit *
      TestingDirAuthVoteGuard *
      TestingDirAuthVoteHSDir *
      TestingMinExitFlagThreshold 0
      TestingMinFastFlagThreshold 0
      TestingV3AuthInitialVotingInterval 20
      TestingV3AuthInitialVoteDelay 4
      TestingV3AuthInitialDistDelay 4
      V3AuthVotingInterval 20
      V3AuthVoteDelay 4
      V3AuthDistDelay 4
    ''}
  '';
  relays = {
    auth = {
      port = authOrPort;
      authority = true;
    };
    relay1 = {
      port = 5001;
      authority = false;
    };
    relay2 = {
      port = 5002;
      authority = false;
    };
  };
in
{
  inherit network relay relays;
}

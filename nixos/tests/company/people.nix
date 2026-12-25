# The people of the company test's box (../company.nix): the file LosOS Login
# reads, and the list a joined computer gets.
{
  pkgs,
  adaPassword,
  bobPassword,
  bobNewPassword,
  carolPassword,
}:

{
  # LosOS Login's people file as lososd writes it: argon2id hashes in
  # Authelia's format. Three versions: as joined, after bob changed his
  # password, and with bob disabled.
  files = pkgs.runCommand "testbox-people" { nativeBuildInputs = [ pkgs.authelia ]; } ''
    # Cheap parameters: the default argon2id costs a TCG guest longer
    # than the bridge waits for an answer.
    hash() {
      authelia crypto hash generate argon2 --password "$1" -i 1 -m 8192 -p 1 \
        | sed -n 's/^Digest: //p'
    }
    ada=$(hash ${adaPassword}); bob=$(hash ${bobPassword}); bob2=$(hash ${bobNewPassword})
    carol=$(hash ${carolPassword})
    write() {
      cat > $out/$1 <<EOF
    users:
      ada:
        displayname: Ada Lovelace
        email: ada@example.com
        password: "$ada"
        groups: [losos-admins]
      bob:
        displayname: Bob Builder
        password: "$2"
        disabled: $3
        groups: [staff]
      carol:
        displayname: Carol
        password: "$carol"
        groups: [staff]
    EOF
    }
    mkdir -p $out
    write joined.yml "$bob" false
    write changed.yml "$bob2" false
    write disabled.yml "$bob2" true
  '';

  # The people list (`GET /api/directory/people`) as the box has it when bob is
  # disabled.
  directory = builtins.toJSON {
    people = [
      {
        name = "ada";
        displayName = "Ada Lovelace";
        email = "ada@example.com";
        groups = [ "losos-admins" ];
        disabled = false;
      }
      {
        name = "bob";
        displayName = "Bob Builder";
        email = "";
        groups = [ "staff" ];
        disabled = true;
      }
      {
        name = "carol";
        displayName = "Carol";
        email = "";
        groups = [ "staff" ];
        disabled = false;
      }
    ];
  };
}

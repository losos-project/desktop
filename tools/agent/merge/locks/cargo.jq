# Three versions of a Cargo.lock into one (tools/agent/merge/locks/merge).
#
#   jq -n --rawfile base B --rawfile ours O --rawfile theirs T \
#     --argjson newer '{"git+https://…": "revision"}' -r -f cargo.jq
#
# With `newer` null it prints what it has to know instead: the git sources that
# both sides moved, as `source ours theirs`.
#
# Packages are compared as a whole and not line by line, with every dependency
# as the package it means. Cargo writes `foo` for the only `foo` and
# `foo 1.2.0` as soon as there are two, so lines alone don't say that.

def field($name): capture("(^|\n)" + $name + " = \"(?<value>[^\"]*)\"").value // null;
def numbers: split("+")[0] | split("-") as $parts
  | [($parts[0] | split(".") | map(tonumber? // 0)), ($parts | length == 1), ($parts[1:] | join("-"))];
# Cargo never has two versions of one crate that could stand in for each other.
def line: split(".") as [$major, $minor, $patch]
  | if $major != "0" then $major elif $minor != "0" then "0." + $minor else "0.0." + $patch end;

def read:
  split("\n\n") as $blocks
  | {
      head: $blocks[0],
      revisions: ([$blocks[] | field("source") // "" | select(startswith("git+")) | split("#") | {(.[0]): .[1]}] | add // {}),
      packages: [
        $blocks[] | select(startswith("[[package]]")) | rtrimstr("\n")
        | {
            name: field("name"), version: field("version"),
            source: ((field("source") // "") | sub("#.*"; "")),
            checksum: field("checksum"),
            needs: [(capture("\ndependencies = \\[\n(?<all>[^\\]]*)\\]").all // "") | scan("\"([^\"]+)\"")[0]]
          }
      ]
    }
  | (.packages | group_by(.name) | map({key: .[0].name, value: .}) | from_entries) as $named
  | .packages |= (map(
      .needs |= map(
        (split(" ") | {name: .[0], version: .[1], source: ((.[2] // "") | ltrimstr("(") | rtrimstr(")"))}) as $need
        | [$named[$need.name][] | select(($need.version == null or .version == $need.version) and ($need.source == "" or .source == $need.source))]
        | if length == 1 then .[0] | [.name, .version, .source] else error("a dependency on \($need.name) is not clear") end)
      | {key: ([.name, .version, .source] | tojson), value: .}) | from_entries);

# What one side changed and the other did not; `both` when both did.
def three($base; $ours; $theirs; both):
  if $ours == $theirs then $ours elif $ours == $base then $theirs elif $theirs == $base then $ours else both end;

def together($base; $ours; $theirs):
  if $ours == null or $theirs == null then null # gone on one side, see `whole`
  elif $ours.checksum != $theirs.checksum then error("\($ours.name) has two checksums")
  else $ours | .needs = (($ours.needs + $theirs.needs | unique)
    - (($base.needs // []) - $ours.needs) - (($base.needs // []) - $theirs.needs))
    | if (.needs | map(.[:2]) | unique | length) < (.needs | length)
      then error("\(.name) takes a crate from two places, and its Cargo.toml says which is right") else . end end;

def kind: [.[0], .[2], (.[1] | line)] | tojson;
def best: [.[] | [.name, .version, .source]] | group_by(kind)
  | map({key: (.[0] | kind), value: max_by(.[1] | numbers)}) | from_entries;

# What one side dropped comes back if the other needs it by now. Of versions
# that could stand in for each other the newest stays.
def whole($dropped):
  best as $best
  | ([.[].needs[] | select($best[kind] == null) | tojson] | unique) as $missing
  | if $missing != [] then
      . + ([$missing[] | {(.): ($dropped[.] // error("\(.) is needed and gone"))}] | add) | whole($dropped)
    else
      with_entries(select(.key == (.value | $best[[.name, .version, .source] | kind] | tojson)))
      | map_values(.needs |= (map($best[kind]) | unique))
    end;

# What no crate of the workspace needs goes, as Cargo has it.
def needed:
  . as $all
  | def grow: . as $have | ([$have[] | $all[.].needs[] | tojson] + $have | unique) as $more | if $more == $have then $have else $more | grow end;
  ([to_entries[] | select(.value.source == "") | .key] | unique | grow) as $have
  | with_entries(select(.key | IN($have[])));

def write($head; $revisions):
  (map(.name) | group_by(.) | map({key: .[0], value: length}) | from_entries) as $names
  | (map([.name, .version] | tojson) | group_by(.) | map({key: .[0], value: length}) | from_entries) as $versions
  | def revision: if startswith("git+") then . + "#" + $revisions[.] else . end;
  def order: sort_by([.[0], (.[1] | numbers), .[2]]);
  [$head] + [
    [.[]] | sort_by([.name, (.version | numbers), .source])[]
    | ["[[package]]", "name = \"\(.name)\"", "version = \"\(.version)\""]
      + (if .source == "" then [] else ["source = \"\(.source | revision)\""] end)
      + (if .checksum then ["checksum = \"\(.checksum)\""] else [] end)
      + (if .needs == [] then [] else
          ["dependencies = ["] + (.needs | order | map(
            if $names[.[0]] == 1 then .[0]
            elif $versions[.[:2] | tojson] == 1 then .[:2] | join(" ")
            else "\(.[0]) \(.[1]) (\(.[2]))" end
            | " \"\(.)\",")) + ["]"] end)
    | join("\n")
  ] | join("\n\n");

($base | read) as $b | ($ours | read) as $o | ($theirs | read) as $t
| ([$o.revisions, $t.revisions] | add | keys) as $sources
| if $newer == null then
    $sources[] | select($o.revisions[.] and $t.revisions[.])
    | select($o.revisions[.] != $t.revisions[.] and $o.revisions[.] != $b.revisions[.] and $t.revisions[.] != $b.revisions[.])
    | "\(.) \($o.revisions[.]) \($t.revisions[.])"
  else
    # A git source's packages come from the side whose revision stays.
    ([$sources[] | {(.): (if $o.revisions[.] == null then "theirs" elif $t.revisions[.] == null then "ours"
        elif $newer[.] then (if $newer[.] == $o.revisions[.] then "ours" else "theirs" end)
        elif $o.revisions[.] == $b.revisions[.] then "theirs" else "ours" end)}] | add // {}) as $side
    | ([$b.packages, $o.packages, $t.packages] | map(keys) | add | unique) as $keys
    | [$keys[] as $key | $o.packages[$key] as $mine | $t.packages[$key] as $other | $b.packages[$key] as $old
        | ($side[($mine // $other // $old).source]) as $from
        | (if ($mine == null) != ($other == null) and ($old == null) then $mine // $other
           elif $from == "ours" and $o.revisions[($mine // $old).source] != $t.revisions[($mine // $old).source] then $mine
           elif $from == "theirs" and $o.revisions[($other // $old).source] != $t.revisions[($other // $old).source] then $other
           else three($old; $mine; $other; together($old; $mine; $other)) end)
        | select(.) | {key: $key, value: .}]
    | from_entries | whole($b.packages + $o.packages + $t.packages) | needed
    | write(three($b.head; $o.head; $t.head; error("both sides changed its first lines"));
        ($side | with_entries(.value = (if .value == "ours" then $o else $t end).revisions[.key])))
  end

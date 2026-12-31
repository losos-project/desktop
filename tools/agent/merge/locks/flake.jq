# Three versions of a flake.lock into one (tools/agent/merge/locks/merge).
#
#   jq -n --slurpfile base B --slurpfile ours O --slurpfile theirs T -f flake.jq
#
# An input that one side moved comes from that side. One that both moved comes
# from the side with the newer date.

def three($base; $ours; $theirs; both):
  if $ours == $theirs then $ours elif $ours == $base then $theirs elif $theirs == $base then $ours else both end;
def keys_of($all): [$all[] | keys[]?] | unique[];

def node($ours; $theirs):
  ($ours.locked.lastModified // null) as $mine | ($theirs.locked.lastModified // null) as $other
  | if $mine == null or $other == null then error("an input was removed on one side and changed on the other")
    elif $ours.original != $theirs.original then error("both sides changed where an input comes from")
    elif $mine > $other then $ours else $theirs end;

def needed:
  . as $all
  | def grow: . as $have
      | ([$have[] | $all[.].inputs // {} | .[] | strings] + $have | unique) as $more
      | if $more == $have then $have else $more | grow end;
  (["root"] | grow) as $have
  | if any($have[]; $all[.] == null) then error("an input is needed and gone") else with_entries(select(.key | IN($have[]))) end;

$base[0] as $b | $ours[0] as $o | $theirs[0] as $t
| if $o.version != $t.version or $o.root != "root" or $t.root != "root" then error("the two are not of one kind") else . end
| ([keys_of([$b.nodes, $o.nodes, $t.nodes]) as $name | select($name != "root")
    | three($b.nodes[$name]; $o.nodes[$name]; $t.nodes[$name]; node($o.nodes[$name]; $t.nodes[$name]))
    | select(.) | {($name): .}] | add) as $nodes
| ([$b, $o, $t] | map(.nodes.root.inputs)) as [$old, $mine, $other]
| ([keys_of([$old, $mine, $other]) as $name
    | three($old[$name]; $mine[$name]; $other[$name]; error("both sides changed the input \($name)"))
    | select(.) | {($name): .}] | add) as $inputs
| $o | .nodes = ($nodes + {root: ($o.nodes.root | .inputs = $inputs)} | needed)
